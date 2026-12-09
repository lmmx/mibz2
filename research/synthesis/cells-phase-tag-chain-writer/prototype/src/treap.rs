//! Flat-arena Split/Join Treap one-turn boundary locator with lazy range tags.
//!
//! No heap allocations per node: every band `id in 0..rr` is stored directly at index
//! `id` in both `top_tree` and `bot_tree`, eliminating cross-order pointer indirection.
//!
//! Supports:
//! - O(rr) linear-time Cartesian tree construction (`build_from_order`)
//! - O(log d) one-turn boundary lookup (`split_suffix_by_strict_width`: maximal suffix
//!   with total width strictly `< rem`, stopping before ties and winner changes)
//! - O(log d) node-handle split (`split_at_node`) for self-barrier and mark-barrier
//! - O(log d) order-preserving splice via `join`
//! - O(1) range-level lazy tag attachment (`apply_tag`) with zero per-loser reads/writes

pub const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagSide {
    /// Bottom tree: new winner word `U` is prepended on the LEFT (`U · old`).
    Left,
    /// Top tree: new winner word `V` is appended on the RIGHT (`old · V`).
    Right,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct LocatorStats {
    pub node_visits: u64,
    pub splits: u64,
    pub joins: u64,
    pub pushes: u64,
    pub pulls: u64,
    pub boundary_descents: u64,
    pub boundary_node_reads: u64,
    pub tag_applications: u64,
    pub tag_compositions: u64,
    pub path_pushes: u64,
}

#[derive(Clone, Copy, Debug)]
struct Node {
    left: u32,
    right: u32,
    parent: u32,
    other: u32,
    prio: u64,
    width: u32,
    sub_width: u32,
    sub_count: u32,
    is_mark: bool,
    has_mark: bool,
    /// Pending tag for the ENTIRE subtree rooted at this node (0 = none).
    lazy_tag: u64,
    /// Pending tag already pushed onto this node's own band (0 = none).
    own_tag: u64,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            left: NONE,
            right: NONE,
            parent: NONE,
            other: NONE,
            prio: 0,
            width: 0,
            sub_width: 0,
            sub_count: 1,
            is_mark: false,
            has_mark: false,
            lazy_tag: 0,
            own_tag: 0,
        }
    }
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

pub struct OrderTree {
    pub side: TagSide,
    pub root: u32,
    nodes: Vec<Node>,
    path_buf: Vec<u32>,
    pub stats: LocatorStats,
}

impl OrderTree {
    /// Build a balanced treap from `order` (left-to-right band IDs) in O(rr) time via a
    /// monotone Cartesian stack.
    pub fn build_from_order(
        side: TagSide,
        rr: usize,
        order: &[u32],
        widths: &[u32],
        mark_id: u32,
        seed: u64,
    ) -> Self {
        let mut nodes = vec![Node::default(); rr];
        for id in 0..rr {
            let is_mark = id as u32 == mark_id;
            nodes[id] = Node {
                left: NONE,
                right: NONE,
                parent: NONE,
                other: id as u32,
                prio: splitmix64((id as u64).wrapping_add(seed)),
                width: widths[id],
                sub_width: widths[id],
                sub_count: 1,
                is_mark,
                has_mark: is_mark,
                lazy_tag: 0,
                own_tag: 0,
            };
        }

        // Cartesian tree build in O(rr): max-heap on `prio`, in-order == `order`.
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        let mut root = NONE;
        for &id in order {
            let p = nodes[id as usize].prio;
            let mut last_popped = NONE;
            while let Some(&top) = stack.last() {
                if nodes[top as usize].prio < p {
                    last_popped = stack.pop().unwrap();
                } else {
                    break;
                }
            }
            if last_popped != NONE {
                nodes[id as usize].left = last_popped;
                nodes[last_popped as usize].parent = id;
            }
            if let Some(&parent) = stack.last() {
                nodes[parent as usize].right = id;
                nodes[id as usize].parent = parent;
            } else {
                root = id;
            }
            stack.push(id);
        }

        let mut tree = Self {
            side,
            root,
            nodes,
            path_buf: Vec::with_capacity(128),
            stats: LocatorStats::default(),
        };

        // Compute `sub_width`, `sub_count`, `has_mark` bottom-up in O(rr) (iterative post-order).
        if root != NONE {
            let mut post_in: Vec<(u32, bool)> = Vec::with_capacity(128);
            post_in.push((root, false));
            while let Some((u, expanded)) = post_in.pop() {
                if expanded {
                    tree.pull(u);
                } else {
                    post_in.push((u, true));
                    let r = tree.nodes[u as usize].right;
                    let l = tree.nodes[u as usize].left;
                    if r != NONE {
                        post_in.push((r, false));
                    }
                    if l != NONE {
                        post_in.push((l, false));
                    }
                }
            }
        }
        // Reset construction pulls so `stats` tracks runtime maintenance cleanly (we time build separately).
        tree.stats.pulls = 0;
        tree
    }

    #[inline]
    pub fn other(&self, id: u32) -> u32 {
        self.nodes[id as usize].other
    }

    #[inline]
    pub fn set_other(&mut self, id: u32, other: u32) {
        self.nodes[id as usize].other = other;
    }

    #[inline]
    pub fn sub_width(&self, v: u32) -> u32 {
        if v == NONE {
            0
        } else {
            self.nodes[v as usize].sub_width
        }
    }

    #[inline]
    pub fn sub_count(&self, v: u32) -> u32 {
        if v == NONE {
            0
        } else {
            self.nodes[v as usize].sub_count
        }
    }

    #[inline]
    pub fn has_mark(&self, v: u32) -> bool {
        v != NONE && self.nodes[v as usize].has_mark
    }

    #[inline]
    pub fn node_width(&self, id: u32) -> u32 {
        self.nodes[id as usize].width
    }

    #[inline]
    pub fn node_is_mark(&self, id: u32) -> bool {
        self.nodes[id as usize].is_mark
    }

    #[inline]
    pub fn take_own_tag(&mut self, id: u32) -> u64 {
        let t = self.nodes[id as usize].own_tag;
        self.nodes[id as usize].own_tag = 0;
        t
    }

    #[inline]
    fn pull(&mut self, u: u32) {
        self.stats.pulls += 1;
        let l = self.nodes[u as usize].left;
        let r = self.nodes[u as usize].right;
        let mut sw = self.nodes[u as usize].width;
        let mut sc = 1u32;
        let mut hm = self.nodes[u as usize].is_mark;
        if l != NONE {
            sw += self.nodes[l as usize].sub_width;
            sc += self.nodes[l as usize].sub_count;
            hm |= self.nodes[l as usize].has_mark;
            self.nodes[l as usize].parent = u;
        }
        if r != NONE {
            sw += self.nodes[r as usize].sub_width;
            sc += self.nodes[r as usize].sub_count;
            hm |= self.nodes[r as usize].has_mark;
            self.nodes[r as usize].parent = u;
        }
        let n = &mut self.nodes[u as usize];
        n.sub_width = sw;
        n.sub_count = sc;
        n.has_mark = hm;
    }

    /// Compose `new_tag` (applied later) onto `old_tag` (applied earlier) respecting `self.side`.
    #[inline]
    fn compose_side<F>(&mut self, new_tag: u64, old_tag: u64, compose: &mut F) -> u64
    where
        F: FnMut(u64, u64) -> u64,
    {
        if old_tag == 0 {
            new_tag
        } else {
            self.stats.tag_compositions += 1;
            match self.side {
                TagSide::Left => compose(new_tag, old_tag),
                TagSide::Right => compose(old_tag, new_tag),
            }
        }
    }

    /// Apply a shared winner word `tag` to the ENTIRE subtree `v` in O(1) (0 per-loser writes!).
    #[inline]
    pub fn apply_tag<F>(&mut self, v: u32, tag: u64, compose: &mut F)
    where
        F: FnMut(u64, u64) -> u64,
    {
        if v == NONE || tag == 0 {
            return;
        }
        self.stats.tag_applications += 1;
        let old = self.nodes[v as usize].lazy_tag;
        self.nodes[v as usize].lazy_tag = self.compose_side(tag, old, compose);
    }

    #[inline]
    fn push<F>(&mut self, u: u32, compose: &mut F)
    where
        F: FnMut(u64, u64) -> u64,
    {
        let tag = self.nodes[u as usize].lazy_tag;
        if tag == 0 {
            return;
        }
        self.stats.pushes += 1;
        self.nodes[u as usize].lazy_tag = 0;

        let old_own = self.nodes[u as usize].own_tag;
        self.nodes[u as usize].own_tag = self.compose_side(tag, old_own, compose);

        let l = self.nodes[u as usize].left;
        let r = self.nodes[u as usize].right;
        if l != NONE {
            let old_l = self.nodes[l as usize].lazy_tag;
            self.nodes[l as usize].lazy_tag = self.compose_side(tag, old_l, compose);
        }
        if r != NONE {
            let old_r = self.nodes[r as usize].lazy_tag;
            self.nodes[r as usize].lazy_tag = self.compose_side(tag, old_r, compose);
        }
    }

    /// Push down all pending lazy tags along the path from `root` to `target`.
    pub fn push_path<F>(&mut self, target: u32, compose: &mut F)
    where
        F: FnMut(u64, u64) -> u64,
    {
        self.stats.path_pushes += 1;
        self.path_buf.clear();
        let mut cur = target;
        while cur != NONE {
            self.path_buf.push(cur);
            cur = self.nodes[cur as usize].parent;
            self.stats.node_visits += 1;
        }
        for i in (0..self.path_buf.len()).rev() {
            let u = self.path_buf[i];
            self.push(u, compose);
        }
    }

    /// Return the rightmost band ID in `self.root`, pushing tags down the right spine.
    pub fn rightmost_push<F>(&mut self, compose: &mut F) -> u32
    where
        F: FnMut(u64, u64) -> u64,
    {
        let mut cur = self.root;
        debug_assert_ne!(cur, NONE);
        loop {
            self.stats.node_visits += 1;
            self.push(cur, compose);
            let r = self.nodes[cur as usize].right;
            if r == NONE {
                break;
            }
            cur = r;
        }
        cur
    }

    /// Detach `cur`, which MUST already be the rightmost node of `self.root` with all
    /// ancestor tags already pushed (e.g. just returned by `rightmost_push`).
    pub fn detach_pushed_rightmost(&mut self, cur: u32) {
        debug_assert_eq!(self.nodes[cur as usize].right, NONE);
        let left_child = self.nodes[cur as usize].left;
        let parent = self.nodes[cur as usize].parent;
        if left_child != NONE {
            self.nodes[left_child as usize].parent = parent;
        }
        if parent == NONE {
            self.root = left_child;
        } else {
            self.nodes[parent as usize].right = left_child;
            let mut p = parent;
            while p != NONE {
                self.pull(p);
                self.stats.node_visits += 1;
                p = self.nodes[p as usize].parent;
            }
        }
        let n = &mut self.nodes[cur as usize];
        n.left = NONE;
        n.right = NONE;
        n.parent = NONE;
        n.sub_width = n.width;
        n.sub_count = 1;
        n.has_mark = n.is_mark;
    }

    /// Pop and return the rightmost band ID from `self.root`, pushing tags along its spine.
    pub fn pop_rightmost<F>(&mut self, compose: &mut F) -> u32
    where
        F: FnMut(u64, u64) -> u64,
    {
        let cur = self.rightmost_push(compose);
        self.detach_pushed_rightmost(cur);
        cur
    }

    /// Subtract `delta` from `id`'s width and propagate `sub_width` up to root.
    pub fn sub_node_width(&mut self, id: u32, delta: u32) {
        self.nodes[id as usize].width -= delta;
        let mut cur = id;
        while cur != NONE {
            self.nodes[cur as usize].sub_width -= delta;
            cur = self.nodes[cur as usize].parent;
            self.stats.node_visits += 1;
        }
    }

    /// Set `id`'s mark flag and propagate `has_mark` up to root.
    pub fn set_node_mark(&mut self, id: u32, marked: bool) {
        self.nodes[id as usize].is_mark = marked;
        let mut cur = id;
        while cur != NONE {
            self.pull(cur);
            cur = self.nodes[cur as usize].parent;
            self.stats.node_visits += 1;
        }
    }

    /// Reset a detached node `id` as a standalone 1-node tree with `(width, is_mark, own_tag=0)`.
    pub fn reset_single(&mut self, id: u32, width: u32, is_mark: bool) {
        let n = &mut self.nodes[id as usize];
        n.left = NONE;
        n.right = NONE;
        n.parent = NONE;
        n.width = width;
        n.sub_width = width;
        n.sub_count = 1;
        n.is_mark = is_mark;
        n.has_mark = is_mark;
        n.lazy_tag = 0;
        n.own_tag = 0;
    }

    /// Split the tree containing `target` into `(strictly_before_target, target, strictly_after_target)`.
    /// Preserves treap heap and BST invariants with zero rotations.
    pub fn split_at_node<F>(&mut self, target: u32, compose: &mut F) -> (u32, u32, u32)
    where
        F: FnMut(u64, u64) -> u64,
    {
        self.stats.splits += 1;
        // 1. Collect ancestor chain from `target` up to its subtree root, push top-down.
        self.path_buf.clear();
        let mut cur = target;
        while cur != NONE {
            self.path_buf.push(cur);
            cur = self.nodes[cur as usize].parent;
            self.stats.node_visits += 1;
        }
        for i in (0..self.path_buf.len()).rev() {
            let u = self.path_buf[i];
            self.push(u, compose);
        }

        // 2. Detach `target` from its children.
        let mut left = self.nodes[target as usize].left;
        let mut right = self.nodes[target as usize].right;
        if left != NONE {
            self.nodes[left as usize].parent = NONE;
        }
        if right != NONE {
            self.nodes[right as usize].parent = NONE;
        }
        let mut prev = target;
        {
            let tn = &mut self.nodes[target as usize];
            tn.left = NONE;
            tn.right = NONE;
            tn.parent = NONE;
            tn.sub_width = tn.width;
            tn.sub_count = 1;
            tn.has_mark = tn.is_mark;
        }

        // 3. Walk up ancestor chain assembling `left` and `right`.
        for i in 1..self.path_buf.len() {
            let p = self.path_buf[i];
            let was_right = self.nodes[p as usize].right == prev;
            if was_right {
                self.nodes[p as usize].right = left;
                if left != NONE {
                    self.nodes[left as usize].parent = p;
                }
                self.nodes[p as usize].parent = NONE;
                self.pull(p);
                left = p;
            } else {
                self.nodes[p as usize].left = right;
                if right != NONE {
                    self.nodes[right as usize].parent = p;
                }
                self.nodes[p as usize].parent = NONE;
                self.pull(p);
                right = p;
            }
            prev = p;
        }

        (left, target, right)
    }

    /// ONE-TURN BOUNDARY LOOKUP: split `v` into `(stay_left, suffix_right)` where
    /// `suffix_right` is the MAXIMAL suffix of `v` whose total width is STRICTLY `< rem`.
    /// Stops strictly before any tie (`== rem`) or winner change (`> rem`).
    pub fn split_suffix_by_strict_width<F>(
        &mut self,
        v: u32,
        rem: u32,
        compose: &mut F,
    ) -> (u32, u32)
    where
        F: FnMut(u64, u64) -> u64,
    {
        self.stats.boundary_descents += 1;
        self.split_suffix_rec(v, rem, compose)
    }

    fn split_suffix_rec<F>(&mut self, v: u32, rem: u32, compose: &mut F) -> (u32, u32)
    where
        F: FnMut(u64, u64) -> u64,
    {
        if v == NONE {
            return (NONE, NONE);
        }
        self.stats.boundary_node_reads += 1;
        self.stats.node_visits += 1;
        // Fast check: if entire subtree width < rem, take all of `v` without descending!
        if self.nodes[v as usize].sub_width < rem {
            self.nodes[v as usize].parent = NONE;
            return (NONE, v);
        }
        self.push(v, compose);
        let r = self.nodes[v as usize].right;
        let rw = self.sub_width(r);
        let w = self.nodes[v as usize].width;
        if rw >= rem {
            // Stopping band is strictly inside `r`.
            let (rl, rr) = self.split_suffix_rec(r, rem, compose);
            self.nodes[v as usize].right = rl;
            if rl != NONE {
                self.nodes[rl as usize].parent = v;
            }
            self.nodes[v as usize].parent = NONE;
            self.pull(v);
            if rr != NONE {
                self.nodes[rr as usize].parent = NONE;
            }
            (v, rr)
        } else if rw + w >= rem {
            // `v` ITSELF is the stopping band (tie if rw + w == rem, loser wins if > rem).
            self.nodes[v as usize].right = NONE;
            self.nodes[v as usize].parent = NONE;
            self.pull(v);
            if r != NONE {
                self.nodes[r as usize].parent = NONE;
            }
            (v, r)
        } else {
            // Both `v` and `r` belong to the eligible suffix; recurse into `l`.
            let l = self.nodes[v as usize].left;
            let (ll, lr) = self.split_suffix_rec(l, rem - rw - w, compose);
            self.nodes[v as usize].left = lr;
            if lr != NONE {
                self.nodes[lr as usize].parent = v;
            }
            self.nodes[v as usize].parent = NONE;
            self.pull(v);
            if ll != NONE {
                self.nodes[ll as usize].parent = NONE;
            }
            (ll, v)
        }
    }

    /// Join two disjoint treaps `a` (all left) and `b` (all right) in O(log d).
    pub fn join<F>(&mut self, a: u32, b: u32, compose: &mut F) -> u32
    where
        F: FnMut(u64, u64) -> u64,
    {
        self.stats.joins += 1;
        let res = self.join_rec(a, b, compose);
        if res != NONE {
            self.nodes[res as usize].parent = NONE;
        }
        res
    }

    fn join_rec<F>(&mut self, a: u32, b: u32, compose: &mut F) -> u32
    where
        F: FnMut(u64, u64) -> u64,
    {
        if a == NONE {
            return b;
        }
        if b == NONE {
            return a;
        }
        self.stats.node_visits += 1;
        if self.nodes[a as usize].prio >= self.nodes[b as usize].prio {
            self.push(a, compose);
            let ar = self.nodes[a as usize].right;
            let nr = self.join_rec(ar, b, compose);
            self.nodes[a as usize].right = nr;
            self.pull(a);
            a
        } else {
            self.push(b, compose);
            let bl = self.nodes[b as usize].left;
            let nl = self.join_rec(a, bl, compose);
            self.nodes[b as usize].left = nl;
            self.pull(b);
            b
        }
    }

    /// Collect in-order `(width, is_mark)` for exact geometry verification against scalar replay.
    pub fn snapshot_order(&self) -> Vec<(u32, bool)> {
        let mut out = Vec::with_capacity(self.sub_count(self.root) as usize);
        if self.root == NONE {
            return out;
        }
        let mut stack = Vec::new();
        let mut cur = self.root;
        while cur != NONE || !stack.is_empty() {
            while cur != NONE {
                stack.push(cur);
                cur = self.nodes[cur as usize].left;
            }
            let u = stack.pop().unwrap();
            let n = self.nodes[u as usize];
            out.push((n.width, n.is_mark));
            cur = n.right;
        }
        out
    }

    /// Collect all node IDs in `sub` in in-order (used ONLY by the `NaryPhaseRecord` arm
    /// to compare Claude's 02:12 Q1 per-loser-reference phase record against range lazy tags).
    pub fn collect_inorder_ids(&self, sub: u32, out: &mut Vec<u32>) {
        out.clear();
        if sub == NONE {
            return;
        }
        let mut stack = Vec::new();
        let mut cur = sub;
        while cur != NONE || !stack.is_empty() {
            while cur != NONE {
                stack.push(cur);
                cur = self.nodes[cur as usize].left;
            }
            let u = stack.pop().unwrap();
            out.push(u);
            cur = self.nodes[u as usize].right;
        }
    }
}

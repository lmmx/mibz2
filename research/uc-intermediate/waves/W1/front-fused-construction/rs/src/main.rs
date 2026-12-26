//! Isolated E1 harness for body FWA (front-written arena), campaign uc-intermediate W1.
//!
//! It replays the maximal L runs of captured train blocks through two copies of the front's
//! emit path (no MTF: the run list is given; the MTF work is identical in both variants):
//!   * `front_shipped`: thin runs -> one 16-rank store; strips -> the shipped 3-word record
//!     `[from, thin_before, w<<8|c]` and the thick tables (src/runs/ranks.rs:378-476);
//!     then `copy_strips` (edges[..3ns] memcpy) and `arena_shipped`, a line-for-line safe copy
//!     of `rank_nodes_from_edges` with `Starts` (src/open/endpoint/out_scratch_flat/retained.rs:59);
//!   * `front_fused`: the same loop, whose strip path ALSO writes the Narrow arena directly
//!     (domain gap, strip node, within-byte image gap, explicit links, per-byte image chains),
//!     then `stitch` (<= 257 cross-byte image gaps and closure) and `starts_post` (ret_start).
//! Exactness: the two arenas are compared as labelled doubly linked lists (side 0 and side 1
//! walked from the sentinel, node correspondence checked on both sides, widths and words
//! equal, prev links consistent): an isomorphism, so elimination, assign_bottom and the seal
//! (which read only links, widths and words) produce identical bands. ret_start is compared.
//! Instruction and branch counts come from Callgrind (E1); no timing is evidence here.
#![forbid(unsafe_code)]

use std::hint::black_box;

const LIMIT: u32 = 16;
const FLAT: u32 = 1 << 19;

fn flat_atom(c: u8) -> u32 {
    FLAT | u32::from(c)
}

struct Block {
    id: u32,
    n: u32,
    p: u32,
    lens: Vec<u32>,
    bytes: Vec<u8>,
}

fn read(path: &str) -> Vec<Block> {
    let d = std::fs::read(path).expect("read dump");
    let u = |o: usize| u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]);
    let k = u(0) as usize;
    let mut o = 4;
    let mut out = Vec::with_capacity(k);
    for _ in 0..k {
        let (id, n, p, r) = (u(o), u(o + 4), u(o + 8), u(o + 12) as usize);
        o += 16;
        let lens = (0..r).map(|i| u(o + 4 * i)).collect();
        o += 4 * r;
        let bytes = d[o..o + r].to_vec();
        o += r + ((4 - r % 4) % 4);
        out.push(Block { id, n, p, lens, bytes });
    }
    out
}

fn starts(c: &[u32; 256]) -> [u32; 256] {
    let mut s = [0u32; 256];
    let mut t = 0u32;
    for i in 0..256 {
        s[i] = t;
        t += c[i];
    }
    s
}

#[derive(Clone)]
struct Ranks {
    thin: [u32; 256],
    thick: [u32; 256],
    rows: [u32; 256],
    m: u32,
    n: u32,
    mark: u32,
    ns: usize,
}

/// Per-byte image chains and node cursor of the fused strip path.
struct Fused {
    last: u32,
    prev_dom: u32,
    prev_dgap: u32,
    x: u32,
    widest: u32,
    patches: u64,
    has: [bool; 256],
    first_item: [u32; 256],
    last_item: [u32; 256],
    first_igap: [u32; 256],
    last_igap: [u32; 256],
    first_tb: [u32; 256],
    last_tb: [u32; 256],
}

impl Fused {
    fn new() -> Self {
        Fused {
            last: 0,
            prev_dom: 0,
            prev_dgap: 0,
            x: 0,
            widest: 0,
            patches: 0,
            has: [false; 256],
            first_item: [0; 256],
            last_item: [0; 256],
            first_igap: [0; 256],
            last_igap: [0; 256],
            first_tb: [0; 256],
            last_tb: [0; 256],
        }
    }
}

#[inline(always)]
fn node(a: &mut [u32], id: u32, s0: u32, s1: u32, w: u32, word: u32) {
    let o = 4 * id as usize;
    a[o..o + 4].copy_from_slice(&[s0, s1, w, word]);
}
#[inline(always)]
fn set_next(a: &mut [u32], side: usize, id: u32, nx: u32) {
    let o = 4 * id as usize + side;
    a[o] = (a[o] & 0xffff) | (nx << 16);
}
#[inline(always)]
fn set_prev(a: &mut [u32], side: usize, id: u32, pv: u32) {
    let o = 4 * id as usize + side;
    a[o] = (a[o] & 0xffff_0000) | pv;
}

/// The front's per-run emit decisions (ranks.rs `emit!`, `queue!`, `strip!`), MTF excluded.
/// FUSED = true adds the arena writes to the strip path.
#[inline(always)]
fn front<const FUSED: bool>(
    b: &Block,
    q: &mut [u16],
    strips: &mut Vec<u32>,
    a: &mut [u32],
    st: &mut Fused,
) -> Ranks {
    strips.clear();
    let mut thin = [0u32; 256];
    let mut thick = [0u32; 256];
    let mut thick_rows = [0u32; 256];
    let (mut kept, mut strip_rows, mut qcur, mut mark) = (0u32, 0u32, 0usize, u32::MAX);
    let p = b.p;
    let iota: [u16; 16] = std::array::from_fn(|i| i as u16);
    macro_rules! queue {
        ($a:expr, $w:expr) => {{
            let (a, w): (usize, u32) = ($a, $w);
            let low = kept as u16;
            let dst = &mut q[qcur..qcur + 16];
            for (d, i) in dst.iter_mut().zip(iota) {
                *d = low.wrapping_add(i);
            }
            qcur += w as usize;
            thin[a] += w;
            kept += w;
        }};
    }
    macro_rules! strip {
        ($a:expr, $from:expr, $w:expr) => {{
            let (ai, from, w): (usize, u32, u32) = ($a, $from, $w);
            let tb = thin[ai];
            strips.extend_from_slice(&[from, tb, (w << 8) | ai as u32]);
            thick[ai] += 1;
            thick_rows[ai] += w;
            strip_rows += w;
            if FUSED {
                fused_strip(st, a, ai, from, w, tb);
            }
        }};
    }
    for (&total, &c) in b.lens.iter().zip(&b.bytes) {
        let ai = c as usize;
        if total <= LIMIT {
            queue!(ai, total);
        } else {
            let from = kept + strip_rows;
            let w = total;
            if p.wrapping_sub(from) >= w {
                strip!(ai, from, w);
            } else {
                if from < p {
                    strip!(ai, from, p - from);
                }
                mark = kept;
                queue!(ai, 1u32);
                if p + 1 < from + w {
                    strip!(ai, p + 1, from + w - p - 1);
                }
            }
        }
    }
    let n = kept + strip_rows;
    if FUSED && st.x < n {
        let g = st.last + 1;
        st.last = g;
        node(a, g, st.prev_dom, st.prev_dgap, n - st.x, 0);
        set_next(a, 0, st.prev_dom, g);
        set_next(a, 1, st.prev_dgap, g);
        st.patches += 2;
        st.prev_dgap = g;
        st.prev_dom = g;
        st.widest = st.widest.max(n - st.x);
        st.x = n;
    }
    let mut rows = [0u32; 256];
    for i in 0..256 {
        rows[i] = thin[i] + thick_rows[i];
    }
    Ranks {
        thin,
        thick,
        rows,
        m: kept,
        n,
        mark,
        ns: strips.len() / 3,
    }
}

#[inline(always)]
fn fused_strip(st: &mut Fused, a: &mut [u32], ci: usize, from: u32, w: u32, tb: u32) {
    // domain gap (retained rows since the previous strip), L order on side 0 and in the
    // bottom's D-gap chain
    if from > st.x {
        let g = st.last + 1;
        st.last = g;
        node(a, g, st.prev_dom | ((g + 1) << 16), st.prev_dgap, from - st.x, 0);
        set_next(a, 0, st.prev_dom, g);
        set_next(a, 1, st.prev_dgap, g);
        st.patches += 2;
        st.prev_dgap = g;
        st.prev_dom = g;
        st.widest = st.widest.max(from - st.x);
    } else {
        // the strip directly follows the previous domain node
        set_next(a, 0, st.prev_dom, st.last + 1);
        st.patches += 1;
    }
    let s = st.last + 1;
    st.last = s;
    let s1;
    if !st.has[ci] {
        st.has[ci] = true;
        st.first_item[ci] = s;
        st.first_tb[ci] = tb;
        s1 = 0;
    } else {
        let ig = tb - st.last_tb[ci];
        let li = st.last_item[ci];
        if ig > 0 {
            // within-byte image gap: the retained images between the previous strip of this
            // byte and this one, in F order (arrival order within a byte)
            let i = s + 1;
            st.last = i;
            let lg = st.last_igap[ci];
            node(a, i, lg, li | (s << 16), ig, 0);
            if lg != 0 {
                set_next(a, 0, lg, i);
                st.patches += 1;
            } else {
                st.first_igap[ci] = i;
            }
            st.last_igap[ci] = i;
            set_next(a, 1, li, i);
            st.patches += 1;
            st.widest = st.widest.max(ig);
            s1 = i;
        } else {
            set_next(a, 1, li, s);
            st.patches += 1;
            s1 = li;
        }
    }
    node(a, s, st.prev_dom, s1, w, flat_atom(ci as u8));
    st.prev_dom = s;
    st.last_item[ci] = s;
    st.last_tb[ci] = tb;
    st.x = from + w;
    st.widest = st.widest.max(w);
}

#[inline(never)]
fn front_shipped(b: &Block, q: &mut [u16], strips: &mut Vec<u32>, a: &mut [u32], st: &mut Fused) -> Ranks {
    front::<false>(b, q, strips, a, st)
}

#[inline(never)]
fn front_fused(b: &Block, q: &mut [u16], strips: &mut Vec<u32>, a: &mut [u32], st: &mut Fused) -> Ranks {
    a[..4].fill(0);
    front::<true>(b, q, strips, a, st)
}

#[inline(never)]
fn copy_strips(strips: &[u32], edges: &mut [u32]) {
    edges[..strips.len()].copy_from_slice(strips);
}

/// Safe copy of `rank_nodes_from_edges` with `Starts` (program-ranks on).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn arena_shipped(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    hdr: &mut [u32],
    a: &mut [u32],
    first: &[u32; 256],
    ret: &mut [u32; 257],
) -> (u32, u32) {
    let (strips_raw, image) = hdr.split_at_mut(3 * ns);
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && image.len() >= 2 * ns && most <= 65536);
    assert!(a.len() >= 4 * most && m > 0);
    let image = &mut image[..2 * ns];
    let base = starts(thin);
    let mut write = starts(thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    let mut kept = 0u32;
    // Starts
    let mut sb = 0usize;
    let mut snext = first[0];
    macro_rules! before {
        ($from:expr, $w:expr, $kept:expr) => {{
            while snext < $from + $w {
                ret[sb] = $kept - ($from).saturating_sub(snext);
                sb += 1;
                snext = first.get(sb).copied().unwrap_or(u32::MAX);
            }
        }};
    }
    a[..4].fill(0);
    macro_rules! bottom {
        ($id:expr) => {{
            let next = $id;
            a[4 * tail as usize + 1] = prev | (next << 16);
            prev = tail;
            tail = next;
        }};
    }
    macro_rules! emit {
        ($w:expr, $word:expr) => {{
            let w = $w;
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off..off + 4].copy_from_slice(&[top, 0, w, $word]);
            widest = widest.max(w);
            last = id;
        }};
    }
    for sw in strips_raw.chunks_exact(3) {
        let from = sw[0];
        let thin_before = sw[1];
        let wb = sw[2];
        let c = (wb & 255) as usize;
        let w = wb >> 8;
        assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
        kept += from - x;
        before!(from, w, kept);
        if x < from {
            emit!(from - x, 0);
            bottom!(last);
        }
        emit!(w, flat_atom(c as u8));
        let k = 2 * write[c] as usize;
        image[k..k + 2].copy_from_slice(&[base[c] + thin_before, last]);
        write[c] += 1;
        x = from + w;
    }
    if x < n {
        kept += n - x;
        emit!(n - x, 0);
        bottom!(last);
    }
    before!(n, 1, kept);
    ret[256] = m;
    let domain_end = last;
    x = 0;
    for pair in image.chunks_exact(2) {
        let rank = pair[0];
        assert!(rank >= x && rank <= m);
        if x < rank {
            emit!(rank - x, 0);
            bottom!(last);
        }
        assert!(pair[1] > 0 && pair[1] <= domain_end);
        bottom!(pair[1]);
        x = rank;
    }
    if x < m {
        emit!(m - x, 0);
        bottom!(last);
    }
    assert!(domain_end > 0 && domain_end < last && (last as usize) < most);
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prev;
    a[1] |= tail;
    (last + 1, widest)
}

/// End of the fused front: cross-byte image gaps (<= one per byte with strips, plus the
/// trailing gap) in byte order, then closure of both cyclic lists.
#[inline(never)]
fn stitch(st: &mut Fused, a: &mut [u32], thin: &[u32; 256], m: u32) -> (u32, u32) {
    let base = starts(thin);
    let (mut xk, mut prev_top, mut prev_bot) = (0u32, 0u32, st.prev_dgap);
    let last_dom = st.prev_dom;
    for c in 0..256 {
        if !st.has[c] {
            continue;
        }
        let rf = base[c] + st.first_tb[c];
        let fi = st.first_item[c];
        if rf > xk {
            let g = st.last + 1;
            st.last = g;
            node(a, g, prev_top, prev_bot | (fi << 16), rf - xk, 0);
            set_next(a, 0, prev_top, g);
            set_next(a, 1, prev_bot, g);
            set_prev(a, 1, fi, g);
            st.widest = st.widest.max(rf - xk);
            prev_top = g;
        } else {
            set_next(a, 1, prev_bot, fi);
            set_prev(a, 1, fi, prev_bot);
        }
        let f = st.first_igap[c];
        if f != 0 {
            set_next(a, 0, prev_top, f);
            set_prev(a, 0, f, prev_top);
            prev_top = st.last_igap[c];
        }
        prev_bot = st.last_item[c];
        xk = base[c] + st.last_tb[c];
    }
    if m > xk {
        let g = st.last + 1;
        st.last = g;
        node(a, g, prev_top, prev_bot, m - xk, 0);
        set_next(a, 0, prev_top, g);
        set_next(a, 1, prev_bot, g);
        st.widest = st.widest.max(m - xk);
        prev_top = g;
        prev_bot = g;
    }
    // top: [image gaps in F order | domain nodes in L order]; node 1 is the first domain node
    set_next(a, 0, prev_top, 1);
    set_prev(a, 0, 1, prev_top);
    set_next(a, 0, last_dom, 0);
    set_prev(a, 0, 0, last_dom);
    // bottom: [D-gaps in L order | image items in F order]
    set_next(a, 1, prev_bot, 0);
    set_prev(a, 1, 0, prev_bot);
    (st.last + 1, st.widest)
}

/// ret_start without the arena pass: a merge of the strip records with C, after the front.
#[inline(never)]
fn starts_post(strips_raw: &[u32], n: u32, m: u32, first: &[u32; 256], ret: &mut [u32; 257]) {
    let (mut kept, mut x, mut sb) = (0u32, 0u32, 0usize);
    let mut snext = first[0];
    for sw in strips_raw.chunks_exact(3) {
        let (from, w) = (sw[0], sw[2] >> 8);
        kept += from - x;
        while snext < from + w {
            ret[sb] = kept - from.saturating_sub(snext);
            sb += 1;
            snext = first.get(sb).copied().unwrap_or(u32::MAX);
        }
        x = from + w;
    }
    kept += n - x;
    while snext < n + 1 {
        ret[sb] = kept - n.saturating_sub(snext);
        sb += 1;
        snext = first.get(sb).copied().unwrap_or(u32::MAX);
    }
    ret[256] = m;
}

fn walk(a: &[u32], side: usize, nodes: u32) -> Option<Vec<u32>> {
    let mut out = Vec::new();
    let (mut prev, mut cur) = (0u32, a[side] >> 16);
    while cur != 0 {
        if cur >= nodes || out.len() > nodes as usize {
            return None;
        }
        if (a[4 * cur as usize + side] & 0xffff) != prev {
            return None;
        }
        out.push(cur);
        prev = cur;
        cur = a[4 * cur as usize + side] >> 16;
    }
    if (a[side] & 0xffff) != prev {
        return None;
    }
    Some(out)
}

/// Isomorphism of two arenas as labelled doubly linked lists on both sides.
fn iso(a1: &[u32], n1: u32, a2: &[u32], n2: u32) -> Result<(), String> {
    if n1 != n2 {
        return Err(format!("nodes {n1} vs {n2}"));
    }
    let t1 = walk(a1, 0, n1).ok_or("top1")?;
    let t2 = walk(a2, 0, n2).ok_or("top2")?;
    let b1 = walk(a1, 1, n1).ok_or("bot1")?;
    let b2 = walk(a2, 1, n2).ok_or("bot2")?;
    if t1.len() != t2.len() || b1.len() != b2.len() || t1.len() as u32 != n1 - 1 || b1.len() as u32 != n1 - 1 {
        return Err(format!("lens top {} {} bot {} {} nodes {}", t1.len(), t2.len(), b1.len(), b2.len(), n1));
    }
    let mut map = vec![u32::MAX; n1 as usize];
    for (&i, &j) in t1.iter().zip(&t2) {
        if a1[4 * i as usize + 2..4 * i as usize + 4] != a2[4 * j as usize + 2..4 * j as usize + 4] {
            return Err(format!("top label at {i}/{j}"));
        }
        if map[i as usize] != u32::MAX {
            return Err("top repeat".into());
        }
        map[i as usize] = j;
    }
    for (&i, &j) in b1.iter().zip(&b2) {
        if map[i as usize] != j {
            return Err(format!("bottom correspondence at {i}/{j}"));
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let blocks = read(&args[1]);
    let mode = args.get(2).map(String::as_str).unwrap_or("both");
    let maxn = blocks.iter().map(|b| b.n as usize).max().unwrap_or(0);
    let mut q = vec![0u16; maxn + 32];
    let mut strips = Vec::with_capacity(3 * (maxn / 17 + 4));
    let mut edges = vec![0u32; 17 * (maxn / 17 + 4) + 12];
    let mut arena2 = vec![0u32; 4 * (3 * (maxn / 17 + 4) + 3)];
    let mut dummy = vec![0u32; 4];
    let (mut tot_ns, mut tot_nodes, mut tot_patch, mut ok, mut tot_bytes_with) = (0usize, 0u64, 0u64, 0usize, 0usize);
    for b in &blocks {
        let mut st0 = Fused::new();
        let mut st = Fused::new();
        let (mut n1, mut n2, mut w1, mut w2) = (0, 0, 0, 0);
        let mut ret1 = [0u32; 257];
        let mut ret2 = [0u32; 257];
        let mut r = None;
        if mode != "fused" {
            let rk = front_shipped(black_box(b), &mut q, &mut strips, &mut dummy, &mut st0);
            let first = starts(&rk.rows);
            copy_strips(&strips, &mut edges);
            let hdr_words = 5 * rk.ns;
            let (hdr, arena) = edges.split_at_mut(hdr_words);
            let (nn, ww) = arena_shipped(rk.ns, rk.n, rk.m, &rk.thin, &rk.thick, hdr, arena, &first, &mut ret1);
            n1 = nn;
            w1 = ww;
            r = Some(rk);
        }
        if mode != "shipped" {
            let rk = front_fused(black_box(b), &mut q, &mut strips, &mut arena2, &mut st);
            let (nn, ww) = stitch(&mut st, &mut arena2, &rk.thin, rk.m);
            let first = starts(&rk.rows);
            starts_post(&strips, rk.n, rk.m, &first, &mut ret2);
            n2 = nn;
            w2 = ww;
            tot_patch += st.patches;
            tot_bytes_with += st.has.iter().filter(|&&h| h).count();
            r = Some(rk);
        }
        let rk = r.unwrap();
        assert_eq!(rk.n, b.n);
        let _ = rk.mark; // p in a thin run: mark = p - strips before p (ranks.rs:570), not needed here
        tot_ns += rk.ns;
        if mode == "both" {
            let hdr_words = 5 * rk.ns;
            // mutation self-test: a changed width, a changed word and a swapped side-1 pair
            // must each be detected
            if std::env::var("FFC_SELFTEST").is_ok() {
                let mut bad = arena2.clone();
                bad[4 * (n2 as usize / 2) + 2] += 1;
                assert!(iso(&edges[hdr_words..], n1, &bad, n2).is_err(), "width mutation undetected");
                let mut bad = arena2.clone();
                bad[4 * (n2 as usize / 3) + 3] ^= 1;
                assert!(iso(&edges[hdr_words..], n1, &bad, n2).is_err(), "word mutation undetected");
                let mut bad = arena2.clone();
                let (i, j) = (n2 as usize / 4, n2 as usize / 4 + 1);
                bad.swap(4 * i + 2, 4 * j + 2);
                bad.swap(4 * i + 3, 4 * j + 3);
                let same = arena2[4 * i + 2..4 * i + 4] == arena2[4 * j + 2..4 * j + 4];
                assert!(same || iso(&edges[hdr_words..], n1, &bad, n2).is_err(), "label swap undetected");
            }
            match iso(&edges[hdr_words..], n1, &arena2, n2) {
                Ok(()) if w1 == w2 && ret1 == ret2 => ok += 1,
                Ok(()) => eprintln!("block {}: widest {w1}/{w2} or ret_start differ", b.id),
                Err(e) => eprintln!("block {}: {e}", b.id),
            }
            tot_nodes += u64::from(n1) - 1;
        } else {
            tot_nodes += u64::from(n1.max(n2)).saturating_sub(1);
        }
    }
    println!(
        "blocks {} mode {mode} exact_iso {ok} strips {tot_ns} nodes {tot_nodes} nodes/strip {:.4} \
         fused_patches {tot_patch} patches/strip {:.4} bytes_with_strips/blk {:.2}",
        blocks.len(),
        tot_nodes as f64 / tot_ns as f64,
        tot_patch as f64 / tot_ns as f64,
        tot_bytes_with as f64 / blocks.len() as f64
    );
}

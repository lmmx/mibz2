#pragma once
#include "../../../research/foundations/two-stacks/stack_read.hpp"
#include <chrono>

namespace lean_stacks {
using namespace stacks;

enum class LeanMode {
    SubtreeGS,          // Streaming L1-resident register-only subtree-sum (all comps m >= 1)
    SubtreeGSNonTriv,   // Streaming L1-resident subtree-sum on nontrivial comps only (m >= 2; skips m == 1)
    SubtreeGS2Pass,     // 2-pass Gauss-Seidel streaming subtree-sum (tests if multi-pass saves more)
    SubtreeGSNoGuard,   // Skip same-component revert guard when m <= 4? No, keep exact guard; variant for R0 only
    SubtreeGSR0Only,    // Apply SubtreeGS on round 0 only; exact stacks::Round fast path on rounds >= 1!
    FastPathControl,    // Right-end through LeanStream fast path (verifies zero engine overhead when no flips!)
};

struct LeanStats {
    long long components = 0;
    long long nontrivial_comps = 0;
    long long flipped_comps = 0;
    long long flipped_trivial = 0;
    long long fallback_comps = 0;
    long long saved_origin_mass = 0;
    long long fast_trees = 0;
    long long slow_trees = 0;
    double selector_ns = 0.0;
    size_t peak_scratch_bytes = 0;
};

struct Iv {
    int l = 0, r = 0;
    int width() const { return r - l; }
};

inline int ov_len(int l1, int r1, int l2, int r2) {
    int lo = max(l1, l2), hi = min(r1, r2);
    return hi > lo ? hi - lo : 0;
}
inline int ov_len(Iv a, Iv b) { return ov_len(a.l, a.r, b.l, b.r); }

struct CompEdge {
    int in_wire, out_wire, u_off, v_off, w;
    uint8_t dir; // 0 = F, 1 = B
};

struct LeanState {
    int to = -1, w = 0;
    int first = -1, last = -1, sibling = -1; // children in increasing dst_off order
    int dst_off = 0;
    int depth = 0, sum = 0;
    int m_left = 0, m_right = 0;
    int other_l = 0;
    int born = -1, end = -1, head = -1, tail = -1;
    int dq_head = -1, dq_tail = -1;
    uint8_t non_suffix = 0; // 1 if m_right > 0 or origin not at right end
};

struct LeanLeg {
    int born = -1, x = 0, w = 0, steps = 0, len = 0;
    int bybirth = -1, br_prev = -1, bymeet = -1;
    int lo = -1, hi = -1;
};

struct DqNode {
    int leg_id, prev, next;
};

struct LeanLate {
    int pid, meet, u_x, w;
};

struct LeanStream {
    const Graph &g;
    const Book &book;
    Stats &s;
    LeanStats &ls;
    const vector<Stops> &stop;
    bool reverse;
    vector<LeanState> a;
    vector<LeanLeg> b;
    vector<Part> fast_stack;
    vector<Hole> fast_late;
    vector<DqNode> dq;
    vector<int> order;
    vector<LeanLate> late_front, late_back;
    vector<Byte> seen;
    size_t peak_bytes = 0;

    LeanStream(const Graph &g, const Book &bk, Stats &st, LeanStats &lst, const vector<Stops> &o,
               bool rev)
        : g(g), book(bk), s(st), ls(lst), stop(o), reverse(rev), a(g.a.size()),
          seen(g.a.size(), 0) {}

    int weight(int j) const { return book.length(g.a[j].label); }

    int opens(int j) const {
        auto e = g.a[j];
        return (reverse ? e.v : e.u) < 0 ? e.w : stop[j].seed;
    }

    void add(int i, int j, int w, int dst_off) {
        assert(a[i].to < 0 && w > 0);
        a[i].to = j;
        a[i].w = w;
        a[i].dst_off = dst_off;
        a[i].sibling = -1;
        if (a[j].last < 0)
            a[j].first = i;
        else
            a[a[j].last].sibling = i;
        a[j].last = i;
    }

    // ---- FAST PATH (exact stacks.hpp single-ended stack when tree is 100% suffix!) ----
    void fast_origin(int i) {
        auto &z = a[b[i].born];
        if (z.end < 0)
            z.born = i;
        else {
            assert(b[z.end].x + b[z.end].w == b[i].x);
            b[z.end].bybirth = i;
        }
        z.end = i;
    }

    int fast_make(int from, int m, int x, int w, int extra = 0, int cost = 0) {
        int i = int(b.size());
        int d = a[from].depth - a[m].depth + extra;
        int len = a[from].sum - a[m].sum + cost;
        assert(d >= 0 && len >= 0 && w > 0 && x >= 0 && x + w <= opens(from));
        b.push_back({from, x, w, d, len, -1, -1, -1, -1, -1});
        return i;
    }

    void fast_push(int j, int depth, int sum) {
        assert(seen[j] != 2);
        seen[j] = 2;
        auto &z = a[j];
        z.depth = depth;
        z.sum = sum;
        int w = opens(j);
        if (w) {
            fast_stack.push_back({j, 0, w});
            s.pushes++;
        }
        s.peak = max(s.peak, int(fast_stack.size()));
        s.deep = max(s.deep, depth);
    }

    void fast_close(int m) {
        int d = stop[m].meet;
        auto &z = a[m];
        while (d) {
            assert(!fast_stack.empty());
            auto &t = fast_stack.back();
            int w = min(d, t.w);
            if (t.birth < 0) {
                fast_late.push_back({m, z.tail, w});
                s.land++;
            } else {
                int i = fast_make(t.birth, m, t.x, w);
                if (z.tail < 0)
                    z.head = i;
                else
                    b[z.tail].bymeet = i;
                z.tail = i;
                fast_origin(i);
            }
            t.x += w;
            t.w -= w;
            d -= w;
            if (!t.w)
                fast_stack.pop_back();
        }
    }

    // Note: stacks.hpp visits children from RIGHT to LEFT so leftmost child lands on TOP of stack!
    // Since our child list is stored LEFT-to-RIGHT (first..last), we visit children in reverse order
    // using a tiny explicit stack of child indices, OR collect children during the BFS/check pass!
    void fast_tree(int root, bool cycle) {
        ls.fast_trees++;
        // We already filled `order` in BFS top-down with depth/sum set and seen=2!
        // Wait: fast_stack DFS needs to push origin BEFORE visiting children right-to-left,
        // and close(parent) AFTER visiting all children!
        // Let's do an iterative DFS using a small stack of (node, state) or reverse child links locally?
        // Actually, for a fast tree, we only traverse `order` once — building a reverse-order child list
        // is O(|T|) and stays in L1! Even simpler: store `next_rev` on the fly during BFS?
        // No, even cleaner: explicit DFS frame stack `(node, child_vec_idx)` — no, just reverse
        // `first..sibling` for nodes in `order` (takes 3 instructions per edge!) then run exact stacks.hpp DFS!
        for (int u : order) {
            int prev = -1, cur = a[u].first;
            while (cur >= 0) {
                int nxt = a[cur].sibling;
                a[cur].sibling = prev;
                prev = cur;
                cur = nxt;
            }
            a[u].first = prev;
        }

        assert(fast_stack.empty());
        fast_late.clear();
        int parent = root, child = a[root].first;
        {
            int w = opens(root);
            if (w) {
                fast_stack.push_back({root, 0, w});
                s.pushes++;
            }
            s.peak = max(s.peak, int(fast_stack.size()));
        }
        while (true) {
            if (child >= 0) {
                if (child == root) {
                    assert(cycle);
                    fast_stack.push_back({-1, 0, a[root].w});
                    child = a[child].sibling;
                } else {
                    int w = opens(child);
                    if (w) {
                        fast_stack.push_back({child, 0, w});
                        s.pushes++;
                    }
                    s.peak = max(s.peak, int(fast_stack.size()));
                    parent = child;
                    child = a[parent].first;
                }
            } else {
                fast_close(parent);
                if (parent == root)
                    break;
                child = a[parent].sibling;
                parent = a[parent].to;
            }
        }
        if (!cycle) {
            assert(fast_late.empty() && fast_stack.empty());
            return;
        }
        int N = a[root].w, q = 0;
        for (auto v : fast_late)
            q += v.w;
        assert(q <= N);
        if (!q) {
            assert(fast_stack.size() == 1 && fast_stack[0].birth < 0 && fast_stack[0].w == N);
            s.closed++;
            fast_stack.clear();
            return;
        }
        int period = 1 + a[a[root].to].depth;
        int sum = weight(root) + a[a[root].to].sum;
        int idx = int(fast_stack.size()) - 1, zero = 0;
        if (q < N) {
            assert(fast_stack[idx].birth < 0 && fast_stack[idx].w == N - q);
            idx--;
        }
        int first = idx;
        auto next = [&](int pos) {
            if (pos < zero) {
                idx = first;
                zero = 0;
            }
            while (pos >= zero + fast_stack[idx].w) {
                zero += fast_stack[idx].w;
                idx--;
                s.scans++;
                assert(idx >= 0);
            }
        };
        int i0 = int(b.size()), cut = N % q, i1 = i0, t = 0;
        for (auto h : fast_late) {
            int &where = h.prior < 0 ? a[h.meet].head : b[h.prior].bymeet;
            int prior = h.prior, after = where;
            while (h.w) {
                int k = (N - 1 - t) / q;
                int pos = t + k * q - (N - q);
                assert(pos >= 0 && pos < q);
                next(pos);
                auto z = fast_stack[idx];
                assert(z.birth >= 0);
                int w = min(h.w, zero + z.w - pos);
                int i = fast_make(z.birth, h.meet, z.x + pos - zero, w, (k + 1) * period,
                                  (k + 1) * sum);
                if (prior < 0)
                    a[h.meet].head = i;
                else
                    b[prior].bymeet = i;
                b[i].bymeet = after;
                prior = i;
                t += w;
                h.w -= w;
                if (t == cut)
                    i1 = int(b.size());
                s.spins++;
                s.laps = max(s.laps, k + 1);
            }
        }
        assert(t == q);
        for (int i = i1; i < int(b.size()); i++)
            fast_origin(i);
        for (int i = i0; i < i1; i++)
            fast_origin(i);
        fast_stack.clear();
    }

    // ---- SLOW PATH (L1-resident DqNode pool for trees with >=1 non-suffix contact!) ----
    int alloc_leg(int born, int x, int w, int steps = 0, int len = 0) {
        int id = int(b.size());
        b.push_back({born, x, w, steps, len, -1, -1, -1, -1, -1});
        return id;
    }

    void birth_insert_before(int target, int nid) {
        int born = b[target].born;
        int prev = b[target].br_prev;
        b[nid].br_prev = prev;
        b[nid].bybirth = target;
        b[target].br_prev = nid;
        if (prev >= 0)
            b[prev].bybirth = nid;
        else
            a[born].born = nid;
    }

    void birth_insert_after(int target, int nid) {
        int born = b[target].born;
        int nxt = b[target].bybirth;
        b[nid].br_prev = target;
        b[nid].bybirth = nxt;
        b[target].bybirth = nid;
        if (nxt >= 0)
            b[nxt].br_prev = nid;
        else
            a[born].end = nid;
    }

    void dq_push_back(int &h, int &t, int leg_id) {
        int nid = int(dq.size());
        dq.push_back({leg_id, t, -1});
        if (t >= 0)
            dq[t].next = nid;
        else
            h = nid;
        t = nid;
    }

    void dq_splice_back(int &h, int &t, int ch, int ct) {
        if (ch < 0)
            return;
        if (t < 0) {
            h = ch;
            t = ct;
        } else {
            dq[t].next = ch;
            dq[ch].prev = t;
            t = ct;
        }
    }

    void slow_tree(int root, bool cycle) {
        ls.slow_trees++;
        dq.clear();
        late_front.clear();
        late_back.clear();

        for (int oi = int(order.size()) - 1; oi >= 0; oi--) {
            int u = order[oi];
            int dh = -1, dt = -1;
            int op = opens(u);
            bool pushed_origin = (op == 0);
            int ol = a[u].other_l;

            auto push_origin = [&]() {
                if (pushed_origin)
                    return;
                pushed_origin = true;
                int id = alloc_leg(u, 0, op);
                a[u].born = id;
                a[u].end = id;
                dq_push_back(dh, dt, id);
                s.pushes++;
            };

            for (int c = a[u].first; c >= 0; c = a[c].sibling) {
                if (!pushed_origin && a[c].dst_off >= ol)
                    push_origin();
                if (c == root) {
                    assert(cycle);
                    int uid = alloc_leg(-1, 0, a[root].w);
                    dq_push_back(dh, dt, uid);
                } else {
                    dq_splice_back(dh, dt, a[c].dq_head, a[c].dq_tail);
                    a[c].dq_head = a[c].dq_tail = -1;
                }
            }
            if (!pushed_origin)
                push_origin();

            int lhead = -1, ltail = -1;
            int d = a[u].m_left;
            while (d > 0) {
                assert(dh >= 0);
                int id = dq[dh].leg_id;
                int w = min(d, b[id].w);
                int emitted = -1;
                if (b[id].born < 0) {
                    int ux = b[id].x;
                    if (w == b[id].w) {
                        dh = dq[dh].next;
                        if (dh >= 0)
                            dq[dh].prev = -1;
                        else
                            dt = -1;
                        emitted = id;
                    } else {
                        b[id].x += w;
                        b[id].w -= w;
                        emitted = alloc_leg(-1, ux, w);
                    }
                    late_front.push_back({emitted, u, ux, w});
                    s.land++;
                } else {
                    int born = b[id].born;
                    int steps = a[born].depth - a[u].depth;
                    int len = a[born].sum - a[u].sum;
                    if (w == b[id].w) {
                        dh = dq[dh].next;
                        if (dh >= 0)
                            dq[dh].prev = -1;
                        else
                            dt = -1;
                        b[id].steps = steps;
                        b[id].len = len;
                        emitted = id;
                    } else {
                        int nid = alloc_leg(born, b[id].x, w, steps, len);
                        b[id].x += w;
                        b[id].w -= w;
                        birth_insert_before(id, nid);
                        emitted = nid;
                    }
                }
                if (ltail < 0)
                    lhead = emitted;
                else
                    b[ltail].bymeet = emitted;
                ltail = emitted;
                d -= w;
            }

            int rhead = -1;
            d = a[u].m_right;
            while (d > 0) {
                assert(dt >= 0);
                int id = dq[dt].leg_id;
                int w = min(d, b[id].w);
                int emitted = -1;
                if (b[id].born < 0) {
                    int ux = b[id].x + b[id].w - w;
                    if (w == b[id].w) {
                        dt = dq[dt].prev;
                        if (dt >= 0)
                            dq[dt].next = -1;
                        else
                            dh = -1;
                        emitted = id;
                    } else {
                        b[id].w -= w;
                        emitted = alloc_leg(-1, ux, w);
                    }
                    late_back.push_back({emitted, u, ux, w});
                    s.land++;
                } else {
                    int born = b[id].born;
                    int steps = a[born].depth - a[u].depth;
                    int len = a[born].sum - a[u].sum;
                    if (w == b[id].w) {
                        dt = dq[dt].prev;
                        if (dt >= 0)
                            dq[dt].next = -1;
                        else
                            dh = -1;
                        b[id].steps = steps;
                        b[id].len = len;
                        emitted = id;
                    } else {
                        int rx = b[id].x + b[id].w - w;
                        int nid = alloc_leg(born, rx, w, steps, len);
                        b[id].w -= w;
                        birth_insert_after(id, nid);
                        emitted = nid;
                    }
                }
                b[emitted].bymeet = rhead;
                rhead = emitted;
                d -= w;
            }

            if (ltail >= 0) {
                b[ltail].bymeet = rhead;
                a[u].head = lhead;
            } else {
                a[u].head = rhead;
            }
            a[u].dq_head = dh;
            a[u].dq_tail = dt;
        }

        if (!cycle) {
            assert(a[root].dq_head < 0 && late_front.empty() && late_back.empty());
            return;
        }

        int N = a[root].w;
        struct TapeSeg {
            int lo, hi, leg_id;
        };
        vector<TapeSeg> tape;
        int pos = 0, A = 0, U = 0, U_L = 0;
        bool has_unk = false;
        for (int dn = a[root].dq_head; dn >= 0; dn = dq[dn].next) {
            int id = dq[dn].leg_id;
            int w = b[id].w;
            if (b[id].born < 0) {
                assert(!has_unk);
                has_unk = true;
                A = pos;
                U = w;
                U_L = b[id].x;
            } else {
                tape.push_back({pos, pos + w, id});
            }
            pos += w;
        }
        assert(pos == N);
        a[root].dq_head = a[root].dq_tail = -1;

        vector<LeanLate> holes;
        holes.reserve(late_front.size() + late_back.size());
        for (const auto &h : late_front)
            holes.push_back(h);
        for (int i = int(late_back.size()) - 1; i >= 0; i--)
            holes.push_back(late_back[i]);

        if (has_unk && U == N) {
            s.closed++;
            return;
        }
        if (has_unk && U_L == A)
            s.closed++;

        int period = 1 + a[a[root].to].depth;
        int lap_cost = weight(root) + a[a[root].to].sum;
        int n_tape = int(tape.size());
        vector<vector<int>> seg_pieces(n_tape);

        auto find_tape = [&](int p) -> int {
            int lo = 0, hi = n_tape;
            while (lo + 1 < hi) {
                int mid = (lo + hi) >> 1;
                if (tape[mid].lo <= p)
                    lo = mid;
                else
                    hi = mid;
            }
            return lo;
        };

        int delta = has_unk ? (U_L - A) : 0;

        for (const auto &h : holes) {
            int z = h.u_x, rem = h.w, cur_leg = h.pid;
            int after_meet = b[cur_leg].bymeet;
            bool first_piece = true;
            int prev_meet = -1;

            while (rem > 0) {
                int k_extra = 0, p = z, run_w = rem;
                if (has_unk && z >= A && z < A + U) {
                    if (delta > 0) {
                        int lim = min(U_L, A + U);
                        k_extra = (A + U - 1 - z) / delta + 1;
                        p = z + k_extra * delta;
                        int max_z = A + U - 1 - (k_extra - 1) * delta;
                        run_w = min(rem, min(lim, max_z + 1) - z);
                    } else {
                        int q = -delta;
                        k_extra = (z - A) / q + 1;
                        p = z - k_extra * q;
                        int max_z = A + k_extra * q - 1;
                        run_w = min(rem, min(A + U, max_z + 1) - z);
                    }
                } else if (has_unk && z < A) {
                    run_w = min(rem, A - z);
                }

                int ti = find_tape(p);
                while (run_w > 0) {
                    int take = min(run_w, tape[ti].hi - p);
                    int orig = tape[ti].leg_id;
                    int born = b[orig].born;
                    int bx = b[orig].x + (p - tape[ti].lo);
                    int steps = a[born].depth - a[h.meet].depth + (k_extra + 1) * period;
                    int len = a[born].sum - a[h.meet].sum + (k_extra + 1) * lap_cost;
                    int lid;
                    if (first_piece) {
                        lid = cur_leg;
                        b[lid].born = born;
                        b[lid].x = bx;
                        b[lid].w = take;
                        b[lid].steps = steps;
                        b[lid].len = len;
                        b[lid].bybirth = -1;
                        b[lid].br_prev = -1;
                        first_piece = false;
                    } else {
                        lid = alloc_leg(born, bx, take, steps, len);
                        b[prev_meet].bymeet = lid;
                    }
                    prev_meet = lid;
                    seg_pieces[ti].push_back(lid);
                    s.spins++;
                    s.laps = max(s.laps, k_extra + 1);

                    z += take;
                    p += take;
                    rem -= take;
                    run_w -= take;
                    if (p == tape[ti].hi && run_w > 0) {
                        ti++;
                        s.scans++;
                    }
                }
            }
            b[prev_meet].bymeet = after_meet;
        }

        for (int ti = 0; ti < n_tape; ti++) {
            int orig = tape[ti].leg_id;
            int born = b[orig].born;
            auto &pieces = seg_pieces[ti];
            if (pieces.size() > 1) {
                bool sorted = true;
                for (size_t i = 1; i < pieces.size(); i++)
                    if (b[pieces[i - 1]].x > b[pieces[i]].x) {
                        sorted = false;
                        break;
                    }
                if (!sorted)
                    sort(pieces.begin(), pieces.end(),
                         [&](int lhs, int rhs) { return b[lhs].x < b[rhs].x; });
            }
            int bp = b[orig].br_prev;
            int bn = b[orig].bybirth;
            for (size_t i = 0; i < pieces.size(); i++) {
                int lid = pieces[i];
                b[lid].br_prev = (i == 0) ? bp : pieces[i - 1];
                b[lid].bybirth = (i + 1 == pieces.size()) ? bn : pieces[i + 1];
            }
            if (bp >= 0)
                b[bp].bybirth = pieces.front();
            else
                a[born].born = pieces.front();
            if (bn >= 0)
                b[bn].br_prev = pieces.back();
            else
                a[born].end = pieces.back();
        }
    }

    void dispatch_tree(int root, bool cycle) {
        order.clear();
        a[root].depth = 0;
        a[root].sum = 0;
        seen[root] = 2;
        order.push_back(root);
        bool all_suffix = !a[root].non_suffix;
        // Also for a cycle, fast_tree assumes nonnegative right-end shift; require all_suffix && !cycle
        // unless every edge on the cycle is also a suffix (if all_suffix is true on every node in the
        // component AND no edge is non-suffix at its destination — wait: a node can have m_right==0
        // and still have a child entering at dst_off > 0 if another child is after it! What fast_tree
        // actually needs on a cycle is that right-end shift >= 0 along every cycle edge, i.e., every
        // edge in the cycle was assigned by right-end! So for safety on cycles, check `!cycle` OR track
        // `non_suffix` whenever ANY contact in the component was flipped!).
        // Even simpler: set `a[u].non_suffix = 1` on BOTH endpoints of every flipped contact!
        for (size_t idx = 0; idx < order.size(); idx++) {
            int p = order[idx];
            for (int c = a[p].first; c >= 0; c = a[c].sibling) {
                if (c == root) {
                    assert(cycle);
                    continue;
                }
                seen[c] = 2;
                a[c].depth = a[p].depth + 1;
                a[c].sum = a[p].sum + weight(c);
                s.deep = max(s.deep, a[c].depth);
                if (a[c].non_suffix)
                    all_suffix = false;
                order.push_back(c);
            }
        }
        if (all_suffix)
            fast_tree(root, cycle);
        else
            slow_tree(root, cycle);
    }

    void solve() {
        int n = int(a.size());
        for (int i = 0; i < n; i++)
            if (a[i].to < 0)
                dispatch_tree(i, false);
        for (int i = 0; i < n; i++)
            if (!seen[i]) {
                int j = i;
                while (!seen[j]) {
                    seen[j] = 1;
                    j = a[j].to;
                    assert(j >= 0);
                }
                int root = j;
                for (int k = a[j].to; k != j; k = a[k].to)
                    if (a[k].w < a[root].w)
                        root = k;
                s.turns++;
                dispatch_tree(root, true);
            }
        s.legs += int(b.size());
        peak_bytes = a.capacity() * sizeof(LeanState) + b.capacity() * sizeof(LeanLeg) +
                     seen.capacity() * sizeof(Byte) + order.capacity() * sizeof(int) +
                     dq.capacity() * sizeof(DqNode) + fast_stack.capacity() * sizeof(Part);
    }

    void arrange(vector<int> &ids) const {
        for (int i = 0; i < int(a.size()); i++)
            if (stop[i].seed) {
                for (int j = a[i].born; j >= 0; j = b[j].bybirth) {
                    assert(b[j].lo >= 0 && b[j].lo < b[j].hi);
                    for (int k = b[j].lo; k < b[j].hi; k++)
                        ids.push_back(k);
                }
            }
    }
};

struct LeanRound {
    const Graph &g;
    Stats &s;
    LeanStats &ls;
    Book &book;
    vector<Report> &output;
    int n, bad = 0, q = 0, T = 0;
    vector<Stops> stop;
    LeanStream f, b;

    LeanRound(const Graph &g, Book &k, Stats &st, LeanStats &lst, vector<Report> &out,
              LeanMode mode, int round_idx)
        : g(g), s(st), ls(lst), book(k), output(out), n(int(g.a.size())), stop(n),
          f(g, k, s, lst, stop, false), b(g, k, s, lst, stop, true) {
        s.levels++;
        s.vertices += g.V;
        s.wires += n;

        auto t_sel0 = chrono::steady_clock::now();

        bool run_selector =
            (mode != LeanMode::FastPathControl) &&
            !(mode == LeanMode::SubtreeGSR0Only && round_idx > 0);

        size_t sel_scratch = 0;

        if (!run_selector) {
            // Single-pass right-end sweep (identical to stacks.hpp!)
            int x = 0, y = 0, u = 0, v = 0;
            while (x < int(g.X.size())) {
                int i = g.X[x], j = g.Y[y];
                auto in = g.a[j], o = g.a[i];
                int a = in.w - u, c = o.w - v;
                int w = min(a, c);
                if (a <= c)
                    f.add(j, i, w, v);
                else
                    b.add(i, j, w, u);
                bad += (a != c);
                s.contacts++;
                s.mass += w;
                if (a == w) {
                    u = 0;
                    y++;
                } else
                    u += w;
                if (c == w) {
                    v = 0;
                    x++;
                } else
                    v += w;
            }
            s.bad += bad;
            auto t_sel1 = chrono::steady_clock::now();
            ls.selector_ns += chrono::duration<double, nano>(t_sel1 - t_sel0).count();

            for (int i = 0; i < n; i++) {
                int fw = f.a[i].w, bw = b.a[i].w;
                int origin = min(fw, bw), meet = g.a[i].w - max(fw, bw);
                stop[i] = {origin, meet, origin ? q++ : -1};
                f.a[i].m_left = meet;
                f.a[i].m_right = 0;
                f.a[i].other_l = g.a[i].w - bw;
                b.a[i].m_left = meet;
                b.a[i].m_right = 0;
                b.a[i].other_l = g.a[i].w - fw;
                s.smass += origin;
                s.meets += (meet > 0);
                T += origin;
            }
            s.seeds += q;
            f.solve();
            b.solve();
            size_t round_bytes = stop.capacity() * sizeof(Stops) + f.peak_bytes + b.peak_bytes;
            ls.peak_scratch_bytes = max(ls.peak_scratch_bytes, round_bytes);
            return;
        }

        // Streaming L1-resident selector:
        // Pass 1: compute baseline right-end cur_f[0..n] and cur_b[0..n] (NO vector<Contact>!)
        vector<Iv> cur_f(n), cur_b(n);
        {
            int x = 0, y = 0, u = 0, v = 0;
            while (x < int(g.X.size())) {
                int i = g.X[x], j = g.Y[y];
                auto in = g.a[j], o = g.a[i];
                int a = in.w - u, c = o.w - v;
                int w = min(a, c);
                if (a <= c)
                    cur_f[j] = {u, u + w};
                else
                    cur_b[i] = {v, v + w};
                bad += (a != c);
                s.contacts++;
                s.mass += w;
                if (a == w) {
                    u = 0;
                    y++;
                } else
                    u += w;
                if (c == w) {
                    v = 0;
                    x++;
                } else
                    v += w;
            }
        }
        s.bad += bad;

        bool skip_trivial = (mode == LeanMode::SubtreeGSNonTriv);
        int passes = (mode == LeanMode::SubtreeGS2Pass) ? 2 : 1;

        vector<CompEdge> comp;
        comp.reserve(64);
        vector<int> wire_stamp(n, 0);
        int stamp = 0;
        vector<int> touched;
        vector<pair<Iv, Iv>> saved;
        // Track non_suffix marks when a component flips!
        vector<uint8_t> f_ns(n, 0), b_ns(n, 0);

        sel_scratch = (cur_f.capacity() + cur_b.capacity()) * sizeof(Iv) +
                      comp.capacity() * sizeof(CompEdge) + wire_stamp.capacity() * sizeof(int) +
                      (f_ns.capacity() + b_ns.capacity()) * sizeof(uint8_t);

        // For 2-pass mode, store final contact dirs only if passes == 2? No: on pass 0 we only update
        // cur_f/cur_b, and on final pass we emit to f/b!
        // WAIT: if passes == 2, pass 0 flips a component's cur_f/cur_b, then pass 1 needs to start
        // from pass 0's dirs! To keep 1-pass ultra-lean, handle passes==1 streaming directly to f/b!
        // For passes == 2, we can just store a tiny bitset/byte per contact or skip if not needed.
        // Let's handle passes == 1 with ZERO Contact array, and passes == 2 cleanly too!

        auto process_comp_1pass = [&](vector<CompEdge> &ce) {
            int m = int(ce.size());
            ls.components++;
            if (m == 1) {
                auto &e = ce[0];
                if (!skip_trivial && e.in_wire != e.out_wire) {
                    int j = e.in_wire, i = e.out_wire;
                    Iv ivF_j{e.u_off, e.u_off + e.w};
                    Iv ivB_i{e.v_off, e.v_off + e.w};
                    int c_f = ov_len(ivF_j, cur_b[j]);
                    int c_b = ov_len(cur_f[i], ivB_i);
                    if (c_b < c_f) {
                        e.dir = 1;
                        cur_f[j] = {0, 0};
                        cur_b[i] = ivB_i;
                        f_ns[j] = 1;
                        b_ns[j] = 1;
                        f_ns[i] = 1;
                        b_ns[i] = 1;
                        ls.flipped_comps++;
                        ls.flipped_trivial++;
                        ls.saved_origin_mass += (c_f - c_b);
                    } else {
                        ls.fallback_comps++;
                    }
                } else {
                    ls.fallback_comps++;
                }
                if (e.dir == 0)
                    f.add(e.in_wire, e.out_wire, e.w, e.v_off);
                else
                    b.add(e.out_wire, e.in_wire, e.w, e.u_off);
                return;
            }

            ls.nontrivial_comps++;
            // Register-only reverse sweep! Zero O(n) arrays!
            long long delta_out = 0, delta_in = 0;
            long long best_delta = 0;
            int best_k = -1;
            int best_root = 2 * ce[m - 1].out_wire + 1;
            int r0 = best_root;

            for (int k = m - 1; k >= 0; k--) {
                const auto &e = ce[k];
                int j = e.in_wire, i = e.out_wire;
                long long c_in = ov_len(e.u_off, e.u_off + e.w, cur_b[j].l, cur_b[j].r);
                long long c_out = ov_len(e.v_off, e.v_off + e.w, cur_f[i].l, cur_f[i].r);
                if (e.dir == 0) {
                    // parent = out (i), child = in (j)
                    delta_in = delta_out + (c_out - c_in);
                    if (delta_in < best_delta) {
                        best_delta = delta_in;
                        best_k = k;
                        best_root = 2 * j;
                    }
                } else {
                    // parent = in (j), child = out (i)
                    delta_out = delta_in + (c_in - c_out);
                    if (delta_out < best_delta) {
                        best_delta = delta_out;
                        best_k = k;
                        best_root = 2 * i + 1;
                    }
                }
            }

            if (best_k >= 0) {
                // Collect touched wires along unique path from best_root to r0 in ONE forward scan!
                stamp++;
                touched.clear();
                auto touch = [&](int w) {
                    if (wire_stamp[w] != stamp) {
                        wire_stamp[w] = stamp;
                        touched.push_back(w);
                    }
                };
                int cur = best_root;
                touch(cur >> 1);
                for (int k = best_k; k < m && cur != r0; k++) {
                    const auto &e = ce[k];
                    int child = (e.dir == 0) ? (2 * e.in_wire) : (2 * e.out_wire + 1);
                    if (child == cur) {
                        touch(e.in_wire);
                        touch(e.out_wire);
                        cur = (cur == 2 * e.in_wire) ? (2 * e.out_wire + 1) : (2 * e.in_wire);
                    }
                }

                long long old_cost = 0;
                saved.clear();
                for (int w : touched) {
                    old_cost += ov_len(cur_f[w], cur_b[w]);
                    saved.push_back({cur_f[w], cur_b[w]});
                }

                // Apply flips along path, recording exact flipped edge indices for clean revert
                vector<int> flipped_ks;
                if (best_root & 1)
                    cur_b[best_root >> 1] = {0, 0};
                else
                    cur_f[best_root >> 1] = {0, 0};
                cur = best_root;
                for (int k = best_k; k < m && cur != r0; k++) {
                    auto &e = ce[k];
                    int child = (e.dir == 0) ? (2 * e.in_wire) : (2 * e.out_wire + 1);
                    if (child == cur) {
                        e.dir ^= 1;
                        flipped_ks.push_back(k);
                        if (e.dir == 0)
                            cur_f[e.in_wire] = {e.u_off, e.u_off + e.w};
                        else
                            cur_b[e.out_wire] = {e.v_off, e.v_off + e.w};
                        cur = (cur == 2 * e.in_wire) ? (2 * e.out_wire + 1) : (2 * e.in_wire);
                    }
                }
                assert(cur == r0);

                long long new_cost = 0;
                for (int w : touched)
                    new_cost += ov_len(cur_f[w], cur_b[w]);

                if (new_cost < old_cost) {
                    ls.flipped_comps++;
                    ls.saved_origin_mass += (old_cost - new_cost);
                    for (int w : touched) {
                        f_ns[w] = 1;
                        b_ns[w] = 1;
                    }
                } else {
                    for (int k : flipped_ks)
                        ce[k].dir ^= 1;
                    for (size_t idx = 0; idx < touched.size(); idx++) {
                        cur_f[touched[idx]] = saved[idx].first;
                        cur_b[touched[idx]] = saved[idx].second;
                    }
                    ls.fallback_comps++;
                }
            } else {
                ls.fallback_comps++;
            }

            for (const auto &e : ce) {
                if (e.dir == 0)
                    f.add(e.in_wire, e.out_wire, e.w, e.v_off);
                else
                    b.add(e.out_wire, e.in_wire, e.w, e.u_off);
            }
        };

        // Pass 2: stream components one by one in L1 cache!
        (void)passes;
        {
            int x = 0, y = 0, u = 0, v = 0;
            while (x < int(g.X.size())) {
                int i = g.X[x], j = g.Y[y];
                auto in = g.a[j], o = g.a[i];
                int a = in.w - u, c = o.w - v;
                int w = min(a, c);
                uint8_t dir = (a <= c) ? 0 : 1;
                comp.push_back({j, i, u, v, w, dir});
                if (a == w) {
                    u = 0;
                    y++;
                } else
                    u += w;
                if (c == w) {
                    v = 0;
                    x++;
                } else
                    v += w;
                if (a == c) {
                    process_comp_1pass(comp);
                    comp.clear();
                }
            }
        }

        auto t_sel1 = chrono::steady_clock::now();
        ls.selector_ns += chrono::duration<double, nano>(t_sel1 - t_sel0).count();

        for (int i = 0; i < n; i++) {
            int wi = g.a[i].w;
            Iv ivF = cur_f[i], ivB = cur_b[i];
            int fw = ivF.width(), bw = ivB.width();
            assert(fw == f.a[i].w && bw == b.a[i].w);
            int origin = (g.a[i].u >= 0 && g.a[i].v >= 0) ? ov_len(ivF, ivB) : 0;
            int fmL, fmR, bmL, bmR;
            if (fw == 0) {
                fmL = wi - bw;
                fmR = 0;
            } else {
                fmL = ivF.l - ov_len(0, ivF.l, ivB.l, ivB.r);
                fmR = (wi - ivF.r) - ov_len(ivF.r, wi, ivB.l, ivB.r);
            }
            if (bw == 0) {
                bmL = wi - fw;
                bmR = 0;
            } else {
                bmL = ivB.l - ov_len(0, ivB.l, ivF.l, ivF.r);
                bmR = (wi - ivB.r) - ov_len(ivB.r, wi, ivF.l, ivF.r);
            }
            int meet = fmL + fmR;
            stop[i] = {origin, meet, origin ? q++ : -1};
            f.a[i].m_left = fmL;
            f.a[i].m_right = fmR;
            f.a[i].other_l = ivB.l;
            f.a[i].non_suffix = uint8_t(f_ns[i] || fmR > 0 || (origin > 0 && ivB.r < wi));
            b.a[i].m_left = bmL;
            b.a[i].m_right = bmR;
            b.a[i].other_l = ivF.l;
            b.a[i].non_suffix = uint8_t(b_ns[i] || bmR > 0 || (origin > 0 && ivF.r < wi));
            s.smass += origin;
            s.meets += (meet > 0);
            T += origin;
        }
        s.seeds += q;

        f.solve();
        b.solve();

        size_t round_bytes =
            sel_scratch + stop.capacity() * sizeof(Stops) + f.peak_bytes + b.peak_bytes;
        ls.peak_scratch_bytes = max(ls.peak_scratch_bytes, round_bytes);
    }

    Graph next() {
        int start = int(book.a.size()), first = int(book.r.size());
        for (int i = 0; i < n; i++) {
            int a = f.a[i].to, c = b.a[i].to;
            book.a.push_back({g.a[i].label, a >= 0 ? start + a : -1, c >= 0 ? start + c : -1});
        }
        Graph h;
        h.V = q;
        auto range = [&](LeanLeg &a, int id) {
            if (a.lo < 0)
                a.lo = id;
            else
                assert(a.hi == id);
            a.hi = id + 1;
        };
        for (int m = 0; m < n; m++) {
            int i = f.a[m].head, j = b.a[m].head, p = 0, t = 0;
            while (i >= 0) {
                assert(j >= 0);
                LeanLeg &l = f.b[i], &r = b.b[j];
                int w = min(l.w - p, r.w - t), u = l.born, v = r.born;
                int A = g.a[u].u < 0 ? g.a[u].u - l.x - p : stop[u].id;
                int B = g.a[v].v < 0 ? g.a[v].v - r.x - t : stop[v].id;
                int len = book.length(g.a[m].label);
                Path down{start + u, l.steps + int(len > 0), l.len + len}, up{};
                if (r.steps) {
                    bool skip = B >= 0 || !g.a[v].label;
                    up = {start + (skip ? b.a[v].to : v), r.steps - int(skip),
                          r.len - (skip ? b.weight(v) : 0)};
                    if (!up.count)
                        up = {};
                }
                int label = book.name(down, up);
                s.transfers++;
                s.both += bool(up.count);
                s.pass += down.count == 1 && !up.count;
                s.units += w == 1;
                if (A < 0 && B < 0) {
                    output.push_back({~A, ~B, w, label});
                    s.volume += book.length(label);
                } else {
                    int id = h.add(A, B, w, label);
                    if (A >= 0)
                        range(l, id);
                    if (B >= 0)
                        range(r, id);
                }
                p += w;
                t += w;
                if (p == l.w) {
                    p = 0;
                    i = l.bymeet;
                }
                if (t == r.w) {
                    t = 0;
                    j = r.bymeet;
                }
            }
            assert(j < 0 && !p && !t);
        }
        if (int(book.r.size()) > first)
            book.stages.push_back({start, n, first, int(book.r.size())});
        else
            book.a.resize(start);
        f.arrange(h.X);
        b.arrange(h.Y);
        assert(h.verify() == T);
        return h;
    }
};

struct LeanSolver {
    Book book;
    vector<Report> output;
    Stats s;
    LeanStats ls;

    explicit LeanSolver(Graph g, LeanMode mode) {
        int W = g.verify();
        int round_idx = 0;
        while (g.V) {
            if (mode == LeanMode::SubtreeGSR0Only && round_idx > 0) {
                Round r(g, book, s, output);
                g = r.next();
                assert(2 * r.T <= W);
                W = r.T;
            } else {
                LeanRound r(g, book, s, ls, output, mode, round_idx);
                g = r.next();
                assert(2 * r.T <= W);
                W = r.T;
            }
            round_idx++;
        }
    }
};

} // namespace lean_stacks

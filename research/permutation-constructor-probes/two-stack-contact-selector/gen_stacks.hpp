#pragma once
#include "../../../research/foundations/two-stacks/stack_read.hpp"
#include <chrono>

namespace gen_stacks {
using namespace stacks;

enum class SelectorMode {
    RightEnd,           // Exact right-end contacts through generalized engine (control for engine overhead)
    LeftEnd,            // Left-end root on every component (diagnostic)
    SubtreeFixedJacobi, // One-pass subtree-sum root selector, other-side fixed at right-end baseline; guarded fallback
    SubtreeFixedGS,     // One-pass subtree-sum root selector, Gauss-Seidel (updates cur_f/cur_b per component); guarded fallback
    CaterpillarExact,   // Exact O(|C|) intra-component caterpillar prefix-sum selector (handles i- and i+ in same component)
    CaterpillarR0Only,  // CaterpillarExact on round 0 only, RightEnd on rounds >= 1
    SubtreeR1PlusOnly,  // RightEnd on round 0, SubtreeFixedGS on rounds >= 1
    CaterpillarCount,   // CaterpillarExact minimizing origin count q (tie-break by origin mass T)
    RandomStress,       // Deterministic pseudo-random root per component (verification stress test only)
};

struct RoundDiag {
    long long wires = 0, contacts = 0, comps = 0, nt_comps = 0;
    long long flipped = 0, flipped_trivial = 0, fallback = 0;
    long long origin_mass = 0, origins = 0, saved_mass = 0;
    long long legs = 0, rules = 0;
    double sel_ms = 0, total_ms = 0;
};

struct ExtraStats {
    long long components = 0;
    long long nontrivial_comps = 0;
    long long flipped_comps = 0;
    long long fallback_comps = 0;
    long long saved_origin_mass = 0;
    long long total_origin_mass = 0;
    double selector_ns = 0.0;
    size_t peak_scratch_bytes = 0;
    vector<RoundDiag> per_round;
};

struct Contact {
    int in_wire;
    int out_wire;
    int u_off;
    int v_off;
    int w;
    uint8_t dir; // 0 = F (owned by in_wire), 1 = B (owned by out_wire)
};

struct Interval {
    int l = 0, r = 0;
    int width() const { return r - l; }
};

inline int overlap_len(int l1, int r1, int l2, int r2) {
    int lo = max(l1, l2);
    int hi = min(r1, r2);
    return hi > lo ? hi - lo : 0;
}

inline int overlap_len(Interval a, Interval b) {
    return overlap_len(a.l, a.r, b.l, b.r);
}

struct GenState {
    int to = -1, w = 0;
    int first_child = -1, last_child = -1, next_sibling = -1;
    int dst_off = 0; // slot offset of edge (this -> to) inside `to`
    int depth = 0, sum = 0;
    int m_left = 0, m_right = 0;
    int other_l = 0, other_r = 0; // other-direction assigned interval inside this wire
    int born = -1, end = -1;      // doubly-linked list of legs born at this wire in exact x order
    int head = -1;                // singly-linked list of legs meeting at this wire in exact slot order
    int dq_head = -1, dq_tail = -1;
};

struct GenLeg {
    int born = -1, x = 0, w = 0, steps = 0, len = 0;
    int bybirth = -1, br_prev = -1;
    int bymeet = -1;
    int lo = -1, hi = -1;
    int dq_prev = -1, dq_next = -1;
};

struct GenLate {
    int pid;      // placeholder leg index in b (already linked in meet's bymeet list)
    int meet;     // meeting wire
    int u_x;      // start offset in [0, N)
    int w;        // width
    bool is_back; // popped from right end (back of deque)
};

struct GenStream {
    const Graph &g;
    const Book &book;
    Stats &s;
    const vector<Stops> &stop;
    bool reverse;
    vector<GenState> a;
    vector<GenLeg> b;
    vector<Byte> seen;
    vector<int> order;
    vector<GenLate> late_front, late_back;
    size_t peak_bytes = 0;

    GenStream(const Graph &g, const Book &bk, Stats &st, const vector<Stops> &o, bool rev)
        : g(g), book(bk), s(st), stop(o), reverse(rev), a(g.a.size()), seen(g.a.size(), 0) {}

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
        a[i].next_sibling = -1;
        if (a[j].last_child < 0)
            a[j].first_child = i;
        else
            a[a[j].last_child].next_sibling = i;
        a[j].last_child = i;
    }

    int alloc_leg(int born, int x, int w, int steps = 0, int len = 0) {
        int id = int(b.size());
        b.push_back({born, x, w, steps, len, -1, -1, -1, -1, -1, -1, -1});
        return id;
    }

    void birth_insert_before(int target, int nid) {
        int born = b[target].born;
        assert(born >= 0);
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
        assert(born >= 0);
        int nxt = b[target].bybirth;
        b[nid].br_prev = target;
        b[nid].bybirth = nxt;
        b[target].bybirth = nid;
        if (nxt >= 0)
            b[nxt].br_prev = nid;
        else
            a[born].end = nid;
    }

    void dq_push_back(int &h, int &t, int id) {
        b[id].dq_prev = t;
        b[id].dq_next = -1;
        if (t >= 0)
            b[t].dq_next = id;
        else
            h = id;
        t = id;
    }

    void dq_splice_back(int &h, int &t, int ch, int ct) {
        if (ch < 0)
            return;
        if (t < 0) {
            h = ch;
            t = ct;
        } else {
            b[t].dq_next = ch;
            b[ch].dq_prev = t;
            t = ct;
        }
    }

    void tree(int root, bool cycle) {
        order.clear();
        late_front.clear();
        late_back.clear();

        // Top-down BFS/DFS stack to set depth, sum, and build postorder (reverse of preorder).
        a[root].depth = 0;
        a[root].sum = 0;
        seen[root] = 2;
        order.push_back(root);
        for (size_t idx = 0; idx < order.size(); idx++) {
            int p = order[idx];
            for (int c = a[p].first_child; c >= 0; c = a[c].next_sibling) {
                if (c == root) {
                    assert(cycle);
                    continue;
                }
                assert(seen[c] != 2);
                seen[c] = 2;
                a[c].depth = a[p].depth + 1;
                a[c].sum = a[p].sum + weight(c);
                s.deep = max(s.deep, a[c].depth);
                order.push_back(c);
            }
        }

        // Bottom-up postorder pass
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

            for (int c = a[u].first_child; c >= 0; c = a[c].next_sibling) {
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

            // Pop m_left from front -> append to lhead..ltail in increasing slot order
            int lhead = -1, ltail = -1;
            int d = a[u].m_left;
            while (d > 0) {
                assert(dh >= 0);
                int id = dh;
                int w = min(d, b[id].w);
                int emitted = -1;
                if (b[id].born < 0) {
                    int ux = b[id].x;
                    if (w == b[id].w) {
                        dh = b[id].dq_next;
                        if (dh >= 0)
                            b[dh].dq_prev = -1;
                        else
                            dt = -1;
                        emitted = id;
                    } else {
                        b[id].x += w;
                        b[id].w -= w;
                        emitted = alloc_leg(-1, ux, w);
                    }
                    late_front.push_back({emitted, u, ux, w, false});
                    s.land++;
                } else {
                    int born = b[id].born;
                    int steps = a[born].depth - a[u].depth;
                    int len = a[born].sum - a[u].sum;
                    assert(steps >= 0 && len >= 0);
                    if (w == b[id].w) {
                        dh = b[id].dq_next;
                        if (dh >= 0)
                            b[dh].dq_prev = -1;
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

            // Pop m_right from back -> prepend to rhead..rtail so rhead..rtail is in increasing slot order
            int rhead = -1;
            d = a[u].m_right;
            while (d > 0) {
                assert(dt >= 0);
                int id = dt;
                int w = min(d, b[id].w);
                int emitted = -1;
                if (b[id].born < 0) {
                    int ux = b[id].x + b[id].w - w;
                    if (w == b[id].w) {
                        dt = b[id].dq_prev;
                        if (dt >= 0)
                            b[dt].dq_next = -1;
                        else
                            dh = -1;
                        emitted = id;
                    } else {
                        b[id].w -= w;
                        emitted = alloc_leg(-1, ux, w);
                    }
                    late_back.push_back({emitted, u, ux, w, true});
                    s.land++;
                } else {
                    int born = b[id].born;
                    int steps = a[born].depth - a[u].depth;
                    int len = a[born].sum - a[u].sum;
                    assert(steps >= 0 && len >= 0);
                    if (w == b[id].w) {
                        dt = b[id].dq_prev;
                        if (dt >= 0)
                            b[dt].dq_next = -1;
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

        // Cycle feedback resolution!
        int N = a[root].w;
        struct TapeSeg {
            int lo, hi, leg_id;
        };
        vector<TapeSeg> tape;
        int pos = 0;
        int A = 0, U = 0, U_L = 0, U_R = 0;
        bool has_unk = false;
        for (int id = a[root].dq_head; id >= 0; id = b[id].dq_next) {
            int w = b[id].w;
            if (b[id].born < 0) {
                assert(!has_unk);
                has_unk = true;
                A = pos;
                U = w;
                U_L = b[id].x;
                U_R = U_L + w;
            } else {
                tape.push_back({pos, pos + w, id});
            }
            pos += w;
        }
        assert(pos == N);
        a[root].dq_head = a[root].dq_tail = -1;

        // Combine late_front (increasing u_x in [0, U_L)) and reversed late_back (increasing u_x in [U_R, N)).
        vector<GenLate> holes;
        holes.reserve(late_front.size() + late_back.size());
        for (const auto &h : late_front)
            holes.push_back(h);
        for (int i = int(late_back.size()) - 1; i >= 0; i--)
            holes.push_back(late_back[i]);

        if (has_unk && U == N) {
            assert(holes.empty() && tape.empty());
            s.closed++;
            return;
        }
        if (has_unk && U_L == A) {
            s.closed++;
        }

        int period = 1 + a[a[root].to].depth;
        int lap_cost = weight(root) + a[a[root].to].sum;

        // Verify holes partition [0, U_L) U [U_R, N) (or [0, N) if !has_unk) in strictly increasing order.
        int expect_ux = 0;
        for (const auto &h : holes) {
            if (has_unk && expect_ux == U_L)
                expect_ux = U_R;
            assert(h.u_x == expect_ux);
            expect_ux += h.w;
        }
        if (has_unk && expect_ux == U_L)
            expect_ux = U_R;
        assert(expect_ux == N);

        // We need to resolve every hole in `holes`, splitting each hole into pieces that map
        // to exact subintervals of `tape` segments, AND splice those pieces into BOTH:
        //   (1) the hole's meet list (in-place at h.pid in increasing u_x order), AND
        //   (2) the source TapeSeg's birth list (in exact increasing x order!).
        // To keep birth order exact with zero sorting, we record for each emitted leg its (tape_idx, offset_in_seg, leg_id),
        // or even simpler: because we iterate holes in increasing u_x order, we can resolve each hole directly
        // into its meet list AND attach resolved pieces to each TapeSeg, then sort only within a TapeSeg if needed —
        // wait: actually we can emit the pieces in 4 monotone passes or collect tiny per-TapeSeg bucket!
        // Let's check: how many pieces per TapeSeg? Usually 1! If > 1, insertion sort on a TapeSeg's tiny bucket is O(1)!
        // Even better: let's do exact 2-pointer monotone scans OR binary search `tape` + sort tiny per-TapeSeg list!
        // Wait: let's verify that binary search on `tape` + per-TapeSeg insertion into birth list is BOTH super clean AND fast!
        // Actually, how big can a TapeSeg's bucket be? It could have many holes landing inside ONE wide TapeSeg!
        // So let's NOT use insertion sort — use the EXACT 4-pass monotone order or sort by `x`?
        // Wait: in the 4 monotone regions, `p` is STRICTLY INCREASING within EACH region, and the regions themselves
        // partition `tape` into DISJOINT intervals! Wait: check if the 4 regions are disjoint intervals of `p`:
        //   - Region 0: p in [0, A) (or [0, U_L) when Delta < 0)
        //   - Region 1: rotation half 1 (strictly increasing p in [p_mid, p_hi))
        //   - Region 2: rotation half 2 (strictly increasing p in [p_lo, p_mid))
        //   - Region 3: p in [U_R, N) (or [A+U, N) when Delta < 0)
        // WAIT A SECOND!
        // If we sort ONLY the segments within a TapeSeg that actually received >1 piece, std::sort on those pieces is O(k log k),
        // OR even simpler: split each hole into sub-requests `(p_start, p_end, hole_idx, k_laps, dst_leg_id)`!
        // Wait: if we just map each hole in `holes` in increasing u_x order:
        //   - Each hole `h` gets resolved in increasing `u_x` order -> so `bymeet` order at `h.meet` is AUTOMATICALLY exact!
        //   - For each created leg `lid` landing in `tape[ti]` at `x = b[orig].x + (p - tape[ti].lo)`:
        //     We append `lid` to `seg_pieces[ti]` (almost always 1 piece!).
        //   - After all holes are resolved, for each `ti`:
        //     If `seg_pieces[ti]` has >1 piece and isn't already sorted by `x`, sort it by `b[lid].x` (wait: it can have at most 2 monotone runs, so even merging 2 runs is linear O(k)!).
        //     Then replace `tape[ti].leg_id` in `birth`'s doubly-linked list with `seg_pieces[ti]` in exact `x` order!
        // CHECK THAT! Replacing `tape[ti].leg_id` with `seg_pieces[ti]` in exact `x` order is:
        //   - 100% bulletproof (impossible to mis-order ANY edge case!),
        //   - Strictly linear time if we check sortedness / merge 2 runs (or `std::sort` only when out of order, which happens at most once per rotation cut!),
        //   - Zero complex multi-pass index arithmetic!

        int n_tape = int(tape.size());
        vector<int> seg_head(n_tape, -1), seg_tail(n_tape, -1), seg_cnt(n_tape, 0);
        // Temporary singly-linked list of pieces per TapeSeg using dq_next (dq_next is unused now!).

        auto find_tape = [&](int p) -> int {
            int lo = 0, hi = n_tape;
            while (lo + 1 < hi) {
                int mid = (lo + hi) >> 1;
                if (tape[mid].lo <= p)
                    lo = mid;
                else
                    hi = mid;
            }
            assert(tape[lo].lo <= p && p < tape[lo].hi);
            return lo;
        };

        int delta = has_unk ? (U_L - A) : 0;

        for (const auto &h : holes) {
            int z = h.u_x;
            int rem = h.w;
            int cur_leg = h.pid;
            int after_meet = b[cur_leg].bymeet;
            bool first_piece = true;
            int prev_meet = -1;

            while (rem > 0) {
                int k_extra = 0;
                int p = z;
                int run_w = rem;

                if (has_unk && z >= A && z < A + U) {
                    if (delta > 0) {
                        // z in [A, min(U_L, A+U))
                        int lim = min(U_L, A + U);
                        k_extra = (A + U - 1 - z) / delta + 1;
                        p = z + k_extra * delta;
                        // k_extra stays constant as long as (A + U - 1 - z) / delta is unchanged
                        int max_z = A + U - 1 - (k_extra - 1) * delta;
                        run_w = min(rem, min(lim, max_z + 1) - z);
                    } else {
                        assert(delta < 0);
                        int q = -delta;
                        // z in [max(A, U_R), A+U)
                        k_extra = (z - A) / q + 1;
                        p = z - k_extra * q;
                        int max_z = A + k_extra * q - 1;
                        run_w = min(rem, min(A + U, max_z + 1) - z);
                    }
                } else if (has_unk && z < A) {
                    run_w = min(rem, A - z);
                }

                assert(run_w > 0);
                int ti = find_tape(p);
                while (run_w > 0) {
                    int seg_rem = tape[ti].hi - p;
                    int take = min(run_w, seg_rem);
                    int orig = tape[ti].leg_id;
                    int born = b[orig].born;
                    int bx = b[orig].x + (p - tape[ti].lo);
                    int steps = a[born].depth - a[h.meet].depth + (k_extra + 1) * period;
                    int len = a[born].sum - a[h.meet].sum + (k_extra + 1) * lap_cost;
                    assert(steps >= 0 && len >= 0 && take > 0);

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

                    // Attach lid to tape segment ti's bucket via dq_next
                    b[lid].dq_next = -1;
                    if (seg_tail[ti] < 0)
                        seg_head[ti] = lid;
                    else
                        b[seg_tail[ti]].dq_next = lid;
                    seg_tail[ti] = lid;
                    seg_cnt[ti]++;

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
            assert(!first_piece);
            b[prev_meet].bymeet = after_meet;
        }

        // Now splice each tape segment's resolved pieces into its birth's doubly-linked list in exact x order!
        vector<int> pieces;
        for (int ti = 0; ti < n_tape; ti++) {
            int orig = tape[ti].leg_id;
            int born = b[orig].born;
            assert(seg_cnt[ti] >= 1);
            pieces.clear();
            for (int lid = seg_head[ti]; lid >= 0; lid = b[lid].dq_next)
                pieces.push_back(lid);
            if (pieces.size() > 1) {
                bool sorted = true;
                for (size_t i = 1; i < pieces.size(); i++) {
                    if (b[pieces[i - 1]].x > b[pieces[i]].x) {
                        sorted = false;
                        break;
                    }
                }
                if (!sorted) {
                    sort(pieces.begin(), pieces.end(),
                         [&](int lhs, int rhs) { return b[lhs].x < b[rhs].x; });
                }
            }
            // Verify exact coverage of orig's [x, x+w)
            int cur_x = b[orig].x;
            for (int lid : pieces) {
                assert(b[lid].x == cur_x);
                cur_x += b[lid].w;
            }
            assert(cur_x == b[orig].x + b[orig].w);

            // Replace orig in birth's doubly-linked list with pieces[0 .. k-1]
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

    void solve() {
        int n = int(a.size());
        for (int i = 0; i < n; i++)
            if (a[i].to < 0)
                tree(i, false);
        for (int i = 0; i < n; i++)
            if (!seen[i]) {
                int j = i;
                while (!seen[j]) {
                    seen[j] = 1;
                    j = a[j].to;
                    assert(j >= 0);
                }
                assert(seen[j] == 1);
                int root = j;
                for (int k = a[j].to; k != j; k = a[k].to)
                    if (a[k].w < a[root].w)
                        root = k;
                s.turns++;
                tree(root, true);
            }
        s.legs += int(b.size());
        peak_bytes = a.capacity() * sizeof(GenState) + b.capacity() * sizeof(GenLeg) +
                     seen.capacity() * sizeof(Byte) + order.capacity() * sizeof(int) +
                     (late_front.capacity() + late_back.capacity()) * sizeof(GenLate);

#ifndef NDEBUG
        for (int i = 0; i < n; i++) {
            int w = 0;
            for (int j = a[i].born; j >= 0; j = b[j].bybirth) {
                assert(b[j].x == w);
                w += b[j].w;
            }
            assert(w == opens(i));
            w = 0;
            for (int j = a[i].head; j >= 0; j = b[j].bymeet)
                w += b[j].w;
            assert(w == stop[i].meet);
        }
#endif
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

struct GenRound {
    const Graph &g;
    Stats &s;
    ExtraStats &es;
    Book &book;
    vector<Report> &output;
    int n, bad = 0, q = 0, T = 0;
    vector<Stops> stop;
    GenStream f, b;

    GenRound(const Graph &g, Book &k, Stats &st, ExtraStats &est, vector<Report> &out,
             SelectorMode mode, int round_idx, uint64_t &rng_state)
        : g(g), s(st), es(est), book(k), output(out), n(int(g.a.size())), stop(n),
          f(g, k, s, stop, false), b(g, k, s, stop, true) {
        s.levels++;
        s.vertices += g.V;
        s.wires += n;

        auto t_sel0 = chrono::steady_clock::now();

        // 1. Two-pointer overlay sweep: record contacts and component boundaries.
        vector<Contact> contacts;
        contacts.reserve(g.X.size() + g.Y.size());
        vector<int> comp_starts;
        comp_starts.push_back(0);

        vector<Interval> cur_f(n), cur_b(n);
        int x = 0, y = 0, u = 0, v = 0;
        while (x < int(g.X.size())) {
            int i = g.X[x], j = g.Y[y];
            auto in = g.a[j], o = g.a[i];
            assert(in.v == o.u);
            int a = in.w - u, c = o.w - v;
            int w = min(a, c);
            uint8_t dir = (a <= c) ? 0 : 1;
            contacts.push_back({j, i, u, v, w, dir});
            if (dir == 0)
                cur_f[j] = {u, u + w};
            else
                cur_b[i] = {v, v + w};
            bad += (a != c);
            s.contacts++;
            s.mass += w;
            if (a == w) {
                u = 0;
                y++;
            } else {
                u += w;
            }
            if (c == w) {
                v = 0;
                x++;
            } else {
                v += w;
            }
            if (a == c) {
                comp_starts.push_back(int(contacts.size()));
            }
        }
        assert(!u && !v && y == int(g.Y.size()));
        s.bad += bad;

        int num_comps = int(comp_starts.size()) - 1;
        es.components += num_comps;

        size_t sel_scratch = contacts.capacity() * sizeof(Contact) +
                             comp_starts.capacity() * sizeof(int) +
                             (cur_f.capacity() + cur_b.capacity()) * sizeof(Interval);

        // Determine effective selector mode for this round
        SelectorMode eff_mode = mode;
        if (mode == SelectorMode::CaterpillarR0Only)
            eff_mode = (round_idx == 0) ? SelectorMode::CaterpillarExact : SelectorMode::RightEnd;
        else if (mode == SelectorMode::SubtreeR1PlusOnly)
            eff_mode = (round_idx > 0) ? SelectorMode::SubtreeFixedGS : SelectorMode::RightEnd;

        auto flip_root = [&](int c0, int c1, int target_root, const vector<int> &parent_edge,
                             int r0) {
            int cur = target_root;
            while (cur != r0) {
                int k = parent_edge[cur];
                assert(k >= c0 && k < c1);
                auto &e = contacts[k];
                e.dir ^= 1;
                int other = (cur == 2 * e.in_wire) ? (2 * e.out_wire + 1) : (2 * e.in_wire);
                cur = other;
            }
            // Update cur_f / cur_b for nodes along the flipped path
            // (Simpler: reset target_root's side to empty, and apply each flipped edge!)
            if (target_root & 1)
                cur_b[target_root >> 1] = {0, 0};
            else
                cur_f[target_root >> 1] = {0, 0};
            cur = target_root;
            while (cur != r0) {
                int k = parent_edge[cur];
                const auto &e = contacts[k];
                if (e.dir == 0)
                    cur_f[e.in_wire] = {e.u_off, e.u_off + e.w};
                else
                    cur_b[e.out_wire] = {e.v_off, e.v_off + e.w};
                cur = (cur == 2 * e.in_wire) ? (2 * e.out_wire + 1) : (2 * e.in_wire);
            }
        };

        if (eff_mode == SelectorMode::LeftEnd || eff_mode == SelectorMode::RandomStress ||
            eff_mode == SelectorMode::SubtreeFixedJacobi ||
            eff_mode == SelectorMode::SubtreeFixedGS) {
            vector<long long> node_delta(2 * n, 0);
            vector<int> parent_edge(2 * n, -1);
            vector<Interval> base_f, base_b;
            if (eff_mode == SelectorMode::SubtreeFixedJacobi) {
                base_f = cur_f;
                base_b = cur_b;
            }
            vector<int> touched_wires;
            vector<int> wire_stamp(n, 0);
            int stamp = 0;

            sel_scratch += node_delta.capacity() * sizeof(long long) +
                           parent_edge.capacity() * sizeof(int) +
                           (base_f.capacity() + base_b.capacity()) * sizeof(Interval) +
                           wire_stamp.capacity() * sizeof(int);

            for (int ci = 0; ci < num_comps; ci++) {
                int c0 = comp_starts[ci], c1 = comp_starts[ci + 1];
                int m = c1 - c0;
                if (m >= 2)
                    es.nontrivial_comps++;
                int r0 = 2 * contacts[c1 - 1].out_wire + 1;

                // Build reverse-sweep parent_edge tree rooted at r0
                if (eff_mode == SelectorMode::LeftEnd) {
                    int left_node = -1;
                    for (int k = c1 - 1; k >= c0; k--) {
                        const auto &e = contacts[k];
                        int child = (e.dir == 0) ? (2 * e.in_wire) : (2 * e.out_wire + 1);
                        parent_edge[child] = k;
                        if (k == c0)
                            left_node = child;
                    }
                    if (left_node != r0) {
                        flip_root(c0, c1, left_node, parent_edge, r0);
                        es.flipped_comps++;
                    }
                    continue;
                }

                if (eff_mode == SelectorMode::RandomStress) {
                    vector<int> nodes;
                    nodes.reserve(m + 1);
                    nodes.push_back(r0);
                    for (int k = c1 - 1; k >= c0; k--) {
                        const auto &e = contacts[k];
                        int child = (e.dir == 0) ? (2 * e.in_wire) : (2 * e.out_wire + 1);
                        parent_edge[child] = k;
                        nodes.push_back(child);
                    }
                    rng_state = rng_state * 6364136223846793005ULL + 1442695040888963407ULL;
                    int pick = nodes[(rng_state >> 32) % nodes.size()];
                    if (pick != r0) {
                        flip_root(c0, c1, pick, parent_edge, r0);
                        es.flipped_comps++;
                    }
                    continue;
                }

                // SubtreeFixedJacobi or SubtreeFixedGS
                const auto &ref_f =
                    (eff_mode == SelectorMode::SubtreeFixedJacobi) ? base_f : cur_f;
                const auto &ref_b =
                    (eff_mode == SelectorMode::SubtreeFixedJacobi) ? base_b : cur_b;

                node_delta[r0] = 0;
                long long best_delta = 0;
                int best_root = r0;
                for (int k = c1 - 1; k >= c0; k--) {
                    const auto &e = contacts[k];
                    int j = e.in_wire, i = e.out_wire;
                    int parent, child;
                    long long c_parent, c_child;
                    if (e.dir == 0) {
                        parent = 2 * i + 1;
                        child = 2 * j;
                        c_parent = overlap_len(e.v_off, e.v_off + e.w, ref_f[i].l, ref_f[i].r);
                        c_child = overlap_len(e.u_off, e.u_off + e.w, ref_b[j].l, ref_b[j].r);
                    } else {
                        parent = 2 * j;
                        child = 2 * i + 1;
                        c_parent = overlap_len(e.u_off, e.u_off + e.w, ref_b[j].l, ref_b[j].r);
                        c_child = overlap_len(e.v_off, e.v_off + e.w, ref_f[i].l, ref_f[i].r);
                    }
                    parent_edge[child] = k;
                    long long nd = node_delta[parent] + (c_parent - c_child);
                    node_delta[child] = nd;
                    if (nd < best_delta) {
                        best_delta = nd;
                        best_root = child;
                    }
                }

                if (best_root != r0) {
                    // Verify true origin-width improvement along flipped path (accounts for same-component wires!)
                    stamp++;
                    touched_wires.clear();
                    auto touch = [&](int w) {
                        if (wire_stamp[w] != stamp) {
                            wire_stamp[w] = stamp;
                            touched_wires.push_back(w);
                        }
                    };
                    touch(best_root >> 1);
                    for (int cur = best_root; cur != r0;) {
                        int k = parent_edge[cur];
                        const auto &e = contacts[k];
                        touch(e.in_wire);
                        touch(e.out_wire);
                        cur = (cur == 2 * e.in_wire) ? (2 * e.out_wire + 1) : (2 * e.in_wire);
                    }
                    long long old_cost = 0;
                    for (int w : touched_wires)
                        old_cost += overlap_len(cur_f[w], cur_b[w]);

                    // Save old intervals for potential revert
                    vector<pair<Interval, Interval>> saved;
                    saved.reserve(touched_wires.size());
                    for (int w : touched_wires)
                        saved.push_back({cur_f[w], cur_b[w]});

                    flip_root(c0, c1, best_root, parent_edge, r0);

                    long long new_cost = 0;
                    for (int w : touched_wires)
                        new_cost += overlap_len(cur_f[w], cur_b[w]);

                    if (new_cost < old_cost) {
                        es.flipped_comps++;
                        es.saved_origin_mass += (old_cost - new_cost);
                    } else {
                        // Fallback to right-end on this component!
                        for (int cur = best_root; cur != r0;) {
                            int k = parent_edge[cur];
                            auto &e = contacts[k];
                            e.dir ^= 1;
                            cur = (cur == 2 * e.in_wire) ? (2 * e.out_wire + 1) : (2 * e.in_wire);
                        }
                        for (size_t idx = 0; idx < touched_wires.size(); idx++) {
                            cur_f[touched_wires[idx]] = saved[idx].first;
                            cur_b[touched_wires[idx]] = saved[idx].second;
                        }
                        es.fallback_comps++;
                    }
                } else {
                    es.fallback_comps++;
                }
            }
        } else if (eff_mode == SelectorMode::CaterpillarExact ||
                   eff_mode == SelectorMode::CaterpillarCount) {
            bool opt_count = (eff_mode == SelectorMode::CaterpillarCount);
            // Exact O(|C|) intra-component caterpillar prefix-sum selector!
            vector<int> parent_edge(2 * n, -1);
            vector<int> bb_pos(2 * n, -1);      // backbone position 0..L-1, or -1 if leaf / outside C
            vector<int> leaf_parent(2 * n, -1); // backbone pos of leaf's parent, or -1
            vector<int> leaf_edge(2 * n, -1);   // contact index of leaf's unique edge
            vector<int> leaf_idx(2 * n, -1);    // index into comp_leaves
            vector<int> node_stamp(2 * n, 0);
            vector<int> wire_stamp(n, 0);
            int nstamp = 0, wstamp = 0;

            vector<int> bb_nodes;
            vector<int> bb_edges; // bb_edges[p] connects bb_nodes[p] and bb_nodes[p+1]
            vector<int> leaves_head, leaves_next;
            vector<int> comp_leaves;
            vector<int> comp_wires;
            vector<long long> diff_cost, leaf_adj;

            sel_scratch += (parent_edge.capacity() + bb_pos.capacity() + leaf_parent.capacity() +
                            leaf_edge.capacity() + leaf_idx.capacity() + node_stamp.capacity()) *
                               sizeof(int) +
                           wire_stamp.capacity() * sizeof(int);

            auto score_val = [&](Interval ivF, Interval ivB) -> long long {
                int ov = overlap_len(ivF, ivB);
                if (!opt_count)
                    return ov;
                // Primary: minimize origin count (scaled by 2^20), secondary: minimize origin width
                return ov > 0 ? ((1LL << 20) + ov) : 0LL;
            };

            auto edge_iv = [&](int k, int node) -> Interval {
                const auto &e = contacts[k];
                if (node == 2 * e.in_wire)
                    return {e.u_off, e.u_off + e.w};
                assert(node == 2 * e.out_wire + 1);
                return {e.v_off, e.v_off + e.w};
            };

            for (int ci = 0; ci < num_comps; ci++) {
                int c0 = comp_starts[ci], c1 = comp_starts[ci + 1];
                int m = c1 - c0;
                if (m >= 2)
                    es.nontrivial_comps++;
                int r0 = 2 * contacts[c1 - 1].out_wire + 1;

                // Trivial 1-edge component: fast path!
                if (m == 1) {
                    const auto &e = contacts[c0];
                    int j = e.in_wire, i = e.out_wire;
                    if (j == i) {
                        es.fallback_comps++;
                        continue;
                    }
                    Interval ivF_j{e.u_off, e.u_off + e.w};
                    Interval ivB_i{e.v_off, e.v_off + e.w};
                    long long c_f = score_val(ivF_j, cur_b[j]);
                    long long c_b = score_val(cur_f[i], ivB_i);
                    if (c_b < c_f) {
                        long long saved = overlap_len(ivF_j, cur_b[j]) - overlap_len(cur_f[i], ivB_i);
                        contacts[c0].dir = 1;
                        cur_f[j] = {0, 0};
                        cur_b[i] = ivB_i;
                        es.flipped_comps++;
                        es.saved_origin_mass += saved;
                    } else {
                        es.fallback_comps++;
                    }
                    continue;
                }

                // Nontrivial component (m >= 2): build reverse-sweep tree rooted at r0
                nstamp++;
                wstamp++;
                comp_wires.clear();
                comp_leaves.clear();
                int left_node = -1;
                node_stamp[r0] = nstamp;
                for (int k = c1 - 1; k >= c0; k--) {
                    const auto &e = contacts[k];
                    int child = (e.dir == 0) ? (2 * e.in_wire) : (2 * e.out_wire + 1);
                    parent_edge[child] = k;
                    node_stamp[child] = nstamp;
                    if (k == c0)
                        left_node = child;
                    if (wire_stamp[e.in_wire] != wstamp) {
                        wire_stamp[e.in_wire] = wstamp;
                        comp_wires.push_back(e.in_wire);
                    }
                    if (wire_stamp[e.out_wire] != wstamp) {
                        wire_stamp[e.out_wire] = wstamp;
                        comp_wires.push_back(e.out_wire);
                    }
                }

                // Extract backbone path from left_node to r0
                bb_nodes.clear();
                bb_edges.clear();
                for (int cur = left_node; cur != r0;) {
                    int k = parent_edge[cur];
                    bb_nodes.push_back(cur);
                    bb_edges.push_back(k);
                    const auto &e = contacts[k];
                    cur = (cur == 2 * e.in_wire) ? (2 * e.out_wire + 1) : (2 * e.in_wire);
                }
                bb_nodes.push_back(r0);
                int L = int(bb_nodes.size());
                for (int p = 0; p < L; p++)
                    bb_pos[bb_nodes[p]] = p;

                // Identify all remaining nodes as degree-1 leaves hanging off a backbone node
                leaves_head.assign(L, -1);
                leaves_next.clear();
                for (int k = c1 - 1; k >= c0; k--) {
                    const auto &e = contacts[k];
                    int child = (e.dir == 0) ? (2 * e.in_wire) : (2 * e.out_wire + 1);
                    if (bb_pos[child] >= 0)
                        continue;
                    int par = (child == 2 * e.in_wire) ? (2 * e.out_wire + 1) : (2 * e.in_wire);
                    int bp = bb_pos[par];
                    assert(bp >= 0 && bp < L);
                    int lid = int(comp_leaves.size());
                    comp_leaves.push_back(child);
                    leaf_idx[child] = lid;
                    leaf_parent[child] = bp;
                    leaf_edge[child] = k;
                    leaves_next.push_back(leaves_head[bp]);
                    leaves_head[bp] = lid;
                }

                int num_leaves = int(comp_leaves.size());
                diff_cost.assign(L + 1, 0);
                leaf_adj.assign(num_leaves, 0);

                auto add_range = [&](int lo, int hi, long long val) {
                    if (lo < hi && val != 0) {
                        diff_cost[lo] += val;
                        diff_cost[hi] -= val;
                    }
                };

                for (int w : comp_wires) {
                    int nF = 2 * w, nB = 2 * w + 1;
                    bool inF = (node_stamp[nF] == nstamp);
                    bool inB = (node_stamp[nB] == nstamp);
                    int pF = inF ? bb_pos[nF] : -1;
                    int pB = inB ? bb_pos[nB] : -1;
                    bool leafF = inF && (pF < 0);
                    bool leafB = inB && (pB < 0);

                    Interval fixedF = leafF ? edge_iv(leaf_edge[nF], nF) : cur_f[w];
                    Interval fixedB = leafB ? edge_iv(leaf_edge[nB], nB) : cur_b[w];

                    auto iv_at_bb = [&](int nd, int p, Interval fx, int r) -> Interval {
                        if (p < 0)
                            return fx;
                        if (r < p)
                            return edge_iv(bb_edges[p - 1], nd);
                        if (r > p)
                            return edge_iv(bb_edges[p], nd);
                        return {0, 0};
                    };

                    int pts[6];
                    int np = 0;
                    pts[np++] = 0;
                    pts[np++] = L;
                    if (pF >= 0) {
                        pts[np++] = pF;
                        pts[np++] = pF + 1;
                    }
                    if (pB >= 0) {
                        pts[np++] = pB;
                        pts[np++] = pB + 1;
                    }
                    for (int a_i = 1; a_i < np; a_i++) {
                        int key = pts[a_i], b_i = a_i - 1;
                        while (b_i >= 0 && pts[b_i] > key) {
                            pts[b_i + 1] = pts[b_i];
                            b_i--;
                        }
                        pts[b_i + 1] = key;
                    }
                    int u_np = 1;
                    for (int a_i = 1; a_i < np; a_i++)
                        if (pts[a_i] != pts[u_np - 1])
                            pts[u_np++] = pts[a_i];
                    np = u_np;

                    for (int s_i = 0; s_i + 1 < np; s_i++) {
                        int lo = pts[s_i], hi = pts[s_i + 1];
                        long long v = score_val(iv_at_bb(nF, pF, fixedF, lo),
                                                iv_at_bb(nB, pB, fixedB, lo));
                        add_range(lo, hi, v);
                    }

                    // Case A: nF is backbone node pF
                    if (pF >= 0) {
                        for (int lid = leaves_head[pF]; lid >= 0; lid = leaves_next[lid]) {
                            int u_nd = comp_leaves[lid];
                            Interval ivF_u = edge_iv(leaf_edge[u_nd], nF);
                            Interval ivB_u = (u_nd == nB) ? Interval{0, 0}
                                                          : iv_at_bb(nB, pB, fixedB, pF);
                            leaf_adj[lid] += score_val(ivF_u, ivB_u);
                        }
                    }
                    // Case B: nB is backbone node pB (distinct from pF)
                    if (pB >= 0) {
                        assert(pB != pF);
                        for (int lid = leaves_head[pB]; lid >= 0; lid = leaves_next[lid]) {
                            int u_nd = comp_leaves[lid];
                            Interval ivF_u = (u_nd == nF) ? Interval{0, 0}
                                                          : iv_at_bb(nF, pF, fixedF, pB);
                            Interval ivB_u = edge_iv(leaf_edge[u_nd], nB);
                            leaf_adj[lid] += score_val(ivF_u, ivB_u);
                        }
                    }
                    // Case C: nF is a leaf not hanging off pB
                    if (leafF) {
                        int bp = leaf_parent[nF];
                        if (bp != pB) {
                            long long base_at_bp = score_val(fixedF, iv_at_bb(nB, pB, fixedB, bp));
                            leaf_adj[leaf_idx[nF]] -= base_at_bp;
                        }
                    }
                    // Case D: nB is a leaf not hanging off pF
                    if (leafB) {
                        int bp = leaf_parent[nB];
                        if (bp != pF) {
                            long long base_at_bp = score_val(iv_at_bb(nF, pF, fixedF, bp), fixedB);
                            leaf_adj[leaf_idx[nB]] -= base_at_bp;
                        }
                    }
                }

                // Prefix sum diff_cost to get exact score at every backbone root and every leaf root
                long long running = 0;
                long long base_score = 0;
                long long best_score = LLONG_MAX;
                int best_root = r0;
                for (int p = 0; p < L; p++) {
                    running += diff_cost[p];
                    if (p == L - 1)
                        base_score = running;
                    if (running < best_score) {
                        best_score = running;
                        best_root = bb_nodes[p];
                    }
                    for (int lid = leaves_head[p]; lid >= 0; lid = leaves_next[lid]) {
                        long long lscore = running + leaf_adj[lid];
                        if (lscore < best_score) {
                            best_score = lscore;
                            best_root = comp_leaves[lid];
                        }
                    }
                }

#ifndef NDEBUG
                {
                    long long check_base = 0;
                    for (int w : comp_wires)
                        check_base += score_val(cur_f[w], cur_b[w]);
                    assert(check_base == base_score);
                }
#endif

                if (best_score < base_score && best_root != r0) {
                    long long old_mass = 0;
                    for (int w : comp_wires)
                        old_mass += overlap_len(cur_f[w], cur_b[w]);
                    flip_root(c0, c1, best_root, parent_edge, r0);
                    long long new_mass = 0;
                    for (int w : comp_wires)
                        new_mass += overlap_len(cur_f[w], cur_b[w]);
#ifndef NDEBUG
                    {
                        long long check_new = 0;
                        for (int w : comp_wires)
                            check_new += score_val(cur_f[w], cur_b[w]);
                        assert(check_new == best_score);
                    }
#endif
                    es.flipped_comps++;
                    es.saved_origin_mass += (old_mass - new_mass);
                } else {
                    es.fallback_comps++;
                }

                for (int p = 0; p < L; p++)
                    bb_pos[bb_nodes[p]] = -1;
                for (int u_nd : comp_leaves) {
                    leaf_idx[u_nd] = -1;
                    leaf_parent[u_nd] = -1;
                    leaf_edge[u_nd] = -1;
                }
            }
        }

        auto t_sel1 = chrono::steady_clock::now();
        es.selector_ns += chrono::duration<double, nano>(t_sel1 - t_sel0).count();

        // Populate F and B streams from final contact directions
        for (const auto &e : contacts) {
            if (e.dir == 0)
                f.add(e.in_wire, e.out_wire, e.w, e.v_off);
            else
                b.add(e.out_wire, e.in_wire, e.w, e.u_off);
        }

        // Compute origins, meetings, and per-stream m_left/m_right/other_l/other_r
        for (int i = 0; i < n; i++) {
            int wi = g.a[i].w;
            Interval ivF = cur_f[i], ivB = cur_b[i];
            int fw = ivF.width(), bw = ivB.width();
            assert(fw == f.a[i].w && bw == b.a[i].w);
            int origin = (g.a[i].u >= 0 && g.a[i].v >= 0) ? overlap_len(ivF, ivB) : 0;
            int fmL, fmR, bmL, bmR;
            if (fw == 0) {
                fmL = wi - bw;
                fmR = 0;
            } else {
                fmL = ivF.l - overlap_len(0, ivF.l, ivB.l, ivB.r);
                fmR = (wi - ivF.r) - overlap_len(ivF.r, wi, ivB.l, ivB.r);
            }
            if (bw == 0) {
                bmL = wi - fw;
                bmR = 0;
            } else {
                bmL = ivB.l - overlap_len(0, ivB.l, ivF.l, ivF.r);
                bmR = (wi - ivB.r) - overlap_len(ivB.r, wi, ivF.l, ivF.r);
            }
            assert(fmL + fmR == bmL + bmR);
            int meet = fmL + fmR;
            assert(fmL + fw + fmR == wi - bw + origin);
            assert(bmL + bw + bmR == wi - fw + origin);

            stop[i] = {origin, meet, origin ? q++ : -1};
            f.a[i].m_left = fmL;
            f.a[i].m_right = fmR;
            f.a[i].other_l = ivB.l;
            f.a[i].other_r = ivB.r;
            b.a[i].m_left = bmL;
            b.a[i].m_right = bmR;
            b.a[i].other_l = ivF.l;
            b.a[i].other_r = ivF.r;

            s.smass += origin;
            s.meets += (meet > 0);
            T += origin;
        }
        s.seeds += q;
        es.total_origin_mass += T;

        f.solve();
        b.solve();

        size_t round_bytes = sel_scratch + stop.capacity() * sizeof(Stops) + f.peak_bytes + b.peak_bytes;
        es.peak_scratch_bytes = max(es.peak_scratch_bytes, round_bytes);
    }

    Graph next() {
        int start = int(book.a.size()), first = int(book.r.size());
        for (int i = 0; i < n; i++) {
            int a = f.a[i].to, c = b.a[i].to;
            book.a.push_back({g.a[i].label, a >= 0 ? start + a : -1, c >= 0 ? start + c : -1});
        }
        Graph h;
        h.V = q;
        auto range = [&](GenLeg &a, int id) {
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
                GenLeg &l = f.b[i], &r = b.b[j];
                int w = min(l.w - p, r.w - t), u = l.born, v = r.born;
                assert(w > 0);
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

struct GenSolver {
    Book book;
    vector<Report> output;
    Stats s;
    ExtraStats es;

    explicit GenSolver(Graph g, SelectorMode mode, uint64_t seed = 0x9e3779b97f4a7c15ULL,
                       bool track_rounds = false) {
        int W = g.verify();
        int round_idx = 0;
        while (g.V) {
            auto t0 = track_rounds ? chrono::steady_clock::now() : chrono::steady_clock::time_point{};
            Stats s0 = s;
            long long c0 = es.components, nt0 = es.nontrivial_comps, fl0 = es.flipped_comps,
                      fb0 = es.fallback_comps, sm0 = es.saved_origin_mass;
            double sel0 = es.selector_ns;
            size_t r0 = book.r.size();

            GenRound r(g, book, s, es, output, mode, round_idx, seed);
            g = r.next();
            assert(2 * r.T <= W);
            W = r.T;

            if (track_rounds) {
                auto t1 = chrono::steady_clock::now();
                RoundDiag rd;
                rd.wires = s.wires - s0.wires;
                rd.contacts = s.contacts - s0.contacts;
                rd.comps = es.components - c0;
                rd.nt_comps = es.nontrivial_comps - nt0;
                rd.flipped = es.flipped_comps - fl0;
                rd.fallback = es.fallback_comps - fb0;
                rd.origin_mass = s.smass - s0.smass;
                rd.origins = s.seeds - s0.seeds;
                rd.saved_mass = es.saved_origin_mass - sm0;
                rd.legs = s.legs - s0.legs;
                rd.rules = static_cast<long long>(book.r.size() - r0);
                rd.sel_ms = (es.selector_ns - sel0) * 1e-6;
                rd.total_ms = chrono::duration<double, milli>(t1 - t0).count();
                es.per_round.push_back(rd);
            }
            round_idx++;
        }
    }
};

} // namespace gen_stacks

#pragma once
// Flat-Tape Strip-Transport Atlas:
// Heavy-path linearization of the Level-0 forward (F) and backward (B) right-end
// pseudoforests directly into flat literal byte tapes (tape_F in forward order,
// tape_B in reverse state order = exact output byte order).
//
// Self-contained mathematical reference built on research/foundations/two-stacks/{data,stacks}.hpp.
#include "../../foundations/two-stacks/stacks.hpp"

namespace flat_tape {

using namespace std;
using Byte = uint8_t;

struct HeavyTape {
    bool backward = false; // false: forward state order; true: reverse state order
    int N = 0;
    vector<int> to;        // parent/next pointer (-1 if sink)
    vector<int> top;       // top (root/exit) node of this node's heavy chain (or cycle id anchor)
    vector<int> rem;       // bytes from node through top inclusive on its heavy chain
    vector<int> pos;       // forward: start index in tape; backward: exclusive end index in tape
    vector<int> cyc_base;  // >= 0 iff node is on a cycle: base index in tape of doubled cycle
    vector<int> cyc_len;   // cycle length L (if on cycle), else 0
    vector<int> cyc_idx;   // index in [0, L) along cycle (for backward: index in reversed cycle)
    vector<Byte> tape;

    long long heavy_chains = 0;
    long long cycles = 0;
    long long cycle_nodes = 0;
    long long valid_nodes = 0;

    void build(const vector<int> &next_ptr, const vector<int> &labels, bool is_backward) {
        backward = is_backward;
        N = (int)next_ptr.size();
        to = next_ptr;
        top.assign(N, -1);
        rem.assign(N, 0);
        pos.assign(N, -1);
        cyc_base.assign(N, -1);
        cyc_len.assign(N, 0);
        cyc_idx.assign(N, 0);
        tape.clear();
        heavy_chains = cycles = cycle_nodes = valid_nodes = 0;

        // Only nodes with non-empty literal 1-byte labels (1..256) carry bytes.
        // External output wires have label == 0 and are sinks in F (to == -1),
        // or skipped at start in B. Treat label == 0 nodes as sinks/non-emitted.
        vector<Byte> has_byte(N, 0);
        for (int i = 0; i < N; i++) {
            if (labels[i] > 0) {
                assert(labels[i] <= 256);
                has_byte[i] = 1;
                valid_nodes++;
            } else {
                // label == 0 is never emitted; cut outgoing edge if any so it can't leak
                // (Actually in B, an external output has label==0 and to[v] may point to
                //  an internal wire, which is skipped before entering up-leg; keeping
                //  to[i] intact in the caller while treating i as non-byte works if we
                //  only treat label==0 as leaf/ignored. Let's check: in F, external output
                //  is a sink with to==-1; in B, external output has v<0 so in-degree 0
                //  in B because nothing has a B-contact TO an external output! Let's verify.)
            }
        }

        // 1. Identify cycles and tree roots via 3-color iterative walk.
        //    color: 0 = unvisited, 1 = on current path, 2 = done
        vector<uint8_t> color(N, 0);
        vector<uint8_t> on_cyc(N, 0);
        vector<vector<int>> cyc_list;
        vector<int> path;
        for (int i = 0; i < N; i++) {
            if (color[i] != 0 || !has_byte[i])
                continue;
            path.clear();
            int cur = i;
            while (cur >= 0 && has_byte[cur] && color[cur] == 0) {
                color[cur] = 1;
                path.push_back(cur);
                cur = to[cur];
            }
            if (cur >= 0 && has_byte[cur] && color[cur] == 1) {
                // Found a cycle starting at cur in path
                vector<int> cyc;
                auto it = find(path.begin(), path.end(), cur);
                for (; it != path.end(); ++it) {
                    on_cyc[*it] = 1;
                    cyc.push_back(*it);
                }
                cyc_list.push_back(move(cyc));
            }
            for (int u : path)
                color[u] = 2;
        }

        // Write cycles into tape (doubled to 2*L so any remainder slice is 1 contiguous memcpy).
        cycles = (long long)cyc_list.size();
        for (const auto &cyc : cyc_list) {
            int L = (int)cyc.size();
            cycle_nodes += L;
            int base = (int)tape.size();
            tape.resize(base + 2 * L);
            if (!backward) {
                // Forward order: cyc[0] -> cyc[1] -> ... -> cyc[L-1] -> cyc[0]
                for (int j = 0; j < L; j++) {
                    Byte ch = (Byte)(labels[cyc[j]] - 1);
                    tape[base + j] = ch;
                    tape[base + L + j] = ch;
                    cyc_base[cyc[j]] = base;
                    cyc_len[cyc[j]] = L;
                    cyc_idx[cyc[j]] = j;
                }
            } else {
                // Backward order: walking cyc[j] -> cyc[j+1] -> ... -> cyc[j+k-1]
                // must emit in REVERSE state order: cyc[j+k-1], ..., cyc[j+1], cyc[j].
                // Store reversed cycle: rev[r] = cyc[L - 1 - r].
                // Then cyc[j] sits at rev index r = L - 1 - j, and the k states
                // cyc[j], cyc[j+1], ..., cyc[j+k-1] in reverse state order occupy
                // the contiguous forward slice ending at (base + L + r + 1) of length k!
                for (int j = 0; j < L; j++) {
                    int r = L - 1 - j;
                    Byte ch = (Byte)(labels[cyc[j]] - 1);
                    tape[base + r] = ch;
                    tape[base + L + r] = ch;
                    cyc_base[cyc[j]] = base;
                    cyc_len[cyc[j]] = L;
                    cyc_idx[cyc[j]] = r;
                }
            }
        }

        // 2. Build tree children lists for all non-cycle valid nodes.
        //    A non-cycle valid node u is a tree root if to[u] < 0 || !has_byte[to[u]] || on_cyc[to[u]].
        vector<int> head_child(N, -1), next_sib(N, -1);
        vector<int> roots;
        for (int u = 0; u < N; u++) {
            if (!has_byte[u] || on_cyc[u])
                continue;
            int p = to[u];
            if (p >= 0 && has_byte[p] && !on_cyc[p]) {
                next_sib[u] = head_child[p];
                head_child[p] = u;
            } else {
                roots.push_back(u);
            }
        }

        // Iterative post-order traversal to compute subtree sizes and heavy children.
        vector<int> sz(N, 0), heavy(N, -1);
        vector<int> order;
        order.reserve(valid_nodes);
        vector<int> st = roots;
        while (!st.empty()) {
            int u = st.back();
            st.pop_back();
            order.push_back(u);
            for (int c = head_child[u]; c >= 0; c = next_sib[c])
                st.push_back(c);
        }
        for (int idx = (int)order.size() - 1; idx >= 0; idx--) {
            int u = order[idx];
            int s = 1, best = -1, best_sz = 0;
            for (int c = head_child[u]; c >= 0; c = next_sib[c]) {
                s += sz[c];
                if (sz[c] > best_sz) {
                    best_sz = sz[c];
                    best = c;
                }
            }
            sz[u] = s;
            heavy[u] = best;
        }

        // 3. Linearize each heavy chain into `tape`.
        //    A node is the top (root end) of a heavy chain iff it is a tree root or
        //    is not its parent's heavy child.
        vector<int> chain;
        for (int u : order) {
            int p = to[u];
            bool is_top = (p < 0 || !has_byte[p] || on_cyc[p] || heavy[p] != u);
            if (!is_top)
                continue;
            heavy_chains++;
            chain.clear();
            for (int cur = u; cur >= 0; cur = heavy[cur])
                chain.push_back(cur);
            // chain[0] = top (closest to root), chain.back() = leaf end.
            // State transitions follow chain[k] -> chain[k-1] -> ... -> chain[0].
            int len = (int)chain.size();
            int base = (int)tape.size();
            tape.resize(base + len);
            if (!backward) {
                // Forward order: leaf end first, top end last!
                // chain[len-1] -> chain[len-2] -> ... -> chain[0]
                for (int k = 0; k < len; k++) {
                    int v = chain[len - 1 - k];
                    tape[base + k] = (Byte)(labels[v] - 1);
                    pos[v] = base + k;
                    top[v] = chain[0];
                    rem[v] = len - k;
                }
            } else {
                // Reverse state order: top end first, leaf end last!
                // chain[0], chain[1], ..., chain[len-1]
                // Walking t steps from v = chain[j] toward chain[0] spells
                // chain[j-t+1], ..., chain[j] which is tape[base + j - t + 1 .. base + j + 1)!
                for (int j = 0; j < len; j++) {
                    int v = chain[j];
                    tape[base + j] = (Byte)(labels[v] - 1);
                    pos[v] = base + j + 1; // exclusive end!
                    top[v] = chain[0];
                    rem[v] = j + 1;
                }
            }
        }
    }

    // Emit `count` bytes starting at state `u` into `out` (forward) or right-to-left ending at
    // `out_end` (backward). Returns the number of contiguous memcpy slices executed.
    inline int emit_forward(int u, int count, Byte *out) const {
        assert(!backward);
        int slices = 0;
        while (count > 0) {
            if (cyc_base[u] >= 0) {
                int L = cyc_len[u];
                int base = cyc_base[u];
                int idx = cyc_idx[u];
                int full = count / L;
                int tail = count % L;
                if (full > 0) {
                    // First full lap from idx
                    memcpy(out, tape.data() + base + idx, L);
                    out += L;
                    slices++;
                    // Doubling copy for remaining full laps (all contiguous in `out`!)
                    int done = 1;
                    while (done < full) {
                        int chunk = min(done, full - done);
                        memcpy(out, out - done * L, chunk * L);
                        out += chunk * L;
                        done += chunk;
                        slices++;
                    }
                }
                if (tail > 0) {
                    memcpy(out, tape.data() + base + idx, tail);
                    out += tail;
                    slices++;
                }
                return slices;
            }
            int take = min(count, rem[u]);
            memcpy(out, tape.data() + pos[u], take);
            out += take;
            count -= take;
            slices++;
            if (count > 0)
                u = to[top[u]];
        }
        return slices;
    }

    inline int emit_backward(int v, int count, Byte *out_end) const {
        assert(backward);
        int slices = 0;
        Byte *dst = out_end;
        while (count > 0) {
            if (cyc_base[v] >= 0) {
                int L = cyc_len[v];
                int base = cyc_base[v];
                int r = cyc_idx[v]; // rev index of v in [0, L)
                int full = count / L;
                int tail = count % L;
                // Walking `count` steps from v: first `full * L` steps end on v again,
                // and the last `tail` steps sit at the LEFT end of the output span!
                // Wait: let's be crystal clear on order!
                // States visited: v_0 = v, v_1 = to[v], ..., v_{count-1}.
                // Output right-to-left (from dst-1 down): v_0, v_1, ..., v_{count-1}.
                // In tape_B: reversed cycle has v_0 at base + L + r, v_1 at base + L + r - 1, ...
                // So [v_{k-1}, ..., v_1, v_0] is tape_B[base + L + r + 1 - k .. base + L + r + 1).
                if (full > 0) {
                    dst -= L;
                    memcpy(dst, tape.data() + base + r + 1, L);
                    slices++;
                    int done = 1;
                    while (done < full) {
                        int chunk = min(done, full - done);
                        dst -= chunk * L;
                        memcpy(dst, dst + chunk * L, chunk * L);
                        done += chunk;
                        slices++;
                    }
                }
                if (tail > 0) {
                    dst -= tail;
                    memcpy(dst, tape.data() + base + L + r + 1 - tail, tail);
                    slices++;
                }
                return slices;
            }
            int take = min(count, rem[v]);
            dst -= take;
            memcpy(dst, tape.data() + pos[v] - take, take);
            count -= take;
            slices++;
            if (count > 0)
                v = to[top[v]];
        }
        return slices;
    }
};

// Direct Flat-Tape Evaluator for a two-stacks Book + Level-0 HeavyTapes.
// Level 0 uses ONLY tape_F and tape_B (zero Book::a[0..n0] per-byte traversal!).
// Higher levels (stage >= 1) recurse down to Level-0 flat-tape slices, OR in
// Depth-1 Hybrid mode, higher-level reports are pre-flattened into `tape_hi` so
// 100% of output actions execute at depth 1 with zero recursion!
struct AtlasMetrics {
    long long n_bytes = 0;
    long long m_retained = 0;
    long long level0_wires = 0;
    long long tape_f_bytes = 0;
    long long tape_b_bytes = 0;
    long long tape_f_chains = 0;
    long long tape_b_chains = 0;
    long long tape_f_cycles = 0;
    long long tape_b_cycles = 0;

    // Report classification (across the block's external reports)
    long long total_reports = 0;
    long long l0_reports = 0;        // resolved at Level 0 (pure depth-1 on tape_F + tape_B!)
    long long hi_reports = 0;        // resolved at Level >= 1
    long long unshared_spell_bytes = 0; // sum of lengths of all report words (Open's spelling)
    long long l0_spell_bytes = 0;    // sum of report word lengths resolved at Level 0
    long long hi_spell_bytes = 0;    // sum of report word lengths resolved at Level >= 1 (= |tape_hi|)

    // Emission statistics (during actual byte-exact decode of the marked orbit!)
    long long walk_actions = 0;      // number of external steps (Open visits = m when t>0, or 1 when t=0)
    long long l0_actions = 0;        // walk actions resolved directly at Level 0
    long long hi_actions = 0;        // walk actions resolved at Level >= 1
    long long l0_emitted_bytes = 0;  // output bytes emitted by Level-0 actions
    long long hi_emitted_bytes = 0;  // output bytes emitted by Level>=1 actions

    // Depth-1 Hybrid mode (L0 -> tape_F/tape_B; L>=1 -> tape_hi):
    long long d1_slices = 0;         // total memcpy slices in Depth-1 Hybrid mode
    long long d1_f_legs = 0;
    long long d1_b_legs = 0;
    long long d1_f_1slice = 0;
    long long d1_b_1slice = 0;
    long long d1_f_slices = 0;
    long long d1_b_slices = 0;
    int d1_max_leg_slices = 0;

    // Multi-level Flat-Tape mode (no tape_hi: L>=1 recurses down to L0 flat-tape slices):
    long long ml_slices = 0;
    long long ml_rule_calls = 0;     // only L>=1 rule calls (L0 rules eliminated!)
    long long ml_l0_calls = 0;       // L0 flat-tape emissions invoked
    long long ml_f_1slice = 0;
    long long ml_b_1slice = 0;
    long long ml_f_legs = 0;
    long long ml_b_legs = 0;

    // Pure Level-0 Origin-Boundary stopping (Q_1 = Round-0 BF-origins + external ports):
    long long q1_origin_wires = 0;
    long long q1_origin_slots = 0;   // total slots in Round-1 vertices (mass T after Round 0)
    long long q1_transfers = 0;      // total Round-0 transfers
};

struct FlatAtlas {
    const stacks::Book &book;
    int l0_n = 0;         // number of Level-0 wires (book.stages[0].n)
    int l0_rule_end = 257; // rule ids in [257, l0_rule_end) are Level-0 rules!
    HeavyTape tape_f, tape_b;

    explicit FlatAtlas(const stacks::Book &bk) : book(bk) {
        if (!book.stages.empty()) {
            const auto &st0 = book.stages[0];
            assert(st0.wires == 0);
            l0_n = st0.n;
            l0_rule_end = st0.last;
            vector<int> f_next(l0_n, -1), b_next(l0_n, -1), lbl(l0_n, 0);
            for (int i = 0; i < l0_n; i++) {
                lbl[i] = book.a[i].word;
                f_next[i] = book.a[i].next;
                b_next[i] = book.a[i].prev;
            }
            tape_f.build(f_next, lbl, false);
            tape_b.build(b_next, lbl, true);
        }
    }

    inline bool is_level0(int rule_id) const {
        return rule_id <= 256 || rule_id < l0_rule_end;
    }

    // Emit a Level-0 rule (or literal <= 256) directly via tape_F and tape_B!
    // Returns (f_slices, b_slices).
    inline pair<int, int> emit_l0(int id, Byte *out) const {
        assert(id > 0 && is_level0(id));
        if (id <= 256) {
            *out = (Byte)(id - 1);
            return {1, 0};
        }
        const auto &r = book.r[id];
        int fs = tape_f.emit_forward(r.down.start, r.down.count, out);
        int bs = 0;
        if (r.up.count > 0) {
            bs = tape_b.emit_backward(r.up.start, r.up.count, out + r.down.len + r.up.len);
        }
        return {fs, bs};
    }

    // Multi-level flat-tape emission: recurses ONLY on L>=1 rules, leaves hit tape_F/tape_B!
    void emit_multilevel(int id, Byte *out, AtlasMetrics &met) const {
        assert(id > 0);
        if (is_level0(id)) {
            met.ml_l0_calls++;
            auto [fs, bs] = emit_l0(id, out);
            met.ml_slices += fs + bs;
            if (fs > 0) {
                met.ml_f_legs++;
                if (fs == 1) met.ml_f_1slice++;
            }
            if (bs > 0) {
                met.ml_b_legs++;
                if (bs == 1) met.ml_b_1slice++;
            }
            return;
        }
        met.ml_rule_calls++;
        const auto &r = book.r[id];
        int x = 0, y = r.down.len + r.up.len;
        int cur = r.down.start;
        for (int k = 0; k < r.down.count; k++) {
            const auto &z = book.a[cur];
            emit_multilevel(z.word, out + x, met);
            x += book.length(z.word);
            cur = z.next;
        }
        cur = r.up.start;
        for (int k = 0; k < r.up.count; k++) {
            const auto &z = book.a[cur];
            y -= book.length(z.word);
            emit_multilevel(z.word, out + y, met);
            cur = z.prev;
        }
        assert(x == r.down.len && x == y);
    }
};

} // namespace flat_tape

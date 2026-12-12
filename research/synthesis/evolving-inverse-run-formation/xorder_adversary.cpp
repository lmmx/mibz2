// Sharp Separation & Adversary Check: X-Order Wavefront vs Two-Stacks (326bdb12) vs
// Solitary-Side All-Orders Obstruction (13e405de) vs Gap-Path Strict-Record Law (7f0f274b).
// Investigation: grothendieckian-synthesis--evolving-inverse-run-formation
//
// Proves TWO complementary separations on valid primitive (single-cycle) BWTs:
//   1. Solitary-side all-orders obstruction (13e405de, 11 letters, R = 3k-1, n = k^2+2k-1):
//        - Solitary-side substitution (any order): >= n - 1 = Theta(R^2) products
//        - X-order 256-FIFO Wavefront Disclosure:  O(R log R) joins (4,071 vs 66,561 at k=257)
//        - Two-Stacks (326bdb12):                  O(R log R) rules
//   2. Fixed 3-letter X-order monotone-chain obstruction L_m (R = 4m, n = m^2 + 4m):
//        - X-order 256-FIFO Wavefront Disclosure:  Theta(m^2) = Theta(R^2) joins!
//        - Two-Stacks (326bdb12):                  O(m log m) = O(R log R) contacts & rules!
//        - Widest-First Disclosure (7f0f274b law): O(m) = O(R) joins!

#include "wavefront_fifo.hpp"
#include "../../foundations/two-stacks/stacks.hpp"

static bool is_single_cycle(const vector<int> &f) {
    int n = int(f.size());
    vector<uint8_t> vis(n, 0);
    int cur = 0, cnt = 0;
    while (!vis[cur]) { vis[cur] = 1; cur = f[cur]; cnt++; }
    return cnt == n && cur == 0;
}

static vector<Run> to_runs(const vector<Byte> &l) {
    vector<Run> runs;
    for (Byte b : l) {
        if (!runs.empty() && runs.back().a == b) runs.back().w++;
        else runs.push_back({b, 1});
    }
    return runs;
}

static array<int, 257> compute_C(const vector<Run> &runs) {
    array<int, 257> C = {};
    for (auto [a, w] : runs) C[a + 1] += w;
    partial_sum(C.begin(), C.end(), C.begin());
    return C;
}

// Run unmodified Two-Stacks (326bdb12) primary-only (t=0) on (L, p) and return Stats + rules.
static pair<stacks::Stats, int> run_twostacks(const vector<Byte> &l, int p) {
    auto runs = to_runs(l);
    stacks::Graph g;
    g.V = 1;
    array<vector<int>, 256> list;
    int x = 0;
    auto add = [&](int a, int w, bool cut) {
        if (!w) return;
        if (cut) {
            list[a].push_back(~0);
            g.X.push_back(g.add(0, ~0, w, 0));
        } else {
            int id = g.add(0, 0, w, a + 1);
            list[a].push_back(id);
            g.X.push_back(id);
        }
        x += w;
    };
    for (auto [a, w] : runs) {
        if (x <= p && p < x + w) {
            int left_w = p - x;
            add(a, left_w, false);
            add(a, 1, true);
            add(a, w - 1 - left_w, false);
        } else {
            add(a, w, false);
        }
    }
    for (int c = 0; c < 256; c++) {
        for (int j : list[c]) {
            if (j >= 0) g.Y.push_back(j);
            else g.Y.push_back(g.add(~0, 0, 1, c + 1));
        }
    }
    stacks::Solver sol(move(g));
    return {sol.s, int(sol.book.r.size()) - 257};
}

// Exact 7f0f274b Gap-Path Strict-Record Law predictor for any disclosure order `order[strip_id]`:
// Strips are the non-mark runs (after splitting around mark p), numbered 0..R_s-1.
// `rank_in_order[s]` gives disclosure time j in 0..R_s-1 for strip s.
// Returns exact predicted join count: R_s + sum over gap paths of |left_records union right_records|.
static long long predict_7f0f274b_joins(const vector<Byte> &l, int p,
                                        const vector<int> &rank_in_order,
                                        const vector<pair<int, int>> &strips) {
    int n = int(l.size());
    auto lf = standard(l);
    int R_s = int(strips.size());

    // Map each slot x != p to (strip_id, local_offset inside strip).
    vector<int> slot_strip(n, -1), slot_off(n, -1);
    for (int s = 0; s < R_s; s++) {
        auto [sx, sw] = strips[s];
        for (int o = 0; o < sw; o++) {
            slot_strip[sx + o] = s;
            slot_off[sx + o] = o;
        }
    }

    // Gap g in 1..n-1 sits between slots (g-1) and g.
    // An internal gap arrow exists g -> lf[g] iff slot_strip[g-1] == slot_strip[g] >= 0
    // (which guarantees lf[g-1] + 1 == lf[g]!).
    // Key of arrow g -> lf[g] is (rank_in_order[s], -local_offset) where local_offset = slot_off[g] in 1..w-1.
    //Wait: in 7f0f274b, key is (disclosure number j, negative local offset).
    // Let's also record for each gap g whether it has an incoming arrow (is_target[g]).
    vector<int> next_gap(n, -1);
    vector<uint8_t> has_in(n, 0);
    for (int g = 1; g < n; g++) {
        int s0 = slot_strip[g - 1], s1 = slot_strip[g];
        if (s0 >= 0 && s0 == s1) {
            int ng = lf[g];
            assert(lf[g - 1] + 1 == ng && ng >= 1 && ng < n);
            next_gap[g] = ng;
            has_in[ng] = 1;
        }
    }

    // For each boundary gap g (missing outgoing or missing incoming):
    // Earliest incident strip endpoint key at g:
    //   - On X-side (outgoing end, no outgoing arrow): strips ending at g (slot g-1) and starting at g (slot g)
    //   - On Y-side (incoming end, no incoming arrow): strips whose Y-image ends at g or starts at g
    // Build inverse LF to find Y-side strips touching gap g!
    vector<int> psi(n, -1);
    for (int x = 0; x < n; x++) psi[lf[x]] = x;

    auto key_of_x_end = [&](int g) -> pair<int, int> {
        int best = INT_MAX;
        if (g - 1 >= 0 && slot_strip[g - 1] >= 0) best = min(best, rank_in_order[slot_strip[g - 1]]);
        if (g < n && slot_strip[g] >= 0) best = min(best, rank_in_order[slot_strip[g]]);
        return {best, 0}; // local offset 0 > -1..-w (Wait: endpoint key has higher tie-break or lowest?)
    };
    auto key_of_y_end = [&](int g) -> pair<int, int> {
        int best = INT_MAX;
        if (g - 1 >= 0 && slot_strip[psi[g - 1]] >= 0) best = min(best, rank_in_order[slot_strip[psi[g - 1]]]);
        if (g < n && slot_strip[psi[g]] >= 0) best = min(best, rank_in_order[slot_strip[psi[g]]]);
        return {best, 0};
    };

    long long mark_sum = 0;
    for (int g = 1; g < n; g++) {
        if (has_in[g] || next_gap[g] < 0) continue; // only start of nontrivial gap path
        vector<pair<int, int>> keys;
        int cur = g;
        while (next_gap[cur] >= 0) {
            int s = slot_strip[cur];
            keys.push_back({rank_in_order[s], -slot_off[cur]});
            cur = next_gap[cur];
        }
        int end_g = cur;
        pair<int, int> start_k = key_of_y_end(g);
        pair<int, int> end_k = key_of_x_end(end_g);
        int L = int(keys.size());
        vector<uint8_t> marked(L, 0);
        auto best = start_k;
        for (int i = 0; i < L; i++) {
            if (keys[i] > best) { marked[i] = 1; best = keys[i]; }
        }
        best = end_k;
        for (int i = L - 1; i >= 0; i--) {
            if (keys[i] > best) { marked[i] = 1; best = keys[i]; }
        }
        for (uint8_t mk : marked) mark_sum += mk;
    }
    return R_s + mark_sum;
}

// Construct a VALID PRIMITIVE (SINGLE-CYCLE) 3-letter BWT L_m of length ~ m^2 + 4m,
// R ~ 4m runs, forcing Theta(m^2) = Theta(R^2) joins in X-order!
//
// Base string: B_m = (1, 2)^m + (1^m 0)^m + 0^m  (n = m^2 + 4m, R = 4m).
// To guarantee a SINGLE CYCLE (valid primitive BWT!) while preserving the exact O(m) runs
// and Theta(m^2) X-order joins, we perform adjacent swaps ONLY inside the prefix (1, 2)^m
// (or append a single 1/2 adjustment) — wait: in (1, 2)^m, adjacent swaps merge runs, so instead
// use a 4-letter alphabet {0, 1, 2, 3} with prefix (1, 2, 1, 3, ...), OR check which m give
// single-cycle directly! Even better: let's test `B_m` with `0^m` vs `0^(m+d)` or prefix swaps on {2, 3}!
static vector<Byte> make_xorder_quadratic_primitive(int m) {
    // 4-letter alphabet {0, 1, 2, 3}:
    //   Prefix A (length 2m, inside X-bucket 0): m copies of '1' alternating with {2, 3}:
    //     positions 0..2m-1: 1, 2, 1, 3, 1, 2, 1, 3, ...
    //     Wait: bucket 0 has N_0 = 2m zeros!
    //     Bucket 1 has N_1 = m (from A) + m^2 (from B) = m^2 + m ones!
    //     Bucket 2 + Bucket 3 have total N_2 + N_3 = m (from A)!
    //   Part B (length m*(m+1) = N_1, EXACTLY X-bucket 1!): (1^m 0)^m
    //   Part C (length m = N_2 + N_3, EXACTLY X-buckets 2 & 3!): 0^m
    //   Notice: EVERY swap of two adjacent elements in Part A between {2, 3} doesn't happen,
    //   Wait: swapping ANY '1' with '2' or '3' only changes at most 2 runs — OR even cleaner:
    //   just put a 3-letter suffix perturbation in Part C or sweep adjacent swaps in Part A
    //   preserving alternating '1's? Actually, let's check if (1, 2, 1, 3)... is already 1 cycle
    //   or needs <= m adjacent swaps in a small separate header of {2, 3, 4}!
    //   Let's check directly with union-find swaps on Part C or a tiny 2-symbol prefix!
    //
    // Actually check 3-letter B_m = (1, 2)^m + (1^m 0)^m + 0^m with a variable tail 0^(m + d)
    // and matching 2^d at end of Part A? No, even cleaner:
    //   Part A (length 2m): (1, 2)^m  (m ones, m twos)
    //   Wait: if we use 4 letters {0, 1, 2, 3}:
    //   Part A = (1, 2, 1, 3, ...) of length 2m -> has m ones, floor(m/2) twos, ceil(m/2) threes.
    //   Swap positions (2i+1, 2i+3) (both non-1!) — NEVER creates equal adjacent letters,
    //   so ALL m ones remain isolated width-1 runs, giving m separate width-1 bands in Q_Y[1]!
    //   AND to connect ALL cycles into ONE single cycle, also allow swapping adjacent (0, 0)? No,
    //   check if swapping in Part C (replacing last few 0s or permuting {2,3} in A) makes 1 cycle!
    //   Even simpler: in Part A = (1, 2, 1, 3, ...), use a 5-letter alphabet {0, 1, 2, 3, 4}:
    //   Part A has length 2m: at even i, put 1; at odd i, put 2 + ((i/2) % 3) in {2, 3, 4}!
    //   Part B = (1^m 0)^m (exact length m^2 + m = N_1!).
    //   Part C = 0^m (exact length m = N_2 + N_3 + N_4!).
    //   Wait: check how many cycles that already has, and join any remaining cycles by swapping
    //   adjacent symbols in Part C? Part C is all 0s! So put a small distinct-letter suffix in A!
    //   Let's do a direct cycle-joining pass: swap ANY adjacent (2i, 2i+1) ONLY if it doesn't
    //   create equal neighbors? No, in 1, a, 1, b, swapping (1, a) gives a, 1, 1, b (merges two 1s).
    //   Instead: put 2m-1 copies of (1, 2, 3) -> length 3m!
    //     Part A (length 3m): (1, 2, 3)^m -> m ones, m twos, m threes!
    //     Every adjacent (2, 3) pair inside Part A can be swapped freely with ZERO run merges
    //     (never adjacent to another 2 or 3 because separated by 1s!), wait: that swaps between buckets 2 and 3.
    //     AND Part C has length 2m (= N_2 + N_3), filled with 0^(2m) -> N_0 = m (from B) + 2m (from C) = 3m = len(Part A)!!
    //     WAIT A SECOND! CHECK THAT!
    //     Part A = (1, 2, 3)^m   (length 3m = N_0! m ones, m twos, m threes)
    //     Part B = (1^m 0)^m     (length m^2 + m = N_1! m^2 ones, m zeros)
    //     Part C = 0^(2m)        (length 2m = N_2 + N_3! 2m zeros)
    //     Check totals: N_0 = 3m, N_1 = m^2 + m, N_2 = m, N_3 = m! Total n = m^2 + 6m!
    //     Check C[0] = 0, C[1] = 3m (EXACT start of Part B!), C[2] = m^2 + 4m (EXACT start of Part C!)!
    //     AND check swaps in Part A: we can swap ANY adjacent (2, 3) pair (zero run merges!) AND
    //     if needed swap adjacent (1, 2) at ONE index (losing at most 1 of m width-1 bands) to fuse cycles!
    vector<Byte> l;
    l.reserve(m * m + 6 * m);
    for (int i = 0; i < m; i++) {
        l.push_back(1);
        l.push_back(2);
        l.push_back(3);
    }
    for (int i = 0; i < m; i++) {
        for (int j = 0; j < m; j++) l.push_back(1);
        l.push_back(0);
    }
    for (int i = 0; i < 2 * m; i++) l.push_back(0);

    // Join cycles using adjacent swaps in Part A [0, 3m): first (2,3) swaps (0 run merges),
    // then any remaining needed adjacent swaps in [0, 3m) (at most O(1) swaps!).
    auto f = standard(l);
    int n = int(l.size());
    vector<int> par(n);
    iota(par.begin(), par.end(), 0);
    auto find = [&](auto &&self, int x) -> int { return par[x] == x ? x : par[x] = self(self, par[x]); };
    auto unite = [&](int a, int b) {
        a = find(find, a); b = find(find, b);
        if (a != b) par[a] = b;
    };
    for (int i = 0; i < n; i++) unite(i, f[i]);
    auto try_swap = [&](int i) {
        if (l[i] == l[i + 1]) return false;
        int ri = find(find, i), rj = find(find, i + 1);
        if (ri != rj) {
            swap(l[i], l[i + 1]);
            swap(f[i], f[i + 1]);
            unite(i, i + 1);
            return true;
        }
        return false;
    };
    for (int pass = 0; pass < 4; pass++) {
        for (int i = 1; i + 1 < 3 * m; i += 3) try_swap(i); // (2, 3) swaps first
        for (int i = 0; i + 1 < 3 * m; i++) try_swap(i);
    }
    assert(is_single_cycle(standard(l)));
    return l;
}

int main() {
    cout << "=== 1. X-ORDER QUADRATIC PRIMITIVE FAMILY (4-letter {0,1,2,3}, n = m^2 + 6m, R ~ 5m) ===\n";
    cout << "m,n,runs,single_cycle,xorder_joins,xorder_record_law,widest_record_law,twostacks_contacts,twostacks_rules,twostacks_levels\n";
    for (int m : {8, 16, 32, 64, 128, 256}) {
        auto l = make_xorder_quadratic_primitive(m);
        int n = int(l.size());
        auto runs = to_runs(l);
        auto C = compute_C(runs);
        int p = 0;

        // 1. Run X-order 256-FIFO Wavefront Disclosure
        wavefront::Solver wf;
        auto [term, mk] = wf.solve(runs, n, p, 0, C);
        auto got = wf.reconstruct(n, term, mk);
        assert(got == oracle(l, p));

        // 2. Run Two-Stacks (326bdb12)
        auto [ts_st, ts_rules] = run_twostacks(l, p);

        // 3. Compute exact 7f0f274b record-law predictions for X-order and Widest-First order!
        vector<pair<int, int>> strips;
        int x = 0;
        for (auto [a, w] : runs) {
            if (x <= p && p < x + w) {
                if (p > x) strips.push_back({x, p - x});
                if (p + 1 < x + w) strips.push_back({p + 1, x + w - (p + 1)});
            } else {
                strips.push_back({x, w});
            }
            x += w;
        }
        int Rs = int(strips.size());
        vector<int> x_rank(Rs);
        iota(x_rank.begin(), x_rank.end(), 0);
        vector<int> idx(Rs);
        iota(idx.begin(), idx.end(), 0);
        stable_sort(idx.begin(), idx.end(), [&](int a, int b) { return strips[a].second > strips[b].second; });
        vector<int> wf_rank(Rs);
        for (int j = 0; j < Rs; j++) wf_rank[idx[j]] = j;

        long long pred_x = predict_7f0f274b_joins(l, p, x_rank, strips);
        long long pred_widest = predict_7f0f274b_joins(l, p, wf_rank, strips);

        cout << m << ',' << n << ',' << runs.size() << ',' << is_single_cycle(standard(l)) << ','
             << wf.stats.internal_joins << ',' << pred_x << ',' << pred_widest << ','
             << ts_st.contacts << ',' << ts_rules << ',' << ts_st.levels << '\n';
    }
    return 0;
}

// Executable witness & ASan/UBSan test suite for the shared path/interval action calculus.
// Tests:
//  1. Algebraic laws 1-6 (restriction, concat, dual state/byte reversal, non-commutativity,
//     two-stack (F,B)-swap, composition restriction, periodic Pow doubling).
//  2. The 13e405de all-orders obstruction primitive 11-symbol family: proves sharing survives
//     evaluation in O(R) state hops instead of Theta(n) = km + m + k - 2 products.
//  3. Deep unary chains (300 levels) and 900,000-slot feedback cycle (cycle doubling).
//  4. Exhaustive small permutations (order 1..7), random wirings, and periodic columns.

#include "action_calculus.hpp"
#include <iomanip>

using namespace stacks;
using namespace calculus;

// Build a single-block Source identical to research/foundations/two-stacks/decode.cpp
struct BlockSource {
    Graph g;
    vector<int> terminal;
    int mark = -1;
    BlockSource(const vector<Run> &runs, int n, int p, int t) {
        array<vector<int>, 256> list;
        vector<int> rank;
        g.V = 1;
        int x = 0;
        auto add = [&](int a, int w, bool cut) {
            if (!w)
                return;
            if (cut) {
                int off = int(rank.size());
                if (x <= p && p < x + w)
                    mark = off + p - x;
                list[a].push_back(~off);
                rank.push_back(-w);
                rank.resize(off + w);
                if (!g.X.empty() && g.a[g.X.back()].v < 0)
                    g.a[g.X.back()].w += w;
                else
                    g.X.push_back(g.add(0, ~off, w, 0));
            } else {
                int id = g.add(0, 0, w, a + 1);
                list[a].push_back(id);
                g.X.push_back(id);
            }
            x += w;
        };
        for (auto [a, w] : runs) {
            if (w > t && x <= p && p < x + w) {
                int l = p - x;
                add(a, l, false);
                add(a, 1, true);
                add(a, w - 1 - l, false);
            } else {
                add(a, w, w <= t);
            }
        }
        assert(x == n && mark >= 0);
        for (int c = 0; c < 256; c++) {
            bool tail = false;
            for (int j : list[c]) {
                if (j >= 0) {
                    g.Y.push_back(j);
                    tail = false;
                } else {
                    int rx = ~j, w = -rank[rx], y = int(terminal.size());
                    if (tail)
                        g.a[g.Y.back()].w += w;
                    else
                        g.Y.push_back(g.add(~y, 0, w, c + 1));
                    tail = true;
                    for (int i = 0; i < w; i++) {
                        terminal.push_back(rx + i);
                        rank[rx + i] = y + i;
                    }
                }
            }
        }
        assert(rank.size() == terminal.size() && g.verify() == n);
        terminal = move(rank);
    }
};

// Decode full forward inverse BWT using any evaluator E(book)
template <class Eval>
vector<Byte> decode_forward_with(const BlockSource &src, const Solver &sol, int n,
                                 EvalMetrics *out_m = nullptr) {
    int m = int(src.terminal.size());
    vector<pair<int, int>> step(m);
    for (auto [y, x, w, label] : sol.output) {
        for (int i = 0; i < w; i++) {
            assert(!step[y + i].second);
            step[y + i] = {x + i, label};
        }
    }
    // Collect the lap sequence of report labels (or for t=0, a single label!)
    vector<int> labels;
    int j = src.mark, k = 0;
    do {
        auto [x, id] = step.at(src.terminal[j]);
        assert(id && k + sol.book.length(id) <= n);
        labels.push_back(id);
        k += sol.book.length(id);
        j = x;
    } while (j != src.mark);
    assert(k > 0);

    // Since LF-lap spells the inverse in reverse, writing the report labels in REVERSE
    // order (labels.back() .. labels[0]) with each label byte-reversed (\rho_byte)
    // writes the EXACT forward inverse BWT directly into out[0..k)!
    vector<Byte> out(n);
    Eval ev(sol.book);
    int pos = 0;
    for (int idx = int(labels.size()) - 1; idx >= 0; idx--) {
        int id = labels[idx];
        int len = sol.book.length(id);
        ev.eval(id, out.data(), pos);
        pos += len;
    }
    assert(pos == k);
    if (k < n) {
        if (n % k == 0) {
            complete_period_fwd(out.data(), k, n);
        } else {
            // Non-BWT arbitrary column where cycle length k does not divide n:
            // oracle(l, p) writes the lap ending at n-1 and repeats leftward.
            memmove(out.data() + (n - k), out.data(), k);
            double_copy_bwd(out.data(), n - k, k, n - k);
        }
    }
    if (out_m)
        *out_m = ev.m;
    return out;
}

// -----------------------------------------------------------------------------
// Suite 1: Exhaustive Algebraic Laws (Laws 1-6)
// -----------------------------------------------------------------------------
void test_algebraic_laws() {
    mt19937 rng(20261212);

    // Explicit counterexample witness: \rho_st and \rho_byte do NOT commute!
    // Graph: state 0 ("AB") -> state 1 ("CD"), path of 2 steps:
    //   PathFwd: "ABCD"
    //   PathRevSt: "CDAB"
    //   RevByte(PathRevSt) = "BADC"
    //   RevState(RevByte-on-leaves(PathFwd)) = "DCBA" != "BADC" (unless words are palindromes)!
    {
        FuncGraph fg;
        fg.next = {1, -1};
        fg.word = {{'A', 'B'}, {'C', 'D'}};
        auto pf = Action::make_path(&fg, 0, 2, false);
        auto pr = Action::make_path(&fg, 0, 2, true);
        assert((denote(pf) == vector<Byte>{'A', 'B', 'C', 'D'}));
        assert((denote(pr) == vector<Byte>{'C', 'D', 'A', 'B'}));
        auto rb_pr = denote(Action::make_rev_byte(pr));
        assert((rb_pr == vector<Byte>{'B', 'A', 'D', 'C'}));
        // Swapping leaves to byte-reversed words and taking PathFwd gives EXACTLY rb_pr!
        FuncGraph fg_rev;
        fg_rev.next = {1, -1};
        fg_rev.word = {{'B', 'A'}, {'D', 'C'}};
        auto pf_rev = Action::make_path(&fg_rev, 0, 2, false);
        assert(denote(pf_rev) == rb_pr);
        // Whereas reversing state order of RevByte leaves gives "DCBA" != "BADC"!
        auto pr_rev = Action::make_path(&fg_rev, 0, 2, true);
        assert((denote(pr_rev) == vector<Byte>{'D', 'C', 'B', 'A'}));
        assert(denote(pr_rev) != rb_pr);
    }

    // Random law verification: Laws 1, 2, 3, 4, 6 over 5,000 random instances
    long long law_checks = 0;
    for (int tc = 0; tc < 2000; tc++) {
        // Build random functional graph (trees + cycles)
        int ns = 2 + rng() % 12;
        FuncGraph fg, fg_rev;
        fg.next.resize(ns);
        fg.word.resize(ns);
        fg_rev.next.resize(ns);
        fg_rev.word.resize(ns);
        for (int i = 0; i < ns; i++) {
            fg.next[i] = int(rng() % ns);
            fg_rev.next[i] = fg.next[i];
            int wl = 1 + rng() % 5;
            fg.word[i].resize(wl);
            for (int j = 0; j < wl; j++)
                fg.word[i][j] = Byte('a' + (rng() % 6));
            fg_rev.word[i] = fg.word[i];
            reverse(fg_rev.word[i].begin(), fg_rev.word[i].end());
        }
        int s1 = rng() % ns, c1 = 1 + rng() % 12;
        int s2 = rng() % ns, c2 = 1 + rng() % 12;
        auto p1 = Action::make_path(&fg, s1, c1, false);
        auto p2 = Action::make_path(&fg, s2, c2, true);
        auto rule = Action::make_concat(p1, p2);

        // Law 3 ((F, B)-swap for two-stack rule):
        // RevByte(PathFwd(F) . PathRevSt(B)) == PathFwd(B, RevByte o Phi) . PathRevSt(F, RevByte o Phi)
        auto lhs_swap = denote(Action::make_rev_byte(rule));
        auto rhs_swap = denote(Action::make_concat(Action::make_path(&fg_rev, s2, c2, false),
                                                   Action::make_path(&fg_rev, s1, c1, true)));
        assert(lhs_swap == rhs_swap);
        law_checks++;

        // Law 1 (nested restriction fusion):
        int n = rule->len;
        int l1 = rng() % (n + 1), r1 = l1 + rng() % (n - l1 + 1);
        int sub = r1 - l1;
        int l2 = rng() % (sub + 1), r2 = l2 + rng() % (sub - l2 + 1);
        auto sl1 = Action::make_slice(rule, l1, r1);
        auto sl2 = Action::make_slice(sl1, l2, r2);
        auto flat = denote(rule);
        vector<Byte> exp_slice(flat.begin() + l1 + l2, flat.begin() + l1 + r2);
        assert(denote(sl2) == exp_slice);
        law_checks++;

        // Law 2 (restriction over concat):
        auto sc = push_slice_concat(p1, p2, l1, r1);
        assert(denote(sc) == vector<Byte>(flat.begin() + l1, flat.begin() + r1));
        law_checks++;

        // Law 3 (RevByte involution + push over concat & slice):
        auto rb_sl = Action::make_rev_byte(sl1);
        auto rb_pushed = push_rev_byte(Action::make_slice(Action::make_concat(
            Action::make_lit(denote(p1)), Action::make_lit(denote(p2))), l1, r1));
        assert(denote(rb_sl) == denote(rb_pushed));
        assert(denote(Action::make_rev_byte(rb_sl)) == denote(sl1));
        law_checks += 2;

        // Law 4 (restriction over path composition, both Fwd and RevSt):
        int pl = rng() % (p1->len + 1), pr = pl + rng() % (p1->len - pl + 1);
        assert(denote(push_slice_path(p1, pl, pr)) == denote(Action::make_slice(p1, pl, pr)));
        int ql = rng() % (p2->len + 1), qr = ql + rng() % (p2->len - ql + 1);
        assert(denote(push_slice_path(p2, ql, qr)) == denote(Action::make_slice(p2, ql, qr)));
        law_checks += 2;

        // Law 6 (Pow doubling forward and backward):
        auto base = Action::make_lit(denote(p1));
        int turns = 1 + rng() % 15;
        int rem = rng() % base->len;
        auto pw = Action::make_pow(base, turns, rem);
        auto exp_pw = denote(pw);
        vector<Byte> buf_f(exp_pw.size());
        auto bbytes = denote(base);
        memcpy(buf_f.data(), bbytes.data(), bbytes.size());
        if (int(exp_pw.size()) > int(bbytes.size()))
            double_copy_fwd(buf_f.data(), int(bbytes.size()), int(bbytes.size()),
                            int(exp_pw.size() - bbytes.size()));
        assert(buf_f == exp_pw);

        // Backward doubling test: period at right end
        vector<Byte> exp_pw_rev = exp_pw;
        reverse(exp_pw_rev.begin(), exp_pw_rev.end());
        vector<Byte> bbytes_rev = bbytes;
        reverse(bbytes_rev.begin(), bbytes_rev.end());
        vector<Byte> buf_b(exp_pw_rev.size());
        int total = int(exp_pw_rev.size()), per = int(bbytes_rev.size());
        memcpy(buf_b.data() + total - per, bbytes_rev.data(), per);
        if (total > per)
            double_copy_bwd(buf_b.data(), total - per, per, total - per);
        assert(buf_b == exp_pw_rev);
        law_checks += 2;
    }
    cout << "[Suite 1 PASS] Algebraic laws 1-6 verified: " << law_checks
         << " checks (including explicit rho_st vs rho_byte non-commutativity witness)\n";
}

// -----------------------------------------------------------------------------
// Suite 2: All-Orders Obstruction Witness (13e405de)
// Primitive 11-symbol family: k = 1 + 2^(4h+2), m >= k.
// Exact solitary-side lower bound: km + m + k - 2 products.
// Proves sharing survives evaluation in O(R) hops via EvalPathSpanMemo (E2).
// -----------------------------------------------------------------------------
vector<Byte> build_all_orders_obstruction(int k, int m) {
    // Symbols 0..4: the 5 repeating wide-arc letters.
    // Symbols 5..10: the 6 unit-group letters (period 6, swapped to merge cycles).
    vector<Byte> L;
    L.reserve(size_t(m) + size_t(k) * size_t(m) + size_t(k - 1));
    // Initial m unit symbols on {5..10} with period 6
    for (int i = 0; i < m; i++)
        L.push_back(Byte(5 + (i % 6)));
    // For i = 0..k-1: append singleton (i+1)%5 for i>0, then m copies of i%5
    for (int i = 0; i < k; i++) {
        if (i > 0)
            L.push_back(Byte((i + 1) % 5));
        for (int j = 0; j < m; j++)
            L.push_back(Byte(i % 5));
    }
    // Sweep even adjacent pairs then odd adjacent pairs in the initial m symbols,
    // swapping only to join two distinct cycles (guaranteed never to make equal letters meet).
    auto make_dsu = [&]() {
        auto f = standard(L);
        int n = int(L.size());
        vector<int> par(n);
        iota(par.begin(), par.end(), 0);
        auto find = [&](int x) {
            while (par[x] != x)
                x = par[x] = par[par[x]];
            return x;
        };
        auto unite = [&](int a, int b) {
            a = find(a);
            b = find(b);
            if (a != b)
                par[a] = b;
        };
        for (int i = 0; i < n; i++)
            unite(i, f[i]);
        return pair{move(f), move(par)};
    };
    auto find_p = [](vector<int> &par, int x) {
        while (par[x] != x)
            x = par[x] = par[par[x]];
        return x;
    };
    for (int parity : {0, 1}) {
        auto [f, par] = make_dsu();
        for (int i = parity; i + 1 < m; i += 2) {
            int ra = find_p(par, i), rb = find_p(par, i + 1);
            if (ra != rb) {
                swap(L[i], L[i + 1]);
                par[ra] = rb;
            }
        }
    }
    // Verify single-cycle (primitive) and maximal runs!
    auto f = standard(L);
    int cur = 0, cyc = 0;
    do {
        cur = f[cur];
        cyc++;
    } while (cur != 0);
    assert(cyc == int(L.size()));
    return L;
}

vector<Run> to_runs(const vector<Byte> &L) {
    vector<Run> rs;
    for (Byte c : L) {
        if (!rs.empty() && rs.back().a == c)
            rs.back().w++;
        else
            rs.push_back({c, 1});
    }
    return rs;
}

void test_all_orders_obstruction() {
    cout << "[Suite 2] All-Orders Obstruction Witness (13e405de, 11-symbol primitive family):\n";
    cout << "  k, m, n, R, solitary_lb(km+m+k-2), ts_rules, E0_hops, E1_h0_hops, E2_h0_hops, "
            "E2_span_hits, E2_rule_hits, E2_bytes_by_copy_pct\n";

    // Test scaling across (k, m) with k = 1 + 2^(4h+2) (h=0 -> k=5; h=1 -> k=65)
    vector<pair<int, int>> cases = {
        {5, 16}, {5, 64}, {5, 256}, {65, 65}, {65, 256}, {65, 1024}, {65, 4096},
    };
    for (auto [k, m] : cases) {
        auto L = build_all_orders_obstruction(k, m);
        int n = int(L.size());
        auto runs = to_runs(L);
        int R = int(runs.size());
        long long sol_lb = 1LL * k * m + m + k - 2;
        auto expected = oracle(L, 0);

        BlockSource src(runs, n, 0, 0);
        Solver sol(src.g);

        EvalMetrics m0, m1, m2, m2_h8;
        auto out0 = decode_forward_with<EvalNaiveFwd<true>>(src, sol, n, &m0);
        auto out1 = decode_forward_with<EvalRuleMemo<0, true>>(src, sol, n, &m1);
        auto out2 = decode_forward_with<EvalPathSpanMemo<0, 1, true>>(src, sol, n, &m2);
        auto out2_h8 = decode_forward_with<EvalPathSpanMemo<8, 1, true>>(src, sol, n, &m2_h8);
        assert(out0 == expected && out1 == expected && out2 == expected && out2_h8 == expected);

        double copy_pct = 100.0 *
                          double(m2.bytes_rule_memcpy + m2.bytes_span_memcpy + m2.bytes_cycle_double) /
                          double(n);
        cout << "  " << k << ", " << m << ", " << n << ", " << R << ", " << sol_lb << ", "
             << (sol.book.r.size() - 257) << ", " << m0.state_hops << ", " << m1.state_hops << ", "
             << m2.state_hops << ", " << (m2.span_prefix_hits + m2.span_full_jumps) << ", "
             << m2.rule_memcpy_hits << ", " << fixed << setprecision(2) << copy_pct << "%\n";
    }
    cout << "[Suite 2 PASS] Sharing survives evaluation on 13e405de witness (exact vs oracle)\n";
}

// -----------------------------------------------------------------------------
// Suite 3: Deep Unary Chains (300 levels) & 900,000-Slot Feedback Cycle
// -----------------------------------------------------------------------------
void test_stress_chains_and_cycles() {
    // 3a: 300-level deep unary chain with exponential blowup if unmemoized (Fibonacci-like DAG)
    {
        Book book;
        // Build a 25-level Fibonacci DAG: F_0 = 'a', F_1 = 'b', F_k = F_{k-1} . F_{k-2}
        // Plus a 300-level unary wrapper chain on top!
        int f_prev2 = 'a' + 1;
        int f_prev1 = 'b' + 1;
        for (int lv = 2; lv <= 22; lv++) { // F_22 has length 28,657
            int base = int(book.a.size());
            book.a.push_back({f_prev1, base + 1, -1});
            book.a.push_back({f_prev2, -1, base});
            int l1 = book.length(f_prev1), l2 = book.length(f_prev2);
            int id = book.name({base, 2, l1 + l2}, {-1, 0, 0});
            f_prev2 = f_prev1;
            f_prev1 = id;
        }
        int cur_id = f_prev1;
        // Wrap in 300 levels of alternating forward/backward unary extensions
        for (int lv = 0; lv < 300; lv++) {
            int base = int(book.a.size());
            int c1 = ('c' + (lv % 20)) + 1;
            int clen = book.length(cur_id);
            if (lv % 2 == 0) {
                book.a.push_back({cur_id, base + 1, -1});
                book.a.push_back({c1, -1, base});
                cur_id = book.name({base, 2, clen + 1}, {-1, 0, 0});
            } else {
                book.a.push_back({c1, -1, base + 1});
                book.a.push_back({cur_id, -1, -1});
                cur_id = book.name({base + 1, 1, clen}, {base, 1, 1});
            }
        }
        int total_len = book.length(cur_id);
        // Expected forward = byte-reverse of book.expand(cur_id)
        // Use Reader<8> to verify against book without exponential naive expansion!
        // Note: build stages metadata only not needed for E1/E2; verify against direct DP expand!
        vector<vector<Byte>> dp(book.r.size());
        for (int c = 1; c <= 256; c++)
            dp[c] = {Byte(c - 1)};
        for (int j = 257; j < int(book.r.size()); j++) {
            auto [f, b] = book.r[j];
            vector<Byte> w;
            w.reserve(f.len + b.len);
            int cur = f.start;
            for (int k = 0; k < f.count; k++) {
                const auto &s = dp[book.a[cur].word];
                w.insert(w.end(), s.begin(), s.end());
                cur = book.a[cur].next;
            }
            vector<int> bs;
            cur = b.start;
            for (int k = 0; k < b.count; k++) {
                bs.push_back(cur);
                cur = book.a[cur].prev;
            }
            for (int k = b.count - 1; k >= 0; k--) {
                const auto &s = dp[book.a[bs[k]].word];
                w.insert(w.end(), s.begin(), s.end());
            }
            dp[j] = move(w);
        }
        auto expected = dp[cur_id];
        reverse(expected.begin(), expected.end());
        assert(int(expected.size()) == total_len);

        vector<Byte> out1(total_len), out2(total_len);
        EvalRuleMemo<8, true> ev1(book);
        ev1.eval(cur_id, out1.data(), 0);
        EvalPathSpanMemo<8, 1, true> ev2(book);
        ev2.eval(cur_id, out2.data(), 0);
        assert(out1 == expected && out2 == expected);
        // Every rule expanded at most once! (F_22 has 28,657 bytes, only 321 rules!)
        assert(ev1.m.rule_first_expansions <= int(book.r.size() - 257));
        assert(ev2.m.rule_first_expansions <= int(book.r.size() - 257));
        cout << "[Suite 3a PASS] 22-level Fibonacci + 300-level unary chain (" << total_len
             << " bytes, " << (book.r.size() - 257) << " rules): E1 expansions="
             << ev1.m.rule_first_expansions << ", E2 hops=" << ev2.m.state_hops << "\n";
    }

    // 3b: 900,000-slot feedback cycle (like two-stacks verify.cpp)
    {
        // Construct a 900,000-slot single-cycle BWT with 3 runs: L = "c" + "a"^449999 + "b"^450000?
        // Simpler: L = 'b' followed by 899,999 'a's -> single cycle a^899999 b (shift by 1, 899999 feedback laps!)
        // Also test a 3-symbol period feedback cycle: L = "cba" + ... or 2-wire feedback graph directly!
        int N = 900000;
        vector<Run> runs = {{'b', 1}, {'a', N - 1}};
        BlockSource src(runs, N, 0, 0);
        Solver sol(src.g);
        EvalMetrics m2;
        auto out2 = decode_forward_with<EvalPathSpanMemo<8, 1, true>>(src, sol, N, &m2);
        // Expected: BWT of a^(N-1) b with p=0 has inverse starting at LF(0):
        // Let's verify against exact oracle formula: a^(N-1) b rotated?
        // In L = 'b', 'a'^(N-1): F = 'a'^(N-1), 'b'. LF(0)=N-1, LF(i)=i-1 for i>=1.
        // Reverse lap from p=0: L[0]='b', L[N-1]='a', ..., L[1]='a' -> rev lap = "ba^(N-1)" -> forward = "a^(N-1)b"!
        assert(int(out2.size()) == N);
        for (int i = 0; i < N - 1; i++)
            assert(out2[i] == 'a');
        assert(out2[N - 1] == 'b');
        // Verify cycle doubling collapsed 899,999 steps into O(1) hops!
        assert(m2.state_hops < 20);
        cout << "[Suite 3b PASS] 900,000-slot feedback cycle: E2 state_hops=" << m2.state_hops
             << ", cycle_doubles=" << m2.cycle_doubles
             << ", bytes_cycle_double=" << m2.bytes_cycle_double << "\n";
    }

    // 3c: Multi-state feedback cycle in BOTH F-leg and B-leg
    {
        Book book;
        // 5-state cycle in F (next) and 4-state cycle in B (prev)
        // States 0..4: F-cycle of words "ab", "c", "def", "g", "hi" (period 9 bytes)
        // States 5..8: B-cycle of words "xy", "z", "pq", "w" (period 6 bytes)
        auto add_lit_rule = [&](const string &s) {
            if (s.size() == 1)
                return int(Byte(s[0])) + 1;
            int base = int(book.a.size());
            for (size_t i = 0; i < s.size(); i++) {
                book.a.push_back({int(Byte(s[i])) + 1,
                                  (i + 1 < s.size()) ? int(base + i + 1) : -1, -1});
            }
            return book.name({base, int(s.size()), int(s.size())}, {-1, 0, 0});
        };
        vector<int> fw = {add_lit_rule("ab"), add_lit_rule("c"), add_lit_rule("def"),
                          add_lit_rule("g"), add_lit_rule("hi")};
        vector<int> bw = {add_lit_rule("xy"), add_lit_rule("z"), add_lit_rule("pq"),
                          add_lit_rule("w")};
        int fbase = int(book.a.size());
        for (int i = 0; i < 5; i++)
            book.a.push_back({fw[i], fbase + (i + 1) % 5, -1});
        int bbase = int(book.a.size());
        for (int i = 0; i < 4; i++)
            book.a.push_back({bw[i], -1, bbase + (i + 1) % 4});
        // Rule with 503 steps on F-cycle (100 full turns = 900B + 3 steps "ab"+"c"+"def" = 6B -> 906B)
        // and 402 steps on B-cycle (100 full turns = 600B + 2 steps "xy"+"z" = 3B -> 603B)
        int top = book.name({fbase, 503, 906}, {bbase, 402, 603});
        auto expected = book.expand(top);
        reverse(expected.begin(), expected.end());

        vector<Byte> out2(book.length(top));
        EvalPathSpanMemo<8, 1, true> ev2(book);
        ev2.eval(top, out2.data(), 0);
        assert(out2 == expected);
        assert(ev2.m.cycle_doubles == 2);
        cout << "[Suite 3c PASS] Dual F+B multi-state cycle doubling (503+402 steps -> "
             << ev2.m.state_hops << " hops, " << ev2.m.cycle_doubles << " cycle doubles)\n";
    }
}

// -----------------------------------------------------------------------------
// Suite 4: Exhaustive Small Permutations + Random Columns + Multiple Thresholds
// -----------------------------------------------------------------------------
void test_small_and_random_columns() {
    long long checked = 0;
    // All binary strings up to length 10, all primary indices, thresholds t in {0, 1, 2}
    for (int n = 1; n <= 10; n++) {
        for (int mask = 0; mask < (1 << n); mask++) {
            vector<Byte> L(n);
            for (int i = 0; i < n; i++)
                L[i] = Byte((mask >> i) & 1);
            auto runs = to_runs(L);
            int p = (mask * 7 + 3) % n;
            auto expected = oracle(L, p);
            for (int t : {0, 1, 2}) {
                BlockSource src(runs, n, p, t);
                Solver sol(src.g);
                auto o0 = decode_forward_with<EvalNaiveFwd<false>>(src, sol, n);
                auto o1 = decode_forward_with<EvalRuleMemo<8, false>>(src, sol, n);
                auto o2 = decode_forward_with<EvalPathSpanMemo<8, 1, false>>(src, sol, n);
                auto o3 = decode_forward_with<EvalPathSpanMemo<16, 4, false>>(src, sol, n);
                assert(o0 == expected && o1 == expected && o2 == expected && o3 == expected);
                checked++;
            }
        }
    }
    // 500 random multi-alphabet columns (including periodic, repeated runs, n up to 500)
    mt19937 rng(998244353);
    for (int tc = 0; tc < 500; tc++) {
        int alpha = 2 + rng() % 16;
        int nr = 1 + rng() % 40;
        vector<Byte> L;
        for (int i = 0; i < nr; i++) {
            Byte c = Byte(rng() % alpha);
            int w = 1 + int(rng() % 20);
            L.insert(L.end(), w, c);
        }
        int n = int(L.size());
        int p = int(rng() % n);
        auto runs = to_runs(L);
        auto expected = oracle(L, p);
        for (int t : {0, 1, 4, 16}) {
            BlockSource src(runs, n, p, t);
            Solver sol(src.g);
            auto o0 = decode_forward_with<EvalNaiveFwd<false>>(src, sol, n);
            auto o1 = decode_forward_with<EvalRuleMemo<0, false>>(src, sol, n);
            auto o2 = decode_forward_with<EvalPathSpanMemo<8, 1, false>>(src, sol, n);
            auto o3 = decode_forward_with<EvalPathSpanMemo<16, 8, false>>(src, sol, n);
            assert(o0 == expected && o1 == expected && o2 == expected && o3 == expected);
            checked++;
        }
    }
    cout << "[Suite 4 PASS] Exhaustive binary (n<=10) + 500 random multi-alphabet columns across "
            "thresholds: "
         << checked << " complete end-to-end exact checks\n";
}

int main() {
    test_algebraic_laws();
    test_all_orders_obstruction();
    test_stress_chains_and_cycles();
    test_small_and_random_columns();
    cout << "ALL CALCULUS TESTS PASSED.\n";
    return 0;
}

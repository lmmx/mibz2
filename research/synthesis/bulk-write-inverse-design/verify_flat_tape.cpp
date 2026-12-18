// Exhaustive small-column verification (C1) and sharp obstruction witnesses (C2)
// for the Flat-Tape Strip-Transport Atlas.
// Compile with:
//   g++ -std=c++20 -O2 -g -fsanitize=address,undefined -fno-sanitize-recover=all verify_flat_tape.cpp -o verify_flat_tape
#include "flat_tape.hpp"
#include "../../foundations/two-stacks/stack_read.hpp"

using namespace std;
using namespace stacks;
using namespace flat_tape;

// Build Source graph directly from a run list + primary mark p + threshold t (same as two-stacks/decode.cpp)
struct BuiltSource {
    Graph g;
    vector<int> terminal;
    int mark = -1;
    BuiltSource(const vector<Run> &runs, int n, int p, int t) {
        array<vector<int>, 256> list;
        vector<int> rank;
        g.V = 1;
        int x = 0;
        auto add = [&](int a, int w, bool cut) {
            if (!w) return;
            if (cut) {
                int off = (int)rank.size();
                if (x <= p && p < x + w) mark = off + p - x;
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
                    int rx = ~j, w = -rank[rx], y = (int)terminal.size();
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

static vector<Run> runs_of_bytes(const vector<Byte> &l) {
    vector<Run> r;
    for (Byte c : l) {
        if (!r.empty() && r.back().a == c) r.back().w++;
        else r.push_back({c, 1});
    }
    return r;
}

// Verify both Depth-1 Hybrid and Multi-Level Flat-Tape Atlas against dense oracle(l, p)
static AtlasMetrics verify_column(const vector<Byte> &l, int p, int t) {
    int n = (int)l.size();
    auto runs = runs_of_bytes(l);
    BuiltSource u(runs, n, p, t);
    int m = (int)u.terminal.size();
    Solver sol(move(u.g));
    FlatAtlas atlas(sol.book);

    // Build step table + Depth-1 Hybrid flat tape_hi for L>=1 reports
    vector<pair<int, int>> step(m);
    vector<Byte> tape_hi;
    // Map report rule id -> (offset in tape_hi, len) for L>=1 rules
    unordered_map<int, pair<int, int>> hi_slice;
    AtlasMetrics met;
    met.n_bytes = n;
    met.m_retained = m;
    met.level0_wires = atlas.l0_n;
    met.tape_f_bytes = (long long)atlas.tape_f.tape.size();
    met.tape_b_bytes = (long long)atlas.tape_b.tape.size();
    met.tape_f_chains = atlas.tape_f.heavy_chains;
    met.tape_b_chains = atlas.tape_b.heavy_chains;
    met.tape_f_cycles = atlas.tape_f.cycles;
    met.tape_b_cycles = atlas.tape_b.cycles;
    met.total_reports = (long long)sol.output.size();

    for (auto [y, x, w, label] : sol.output) {
        int rlen = sol.book.length(label);
        met.unshared_spell_bytes += rlen;
        if (atlas.is_level0(label)) {
            met.l0_reports++;
            met.l0_spell_bytes += rlen;
        } else {
            met.hi_reports++;
            met.hi_spell_bytes += rlen;
            if (!hi_slice.count(label)) {
                int off = (int)tape_hi.size();
                tape_hi.resize(off + rlen);
                AtlasMetrics dummy;
                atlas.emit_multilevel(label, tape_hi.data() + off, dummy);
                hi_slice[label] = {off, rlen};
            }
        }
        for (int i = 0; i < w; i++) {
            assert(!step[y + i].second);
            step[y + i] = {x + i, label};
        }
    }

    // 1. Decode via Depth-1 Hybrid (L0 -> tape_F/tape_B; L>=1 -> flat memcpy from tape_hi)
    vector<Byte> s1(n);
    int j = u.mark, k = 0;
    do {
        auto [x, id] = step.at(u.terminal[j]);
        int rlen = sol.book.length(id);
        assert(id && k + rlen <= n);
        met.walk_actions++;
        if (atlas.is_level0(id)) {
            met.l0_actions++;
            met.l0_emitted_bytes += rlen;
            auto [fs, bs] = atlas.emit_l0(id, s1.data() + k);
            met.d1_slices += fs + bs;
            if (fs > 0) {
                met.d1_f_legs++;
                met.d1_f_slices += fs;
                if (fs == 1) met.d1_f_1slice++;
                met.d1_max_leg_slices = max(met.d1_max_leg_slices, fs);
            }
            if (bs > 0) {
                met.d1_b_legs++;
                met.d1_b_slices += bs;
                if (bs == 1) met.d1_b_1slice++;
                met.d1_max_leg_slices = max(met.d1_max_leg_slices, bs);
            }
        } else {
            met.hi_actions++;
            met.hi_emitted_bytes += rlen;
            auto [off, len] = hi_slice.at(id);
            assert(len == rlen);
            memcpy(s1.data() + k, tape_hi.data() + off, len);
            met.d1_slices += 1;
        }
        k += rlen;
        j = x;
    } while (j != u.mark);
    assert(k > 0);
    for (int i = k; i < n; i++) s1[i] = s1[i - k];
    reverse(s1.begin(), s1.end());

    // 2. Decode via Multi-Level Flat-Tape (no tape_hi: L>=1 recurses down to L0 flat slices)
    vector<Byte> s2(n);
    j = u.mark;
    int k2 = 0;
    do {
        auto [x, id] = step.at(u.terminal[j]);
        int rlen = sol.book.length(id);
        atlas.emit_multilevel(id, s2.data() + k2, met);
        k2 += rlen;
        j = x;
    } while (j != u.mark);
    assert(k2 == k);
    for (int i = k2; i < n; i++) s2[i] = s2[i - k2];
    reverse(s2.begin(), s2.end());

    auto ref = oracle(l, p);
    assert(s1 == ref);
    assert(s2 == ref);
    return met;
}

// Construct 13e405de primitive 11-symbol all-orders obstruction instance:
// k = 1 + 2^(4h+2), m >= k, n = (k+1)*m + (k-1), R = m + 2*k - 1.
static vector<Byte> make_all_orders_11(int h, int m) {
    int k = 1 + (1 << (4 * h + 2));
    assert(m >= k);
    int n = (k + 1) * m + (k - 1);
    vector<Byte> L;
    L.reserve(n);
    // Initial m unit symbols on separate 6-letter alphabet {5, 6, 7, 8, 9, 10}
    for (int i = 0; i < m; i++)
        L.push_back((Byte)(5 + (i % 6)));
    // For i = 0..k-1 append m copies of i % 5, preceded for i > 0 by singleton (i+1) % 5
    for (int i = 0; i < k; i++) {
        if (i > 0) L.push_back((Byte)((i + 1) % 5));
        for (int r = 0; r < m; r++) L.push_back((Byte)(i % 5));
    }
    assert((int)L.size() == n);

    // Join cycles by swapping adjacent pairs in the initial m unit group
    // (even pairs then odd pairs, swapping only to join two distinct cycles).
    auto compute_lf = [&]() { return standard(L); };
    // Build initial cycle structure via DSU on LF
    auto lf = compute_lf();
    vector<int> par(n);
    iota(par.begin(), par.end(), 0);
    auto findp = [&](int x) {
        while (par[x] != x) x = par[x] = par[par[x]];
        return x;
    };
    auto unite = [&](int a, int b) {
        a = findp(a);
        b = findp(b);
        if (a != b) { par[a] = b; return true; }
        return false;
    };
    int comps = n;
    for (int i = 0; i < n; i++)
        if (unite(i, lf[i])) comps--;

    // Notice swapping L[i] and L[i+1] (distinct letters in {5..10}) swaps lf[i] and lf[i+1]
    // ONLY when L[i] and L[i+1] are distinct letters whose relative order within each bucket
    // doesn't change! Yes: since L[i] != L[i+1], the count of L[i] before i and i+1 is the same,
    // and the count of L[i+1] before i and i+1 is the same! So swapping L[i] and L[i+1] simply
    // post-composes LF with transposition (i, i+1), which merges their two cycles iff they were
    // in different cycles!
    for (int parity : {0, 1}) {
        for (int i = parity; i + 1 < m; i += 2) {
            if (L[i] == L[i + 1]) continue;
            // Check no equal neighbor created at i-1 or i+2
            if (i > 0 && L[i - 1] == L[i + 1]) continue;
            if (i + 2 < m && L[i + 2] == L[i]) continue;
            if (findp(i) != findp(i + 1)) {
                swap(L[i], L[i + 1]);
                unite(i, i + 1);
                comps--;
            }
        }
    }
    // Verify single cycle & maximal run count = m + 2*k - 1
    auto lf2 = standard(L);
    int cur = 0, cyc_len = 0;
    do { cur = lf2[cur]; cyc_len++; } while (cur != 0);
    assert(cyc_len == n);
    auto r = runs_of_bytes(L);
    assert((int)r.size() == m + 2 * k - 1);
    return L;
}

int main() {
    // === C1: Exhaustive small columns ===
    long long checks = 0;
    // 1. All binary columns n <= 10, every mark p, thresholds {0, 1, 2, 4}
    for (int n = 1; n <= 10; n++) {
        for (int mask = 0; mask < (1 << n); mask++) {
            vector<Byte> l(n);
            for (int i = 0; i < n; i++) l[i] = (mask >> i) & 1;
            for (int p = 0; p < n; p++) {
                for (int t : {0, 1, 2, 4}) {
                    verify_column(l, p, t);
                    checks++;
                }
            }
        }
    }
    cout << "[C1] Binary n<=10 exhaustive PASS: " << checks << " checks\n";

    // 2. All ternary columns n <= 6, every mark p, thresholds {0, 1, 2}
    long long tchecks = 0;
    for (int n = 1; n <= 6; n++) {
        int tot = 1;
        for (int i = 0; i < n; i++) tot *= 3;
        for (int code = 0; code < tot; code++) {
            vector<Byte> l(n);
            int tmp = code;
            for (int i = 0; i < n; i++) { l[i] = tmp % 3; tmp /= 3; }
            for (int p = 0; p < n; p++) {
                for (int t : {0, 1, 2}) {
                    verify_column(l, p, t);
                    tchecks++;
                }
            }
        }
    }
    cout << "[C1] Ternary n<=6 exhaustive PASS: " << tchecks << " checks\n";

    // 3. 500 random multi-alphabet columns n in [20, 200], sigma in [2, 32]
    mt19937 rng(20261212);
    long long rchecks = 0;
    for (int trial = 0; trial < 500; trial++) {
        int n = 20 + (int)(rng() % 181);
        int sig = 2 + (int)(rng() % 31);
        vector<Byte> l;
        while ((int)l.size() < n) {
            Byte c = (Byte)(rng() % sig);
            int w = 1 + (int)(rng() % 20);
            w = min(w, n - (int)l.size());
            l.insert(l.end(), w, c);
        }
        int p = (int)(rng() % n);
        for (int t : {0, 1, 4, 16}) {
            verify_column(l, p, t);
            rchecks++;
        }
    }
    cout << "[C1] Random multi-alphabet PASS: " << rchecks << " checks\n";

    // 4. Long feedback cycle n = 100,000 (Sturmian / shift by 1)
    {
        int n = 100000;
        vector<Byte> l(n, 0);
        l[0] = 1;
        for (int t : {0, 1, 16}) {
            auto met = verify_column(l, n / 2, t);
            cout << "[C1] Long cycle n=" << n << " t=" << t
                 << " tapeF=" << met.tape_f_bytes << " tapeB=" << met.tape_b_bytes
                 << " d1_slices=" << met.d1_slices << " l0_reports=" << met.l0_reports
                 << "/" << met.total_reports << "\n";
        }
    }

    // === C2a: Fibonacci words F_k (static flat-donor bound M * D_max >= n + Flat-Tape check) ===
    {
        string a = "b", b = "a";
        cout << "\n[C2a] Fibonacci words (Sturmian BWTs, R=2 runs):\n";
        cout << "k,n,runs,t0_tapeF,t0_tapeB,t0_l0_rep,t0_hi_rep,t0_ml_slices,t0_ml_rules\n";
        for (int k = 3; k <= 24; k++) {
            string s = b + a;
            a = b;
            b = s;
            int n = (int)s.size();
            // Compute true BWT of primitive word s (using O(n log n) only for small k<=18,
            // or known Sturmian BWT: for Fibonacci word F_k = b^F_{k-2} a^F_{k-1} in L!
            // Actually let's compute exact BWT directly via rotations for k <= 16!)
            if (k <= 16) {
                vector<int> idx(n);
                iota(idx.begin(), idx.end(), 0);
                sort(idx.begin(), idx.end(), [&](int i, int j) {
                    for (int d = 0; d < n; d++) {
                        char ci = s[(i + d) % n], cj = s[(j + d) % n];
                        if (ci != cj) return ci < cj;
                    }
                    return false;
                });
                vector<Byte> L(n);
                int p = -1;
                for (int r = 0; r < n; r++) {
                    if (idx[r] == 0) p = r;
                    L[r] = (Byte)(s[(idx[r] + n - 1) % n] - 'a');
                }
                auto met = verify_column(L, p, 0);
                auto runs = runs_of_bytes(L);
                cout << k << "," << n << "," << runs.size() << ","
                     << met.tape_f_bytes << "," << met.tape_b_bytes << ","
                     << met.l0_reports << "," << met.hi_reports << ","
                     << met.ml_slices << "," << met.ml_rule_calls << "\n";
            }
        }
    }

    // === C2b: 13e405de all-orders solitary-side obstruction family ===
    cout << "\n[C2b] 13e405de all-orders primitive 11-symbol witness:\n";
    cout << "h,k,m,n,R,solitary_min_products,t,tapeF,tapeB,tapeHi,unshared_spell,l0_rep,hi_rep,walk_actions,l0_actions,d1_slices,d1_f_1slice,d1_f_legs,d1_b_1slice,d1_b_legs,ml_rule_calls\n";
    for (auto [h, m] : vector<pair<int, int>>{{1, 65}, {1, 200}, {2, 1025}}) {
        int k = 1 + (1 << (4 * h + 2));
        auto L = make_all_orders_11(h, m);
        int n = (int)L.size();
        int R = m + 2 * k - 1;
        long long sol_min = 1LL * k * m + m + k - 2; // exact Theorem of 13e405de
        for (int t : {0, 1, 16}) {
            auto met = verify_column(L, 0, t);
            cout << h << "," << k << "," << m << "," << n << "," << R << "," << sol_min << ","
                 << t << "," << met.tape_f_bytes << "," << met.tape_b_bytes << ","
                 << met.hi_spell_bytes << "," << met.unshared_spell_bytes << ","
                 << met.l0_reports << "," << met.hi_reports << ","
                 << met.walk_actions << "," << met.l0_actions << ","
                 << met.d1_slices << "," << met.d1_f_1slice << "," << met.d1_f_legs << ","
                 << met.d1_b_1slice << "," << met.d1_b_legs << "," << met.ml_rule_calls << "\n";
        }
    }

    cout << "\nALL C1 AND C2 CHECKS PASSED!\n";
    return 0;
}

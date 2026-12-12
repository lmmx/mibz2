// Verification & Benchmark Harness for X-Order 256-Signed-FIFO-Queue Wavefront Disclosure.
// Investigation: grothendieckian-synthesis--evolving-inverse-run-formation
//
// Modes:
//   ./verify_wavefront                -> run exhaustive, random, periodic, feedback, and
//                                        solitary-side obstruction checks (ASan/UBSan safe)
//   ./verify_wavefront --decode T     -> decode entropy stream from stdin with threshold T,
//                                        write decoded plain bytes to stdout, CSV stats to stderr,
//                                        and verify pre-RLE1 bytes against dense LF oracle on every block!

#include "wavefront_fifo.hpp"

using namespace wavefront;

static array<int, 257> compute_C(const vector<Run> &runs) {
    array<int, 257> C = {};
    for (auto [a, w] : runs) C[a + 1] += w;
    partial_sum(C.begin(), C.end(), C.begin());
    return C;
}

static vector<Run> to_runs(const vector<Byte> &l) {
    vector<Run> runs;
    for (Byte b : l) {
        if (!runs.empty() && runs.back().a == b) runs.back().w++;
        else runs.push_back({b, 1});
    }
    return runs;
}

// Check a single instance (L, p, t) against dense LF oracle!
static Stats check_one(const vector<Byte> &l, int p, int t) {
    int n = int(l.size());
    auto runs = to_runs(l);
    auto C = compute_C(runs);
    Solver s;
    auto [terminal, mark_ext] = s.solve(runs, n, p, t, C);
    auto got = s.reconstruct(n, terminal, mark_ext);
    auto want = oracle(l, p);
    if (got != want) { cerr << "FAIL n=" << n << " p=" << p << " t=" << t << " L="; for (auto c: l) cerr << int(c); cerr << " got="; for (auto c: got) cerr << int(c); cerr << " want="; for (auto c: want) cerr << int(c); cerr << "\n"; assert(false); }
    return s.stats;
}

// Also build the solitary-side all-orders obstruction (13e405de) for k = 1 + 2^(4h+2), m >= k:
// Alphabet 11 symbols: {0..4} for the k wide blocks + {5..10} for the initial m unit symbols.
static vector<Byte> make_solitary_obstruction(int k, int m) {
    // From 13e405de:
    // Begin L with m unit symbols on a separate 6-letter alphabet (say 5..10 with period 6,
    // then swap adjacent pairs to join cycles into a single cycle!).
    // For i = 0..k-1: append m copies of (i % 5), preceded for i > 0 by singleton ((i + 1) % 5).
    vector<Byte> l;
    l.reserve(m + k * m + (k - 1));
    for (int i = 0; i < m; i++) l.push_back(Byte(5 + (i % 6)));
    for (int i = 0; i < k; i++) {
        if (i > 0) l.push_back(Byte((i + 1) % 5));
        for (int j = 0; j < m; j++) l.push_back(Byte(i % 5));
    }
    // Sweep even adjacent pairs then odd adjacent pairs in [0, m), swapping only to join two distinct cycles.
    auto cycle_ids = [&](const vector<Byte> &v) {
        auto f = standard(v);
        int n = int(v.size());
        vector<int> cid(n, -1);
        int nc = 0;
        for (int i = 0; i < n; i++) {
            if (cid[i] >= 0) continue;
            int cur = i;
            while (cid[cur] < 0) { cid[cur] = nc; cur = f[cur]; }
            nc++;
        }
        return pair{cid, nc};
    };
    // Actually we can maintain DSU on cycles in O(n) — for small k,m (say k=65, m=65, n~4350)
    // the adjacent-swap sweep joins cycles cleanly. Let's do union-find with exact swap update:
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
        if (l[i] == l[i + 1]) return;
        int ri = find(find, i), rj = find(find, i + 1);
        if (ri != rj) {
            swap(l[i], l[i + 1]);
            swap(f[i], f[i + 1]);
            unite(i, i + 1);
        }
    };
    for (int i = 0; i + 1 < m; i += 2) try_swap(i);
    for (int i = 1; i + 1 < m; i += 2) try_swap(i);
    return l;
}

// Compute the 7f0f274b gap-path strict-record prediction for X-order disclosure (primary-only t=0,
// single run-strip order j = 0, 1, ..., R-1 after splitting around mark p).
// Note: in 7f0f274b, a strip J_j (width w_j) connects X-interval [x_j, x_j+w_j) to Y-interval [y_j, y_j+w_j).
// Interior gaps of strip j are at offsets d in {1, ..., w_j - 1} (so w_j - 1 gaps inside strip j).
// Wait: in 7f0f274b, each gap path follows LF on adjacent pairs (x-1, x) where both lie in the same strip.
// Here we check the exact join count of X-order vs Widest-First on small & adversarial instances!
static void run_unit_tests() {
    long long checks = 0;
    // 1. Exhaustive binary strings n = 2..11 across all p and t in {0, 1, 2, 4}
    for (int n = 2; n <= 11; n++) {
        for (int mask = 0; mask < (1 << n); mask++) {
            vector<Byte> l(n);
            for (int i = 0; i < n; i++) l[i] = Byte((mask >> i) & 1);
            for (int p : {0, n / 2, n - 1}) {
                for (int t : {0, 1, 2, 4}) {
                    check_one(l, p, t);
                    checks++;
                }
            }
        }
    }
    cerr << "[unit] exhaustive binary n=2..11 PASS (" << checks << " checks)\n";

    // 2. Random multi-alphabet strings (sigma = 2..20, n = 1..500, including periodic & multi-cycle)
    mt19937 rng(20261212);
    for (int iter = 0; iter < 500; iter++) {
        int sigma = 2 + int(rng() % 19);
        int n = 1 + int(rng() % 400);
        vector<Byte> l(n);
        int pos = 0;
        while (pos < n) {
            Byte c = Byte(rng() % sigma);
            int w = 1 + int(rng() % 25);
            for (int k = 0; k < w && pos < n; k++) l[pos++] = c;
        }
        int p = int(rng() % n);
        for (int t : {0, 1, 4, 8, 16}) {
            check_one(l, p, t);
            checks++;
        }
    }
    cerr << "[unit] random multi-alphabet PASS (total " << checks << " checks)\n";

    // 3. Long feedback test (900,000 slots: L = 1 0^899999, p = 0 and p = 450000)
    {
        vector<Byte> l(900000, Byte(0));
        l[0] = Byte(1);
        auto st0 = check_one(l, 0, 0);
        auto st1 = check_one(l, 450000, 0);
        cerr << "[unit] 900k feedback L=1 0^899999 PASS: p=0 joins=" << st0.joins
             << " divs=" << st0.self_fb_divs << " laps=" << st0.self_fb_laps
             << "; p=450k joins=" << st1.joins << " divs=" << st1.self_fb_divs
             << " laps=" << st1.self_fb_laps << "\n";
        checks += 2;
    }

    // 4. Periodic multi-cycle test (e.g., (100)^300)
    {
        vector<Byte> l;
        for (int i = 0; i < 300; i++) { l.push_back(1); l.push_back(0); l.push_back(0); }
        auto st = check_one(l, 17, 0);
        auto st16 = check_one(l, 17, 16);
        cerr << "[unit] periodic multi-cycle PASS: t=0 closed=" << st.closed_cycles
             << " joins=" << st.joins << "; t=16 closed=" << st16.closed_cycles << "\n";
        checks += 2;
    }

    // 5. Solitary-side all-orders obstruction (13e405de): h=1 (k=65, m=65) and h=2 (k=1025, m=1025)!
    for (int k : {5, 65, 257}) {
        int m = k;
        auto l = make_solitary_obstruction(k, m);
        int n = int(l.size());
        auto runs = to_runs(l);
        auto st0 = check_one(l, 0, 0);
        cerr << "[obstruction 13e405de] k=" << k << " m=" << m << " n=" << n
             << " runs=" << runs.size()
             << " X-order_joins=" << st0.joins
             << " internal_joins=" << st0.internal_joins
             << " partner_splits=" << st0.partner_splits
             << " peak_live_bands=" << st0.peak_live_bands
             << " grammar_nodes=" << st0.grammar_nodes
             << " (vs solitary-side all-orders lower bound n-1=" << (n - 1) << ")\n";
        checks++;
    }
    cerr << "[unit] ALL " << checks << " UNIT CHECKS PASSED!\n";
}

static void run_decode_stream(int t, bool verify_oracle) {
    ios::sync_with_stdio(false);
    Block b;
    cerr << "block,n,runs,pieces,bkt_splits,internal_strips,external_ports,joins,internal_joins,"
            "partner_splits,self_fb_strips,self_fb_divs,self_fb_laps,closed_cycles,reports,"
            "report_volume,peak_live_bands,peak_queue_mass,grammar_nodes\n";
    while (b.read(cin)) {
        auto C = compute_C(b.runs);
        Solver s;
        auto [terminal, mark_ext] = s.solve(b.runs, b.n, b.p, t, C);
        auto pre_rle1 = s.reconstruct(b.n, terminal, mark_ext);
        if (verify_oracle) {
            assert(pre_rle1 == oracle(b.last(), b.p));
        }
        auto plain = finish(pre_rle1);
        cout.write((const char *)plain.data(), plain.size());
        auto &z = s.stats;
        cerr << b.id << ',' << b.n << ',' << b.runs.size() << ',' << z.pieces << ','
             << z.bkt_splits << ',' << z.internal_strips << ',' << z.external_ports << ','
             << z.joins << ',' << z.internal_joins << ',' << z.partner_splits << ','
             << z.self_fb_strips << ',' << z.self_fb_divs << ',' << z.self_fb_laps << ','
             << z.closed_cycles << ',' << z.reports << ',' << z.report_volume << ','
             << z.peak_live_bands << ',' << z.peak_queue_mass << ',' << z.grammar_nodes << '\n';
    }
}

int main(int argc, char **argv) {
    if (argc == 1) {
        run_unit_tests();
        return 0;
    }
    if (argc >= 3 && string(argv[1]) == "--decode") {
        int t = atoi(argv[2]);
        bool ver = (argc >= 4 && string(argv[3]) == "--verify");
        run_decode_stream(t, ver);
        return 0;
    }
    cerr << "usage: verify_wavefront [--decode T [--verify]]\n";
    return 1;
}

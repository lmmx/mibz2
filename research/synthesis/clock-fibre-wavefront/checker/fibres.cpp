// Fibres of the excursion clock over a range-testable base, enumerated by monotone passes.
// research/synthesis/clock-fibre-wavefront/README.md (frozen protocol, section 3 and 4).
//
// The reference is research/synthesis/interval-cut-position-census/checker/cut_census.cpp,
// included by path and unmodified: from_bytes, induce, retained, bucket_grid, guid_rows.
//
// c++ -O2 -std=c++17 -Wall -Wextra fibres.cpp -o fibres
//   ./fibres selftest                 C1: exhaustive and random small cases, and the Psi counterexample
//   ./fibres census DIR BLOCKS SPLIT  C2 + C3: per block and base, exactness and the fibre census
#define main cut_census_main
#include "../../interval-cut-position-census/checker/cut_census.cpp"
#undef main

namespace fw {

struct Piece { int x, w, origin; };       // rows [x, x+w) carry targets [origin, origin+w)
struct Group { int origin, width, exit, step; };

struct Lines {                            // line accounting at R records per 64-byte line
    int R;
    Count lines = 0, streamed = 0, jumps = 0, guid_streamed = 0, guid_jumps = 0;
    long prev = -2;
    void pass() { prev = -2; }
    void touch(long first, long last, bool guid) {
        for (long lam = first / R; lam <= last / R; ++lam) {
            if (lam == prev) continue;
            ++lines;
            if (lam == prev + 1) { ++streamed; guid_streamed += guid; }
            else { ++jumps; guid_jumps += guid; }
            prev = lam;
        }
    }
};

struct Result {
    std::vector<Group> groups;            // sorted by origin
    Count W = 0, W_guid = 0, rows = 0, S = 0, passes = 0, subpieces = 0;
    Lines l8{8}, l4{4};
};

// run_of[x]: index of the maximal run containing x.
Ints run_index(const Column &C) {
    const int n = int(C.sym.size());
    Ints r(n);
    int k = -1;
    for (int x = 0; x < n; ++x) { if (x == 0 || C.sym[x] != C.sym[x - 1]) ++k; r[x] = k; }
    return r;
}

// The bundle wavefront of section 3. Throws if a floor is not strictly increasing.
Result wavefront(const Column &C, const Ints &run_of, int l, int h, const std::vector<char> *guid = nullptr) {
    const int alpha = C.alpha;
    Result out;
    Ints first(alpha, -1), stop(alpha, -1);
    for (int i = l; i < h; ++i) {
        int c = C.sym[i];
        if (first[c] < 0) first[c] = C.lf[i];
        require(stop[c] < 0 || C.lf[i] == stop[c], "LF not stable on I");
        stop[c] = C.lf[i] + 1;
    }
    std::vector<Piece> floor, next;
    std::vector<std::vector<Piece>> out_c(alpha);
    // Cut a sorted list at l and h: inside pieces exit at `step`, outside pieces go to `dst`.
    auto cut = [&](const Piece &p, int step, std::vector<Piece> &dst) {
        int x = p.x, w = p.w, o = p.origin;
        while (w > 0) {
            int bound = x < l ? l : (x < h ? h : x + w);
            int take = std::min(w, bound - x);
            if (l <= x && x < h) out.groups.push_back({o, take, x, step});
            else dst.push_back({x, take, o});
            x += take; o += take; w -= take;
        }
    };
    for (int c = 0; c < alpha; ++c)
        if (first[c] >= 0) cut({first[c], stop[c] - first[c], first[c]}, 0, floor);
    for (int step = 0; !floor.empty(); ++step) {
        out.passes = step + 1;
        out.l8.pass();
        out.l4.pass();
        long last_end = -1;
        for (const Piece &p : floor) {
            require(p.x > last_end, "floor not strictly increasing");
            last_end = p.x + p.w - 1;
            bool g = guid && (*guid)[p.x];
            ++out.W;
            out.W_guid += g;
            out.rows += p.w;
            out.l8.touch(run_of[p.x], run_of[p.x + p.w - 1], g);
            out.l4.touch(run_of[p.x], run_of[p.x + p.w - 1], g);
            int x = p.x, w = p.w, o = p.origin;
            while (w > 0) {                       // split at run boundaries
                int take = std::min(w, C.run_end[x] - x);
                out_c[C.sym[x]].push_back({C.lf[x], take, o});
                ++out.subpieces;
                x += take; o += take; w -= take;
            }
        }
        next.clear();
        for (int c = 0; c < alpha; ++c) {         // stable partition by letter, buckets in order
            for (const Piece &p : out_c[c]) cut(p, step + 1, next);
            out_c[c].clear();
        }
        std::swap(floor, next);
    }
    std::sort(out.groups.begin(), out.groups.end(),
              [](const Group &a, const Group &b) { return a.origin < b.origin; });
    for (const Group &g : out.groups) out.S += g.step;
    return out;
}

// Compare the wavefront's groups with induce()'s residual (token column and residual LF on I).
Count compare(const Column &C, int l, int h, const Result &r, const Induced &ref, std::string *why) {
    Count bad = 0;
    auto fail = [&](const char *m) { if (why && why->empty()) *why = m; ++bad; };
    if (Count(r.groups.size()) != ref.groups) fail("group count");
    if (r.S != ref.strip_visits) fail("strip visits");
    if (bad) return bad;
    // Groups sorted by origin tile the targets of I without gaps or overlaps.
    for (size_t k = 1; k < r.groups.size(); ++k)
        if (r.groups[k - 1].origin + r.groups[k - 1].width > r.groups[k].origin) fail("overlap");
    const Ints &tok = ref.residual.sym, &lfD = ref.residual.lf;
    for (int i = l; i < h; ++i) {
        int t = C.lf[i];
        auto it = std::upper_bound(r.groups.begin(), r.groups.end(), t,
                                   [](int v, const Group &g) { return v < g.origin; });
        if (it == r.groups.begin()) { fail("target before groups"); continue; }
        --it;
        if (t >= it->origin + it->width) { fail("target outside groups"); continue; }
        int k = int(it - r.groups.begin());
        if (tok[i - l] != k) fail("token");
        if (lfD[i - l] != it->exit + (t - it->origin) - l) fail("residual LF");
    }
    return bad;
}

Column column_of(const Ints &s, int alpha, int mark) {
    std::vector<unsigned char> L(s.begin(), s.end());
    Column C = from_bytes(L, mark);
    C.alpha = alpha;
    return C;
}

// Psi of a sorted row set, concatenated by bucket: sorted? Counts the sets where it is not.
Count psi_unsorted(const Column &C, Count &sets) {
    const int n = int(C.sym.size());
    Ints psi(n), F(n);
    for (int r = 0; r < n; ++r) { psi[C.lf[r]] = r; F[C.lf[r]] = C.sym[r]; }
    Count bad = 0;
    for (int mask = 1; mask < (1 << n); ++mask) {
        ++sets;
        int prev = -1;
        bool ok = true;
        for (int s = 0; s < n && ok; ++s)                 // s ascending = bucket order
            if (mask >> s & 1) { ok = psi[s] > prev; prev = psi[s]; }
        bad += !ok;
    }
    return bad;
}

int selftest() {
    Count cases = 0, bad = 0, w_over_s = 0, psi_sets = 0, psi_bad = 0, columns = 0;
    std::string example;
    auto one = [&](const Ints &s, int alpha, int l, int h) {
        Column C = column_of(s, alpha, l);  // mark inside I, so induce is valid
        Ints run_of = run_index(C);
        Induced ref = induce(C, l, h, true);
        require(ref.valid, "selftest: invalid reference");
        Result r = wavefront(C, run_of, l, h);
        std::string why;
        Count b = compare(C, l, h, r, ref, &why);
        if (b && example.empty()) {
            example = why + " on";
            for (int v : s) example += ' ' + std::to_string(v);
            example += " I=[" + std::to_string(l) + "," + std::to_string(h) + ")";
        }
        bad += b != 0;
        w_over_s += r.W > r.S;
        ++cases;
    };
    for (int alpha : {2, 3}) {
        int top = alpha == 2 ? 10 : 7;
        for (int n = 1; n <= top; ++n) {
            Count total = 1;
            for (int k = 0; k < n; ++k) total *= alpha;
            for (Count code = 0; code < total; ++code) {
                Ints s(n);
                Count v = code;
                for (int k = 0; k < n; ++k) { s[k] = int(v % alpha); v /= alpha; }
                ++columns;
                for (int l = 0; l < n; ++l)
                    for (int h = l + 1; h <= n; ++h) one(s, alpha, l, h);
                if (n <= 8) {
                    Column C = column_of(s, alpha, 0);
                    psi_bad += psi_unsorted(C, psi_sets);
                }
            }
        }
    }
    std::mt19937 rng(20261208);
    Count random_cases = 0;
    for (int t = 0; t < 2000; ++t) {
        int alpha = 2 + int(rng() % 19), n = 2 + int(rng() % 3999);
        Ints s;
        while (int(s.size()) < n) {
            int c = int(rng() % alpha), len = 1 + int(rng() % (1 + int(rng() % 24)));
            for (int k = 0; k < len && int(s.size()) < n; ++k) s.push_back(c);
        }
        for (int k = 0; k < 4; ++k) {
            int a = int(rng() % n), b = int(rng() % n);
            if (a > b) std::swap(a, b);
            one(s, alpha, a, b + 1);
            ++random_cases;
        }
    }
    std::cout << "C1 columns " << columns << " cases " << cases << " (random " << random_cases << ")"
              << " mismatching cases " << bad << " W>S cases " << w_over_s << '\n';
    if (!example.empty()) std::cout << "C1 first mismatch: " << example << '\n';
    std::cout << "Psi: sorted sets " << psi_sets << " whose bucket-concatenated Psi image is not sorted "
              << psi_bad << '\n';
    // An explicit counterexample: L = "ba" (rows 0,1). Bucket a = row 0, bucket b = row 1.
    {
        Column C = column_of({1, 0}, 2, 0);
        Ints psi(2);
        for (int r = 0; r < 2; ++r) psi[C.lf[r]] = r;
        std::cout << "Psi example L=ba: Psi(0)=" << psi[0] << " Psi(1)=" << psi[1]
                  << (psi[0] > psi[1] ? " (decreasing: not sorted)" : "") << '\n';
    }
    return bad == 0 && w_over_s == 0 && psi_bad > 0 ? 0 : 1;
}

void census(const std::string &dir, int blocks, const std::string &split) {
    std::cout << "split\tblock\tbase\tl\th\tn\tvalid\tmismatch\tV0\tV\tDelta\tS\tgroups\tW\tW_guid\trows"
                 "\tsubpieces\tpasses\tlines8\tstreamed8\tjumps8\tguid_jumps8\tlines4\tstreamed4\tjumps4\tguid_jumps4\n";
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        const int n = int(L.size());
        Ints run_of = run_index(C);
        auto guid = guid_rows(L, C);
        const Count V0 = retained(C.sym, C.mark);
        auto gf = bucket_grid(L);
        int ql = 0;
        for (int c = 0; c < '"'; ++c) ql += int(std::count(L.begin(), L.end(), (unsigned char)c));
        int qh = ql + int(std::count(L.begin(), L.end(), (unsigned char)'"'));
        struct Base { const char *name; int l, h; } bases[] = {{"B1:GF:1:4", gf[1], gf[4]}, {"B2:quote", ql, qh}};
        for (auto b : bases) {
            std::cout << split << '\t' << id << '\t' << b.name << '\t' << b.l << '\t' << b.h << '\t' << n;
            if (b.l >= b.h) { std::cout << "\t0\n"; continue; }
            Induced ref = induce(C, b.l, b.h, true);
            if (!ref.valid) { std::cout << "\t0\n"; continue; }
            Result r = wavefront(C, run_of, b.l, b.h, &guid);
            std::string why;
            Count bad = compare(C, b.l, b.h, r, ref, &why);
            if (bad) std::cerr << split << '#' << id << ' ' << b.name << " mismatch: " << why << '\n';
            std::cout << "\t1\t" << bad << '\t' << V0 << '\t' << ref.retained_rows << '\t' << V0 - ref.retained_rows
                      << '\t' << ref.strip_visits << '\t' << ref.groups << '\t' << r.W << '\t' << r.W_guid << '\t'
                      << r.rows << '\t' << r.subpieces << '\t' << r.passes << '\t' << r.l8.lines << '\t'
                      << r.l8.streamed << '\t' << r.l8.jumps << '\t' << r.l8.guid_jumps << '\t' << r.l4.lines
                      << '\t' << r.l4.streamed << '\t' << r.l4.jumps << '\t' << r.l4.guid_jumps << '\n';
        }
        std::cout.flush();
    }
}

}  // namespace fw

int main(int argc, char **argv) try {
    std::string mode = argc > 1 ? argv[1] : "";
    if (mode == "selftest") return fw::selftest();
    if (mode == "census" && argc == 5) { fw::census(argv[2], std::stoi(argv[3]), argv[4]); return 0; }
    std::cerr << "usage: fibres selftest | census DIR BLOCKS SPLIT\n";
    return 2;
} catch (const std::exception &e) {
    std::cerr << e.what() << '\n';
    return 1;
}

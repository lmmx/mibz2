// Level-one builder censuses (research/synthesis/level-one-builder-censuses/README.md, frozen
// registration sections 2 to 4). Untimed.
//
// C1 (P1): per floor of the fixed:GF:1:4 clock-fibre wavefront, value changes inside the
//          stable partition's buckets (sum g_i) against changes at bucket boundaries, for three
//          finite RLE1 evaluations of a piece's history (full tag, head part, tail part).
// C2 (P2): per exit group, the depth at which the RLE1 exit selectors synchronise under
//          prepending; per piece visit, whether the two-bit selector payload is still live.
//
// The reference is research/synthesis/interval-cut-position-census/checker/cut_census.cpp,
// included by path and unmodified (from_bytes, induce, bucket_grid, read_L). The wavefront is
// clock-fibre-wavefront/checker/fibres.cpp's, re-implemented here with a history tree.
//
// c++ -O2 -std=c++17 -Wall -Wextra censuses.cpp -o censuses
//   ./censuses selftest
//   ./censuses census DIR BLOCKS SPLIT FLOORS_TSV   per-block rows on stdout, per-floor rows to FLOORS_TSV
#define main cut_census_main
#include "../../interval-cut-position-census/checker/cut_census.cpp"
#undef main

namespace lc {

// ---------------------------------------------------------------- RLE1 histories

// One node of the history tree: the history of its parent with `letter` prepended.
// Exit phases e[j]: phase after reading the whole history in entering case j (#2774's five
// cases relative to the head byte); phase 0 is idle (after a count byte).
struct Node {
    int parent = -1, len = 0;
    unsigned char letter = 0, head = 0, tail = 0;
    int m = 0;              // head-run length
    int k = 0;              // runs in the history
    int internal = 0;       // internal runs (k - 2 once broken)
    bool synced = false;
    int depth = 0;          // internal runs up to and including the synchronising run
    int sync_len = 0;       // history length when it synchronised
    std::array<unsigned char, 5> e{};
};

Node root(unsigned char c) {
    Node n;
    n.len = 1; n.letter = n.head = n.tail = c; n.m = 1; n.k = 1;
    n.e = {1, 2, 3, 4, 0};
    return n;
}

// Prepend c to p (the selector law of 13:45Z, in its incremental form).
Node prepend(const Node &p, int pid, unsigned char c) {
    Node q = p;
    q.parent = pid; q.len = p.len + 1; q.letter = c;
    if (c == p.head) {
        q.m = p.m + 1;
        for (int j = 0; j < 4; ++j) q.e[j] = p.e[j + 1];
        q.e[4] = p.e[0];
    } else {
        q.head = c; q.m = 1; q.k = p.k + 1;
        if (p.k >= 2) {                         // p's head run becomes internal
            q.internal = p.internal + 1;
            int r = p.m % 5;
            if (!p.synced && r >= 1 && r <= 3) { q.synced = true; q.depth = q.internal; q.sync_len = q.len; }
        }
        for (int j = 0; j < 5; ++j) q.e[j] = j == 3 ? p.e[4] : p.e[0];
    }
    return q;
}

// Direct five-case simulation (the 13:45Z checker's `run`, phases only).
std::array<unsigned char, 5> direct(const std::vector<unsigned char> &w) {
    std::array<unsigned char, 5> out{};
    for (int j = 0; j < 5; ++j) {
        int b = j == 0 ? -1 : w[0], ph = j;
        for (unsigned char x : w) {
            if (ph == 4) ph = 0;
            else if (ph > 0 && x == b) ++ph;
            else { b = x; ph = 1; }
        }
        out[j] = (unsigned char)ph;
    }
    return out;
}

std::uint64_t pack_exits(const std::array<unsigned char, 5> &e) {
    std::uint64_t v = 0;
    for (int j = 0; j < 5; ++j) v = v * 5 + e[j];
    return v;
}
std::uint64_t phi_head(const Node &n) { return std::uint64_t(n.head) * 5 + std::uint64_t(n.m % 5); }
std::uint64_t phi_tail(const Node &n) { return std::uint64_t(n.tail) * 3125 + pack_exits(n.e); }
std::uint64_t phi_full(const Node &n) { return phi_head(n) * 256 * 3125 + phi_tail(n); }

std::vector<unsigned char> history(const std::vector<Node> &T, int id) {
    std::vector<unsigned char> w;
    for (int x = id; x >= 0; x = T[x].parent) w.push_back(T[x].letter);
    return w;                                   // head first: text order
}
// Internal run lengths, from the tail towards the head.
Ints internal_runs(const std::vector<unsigned char> &w) {
    Ints runs;
    for (size_t i = 0; i < w.size();) {
        size_t e = i + 1;
        while (e < w.size() && w[e] == w[i]) ++e;
        runs.push_back(int(e - i));
        i = e;
    }
    Ints in;
    for (int r = int(runs.size()) - 2; r >= 1; --r) in.push_back(runs[r]);
    return in;
}

// ---------------------------------------------------------------- wavefront with buckets

struct Piece { int x, w, origin, node, bucket; };
struct Group { int origin, width, exit, step, node; };

enum Phi { FULL, HEAD, TAIL, NPHI };
struct FloorRow { int step, pieces, m; Count g[NPHI], b[NPHI], u[NPHI]; Count live, synced, single; };

// Value-matching bound on removable boundary changes for any whole-bucket order (precedence
// constraints ignored): a boundary can be equal-valued only if one bucket's last value equals
// another's first value, and each bucket ends and starts once. Exploratory addition, made after
// the registration once B_can was seen to be unattainable for evaluations that fix the head byte.
Count matching_bound(const std::vector<std::pair<std::uint64_t, std::uint64_t>> &ends) {
    // Per value: buckets ending with it (a), starting with it (b); a bucket cannot follow itself,
    // so a value met only by one bucket's own two ends contributes nothing; otherwise min(a, b)
    // (complete bipartite graph minus at most a matching of self-pairs).
    struct Tally { Count a = 0, b = 0; int only = -1; bool mixed = false; };
    std::map<std::uint64_t, Tally> c;
    auto see = [](Tally &t, int i) { if (t.only < 0 && !t.mixed) t.only = i; else if (t.only != i) t.mixed = true; };
    for (int i = 0; i < int(ends.size()); ++i) {
        Tally &x = c[ends[i].second]; ++x.a; see(x, i);
        Tally &y = c[ends[i].first]; ++y.b; see(y, i);
    }
    Count u = 0;
    for (auto &kv : c) {
        const Tally &t = kv.second;
        if (t.a == 1 && t.b == 1 && !t.mixed) continue;
        u += std::min(t.a, t.b);
    }
    return std::min<Count>(u, Count(ends.size()) - 1);
}


struct Result {
    std::vector<Group> groups;
    std::vector<Node> tree;
    std::vector<FloorRow> floors;
    Count W = 0, S = 0;
};

Result wavefront(const Column &C, int l, int h) {
    Result out;
    auto &T = out.tree;
    Ints first(C.alpha, -1), stop(C.alpha, -1);
    for (int i = l; i < h; ++i) {
        int c = C.sym[i];
        if (first[c] < 0) first[c] = C.lf[i];
        require(stop[c] < 0 || C.lf[i] == stop[c], "LF not stable on I");
        stop[c] = C.lf[i] + 1;
    }
    std::vector<Piece> floor, next;
    std::vector<std::vector<Piece>> out_c(C.alpha);
    auto cut = [&](const Piece &p, int step, std::vector<Piece> &dst) {
        int x = p.x, w = p.w, o = p.origin;
        while (w > 0) {
            int bound = x < l ? l : (x < h ? h : x + w);
            int take = std::min(w, bound - x);
            if (l <= x && x < h) out.groups.push_back({o, take, x, step, p.node});
            else dst.push_back({x, take, o, p.node, p.bucket});
            x += take; o += take; w -= take;
        }
    };
    for (int c = 0; c < C.alpha; ++c)
        if (first[c] >= 0) {
            T.push_back(root((unsigned char)c));
            cut({first[c], stop[c] - first[c], first[c], int(T.size()) - 1, c}, 0, floor);
        }
    for (int step = 0; !floor.empty(); ++step) {
        FloorRow fr{};
        fr.step = step; fr.pieces = int(floor.size()); fr.m = 1;
        long last_end = -1;
        std::vector<std::pair<std::uint64_t, std::uint64_t>> ends[NPHI];
        for (size_t k = 0; k < floor.size(); ++k) {
            const Piece &p = floor[k];
            require(p.x > last_end, "floor not strictly increasing");
            last_end = p.x + p.w - 1;
            const Node &n = T[p.node];
            fr.single += n.k == 1;
            fr.synced += n.synced;
            fr.live += n.k >= 2 && !n.synced;
            std::uint64_t vb[NPHI] = {phi_full(n), phi_head(n), phi_tail(n)};
            bool starts = k == 0 || floor[k - 1].bucket != p.bucket;
            for (int f = 0; f < NPHI; ++f) {
                if (starts) ends[f].push_back({vb[f], vb[f]});
                else ends[f].back().second = vb[f];
            }
            if (k > 0) {
                const Piece &q = floor[k - 1];
                const Node &a = T[q.node];
                bool same = q.bucket == p.bucket;
                if (!same) {
                    ++fr.m;
                    require(q.bucket < p.bucket, "buckets not in canonical order");
                }
                std::uint64_t va[NPHI] = {phi_full(a), phi_head(a), phi_tail(a)};
                for (int f = 0; f < NPHI; ++f)
                    if (va[f] != vb[f]) (same ? fr.g[f] : fr.b[f]) += 1;
            }
            ++out.W;
            int x = p.x, w = p.w, o = p.origin;
            while (w > 0) {                           // split at run boundaries, prepend the letter
                int take = std::min(w, C.run_end[x] - x);
                int c = C.sym[x];
                T.push_back(prepend(T[p.node], p.node, (unsigned char)c));
                out_c[c].push_back({C.lf[x], take, o, int(T.size()) - 1, c});
                x += take; o += take; w -= take;
            }
        }
        for (int f = 0; f < NPHI; ++f) fr.u[f] = matching_bound(ends[f]);
        out.floors.push_back(fr);
        next.clear();
        for (int c = 0; c < C.alpha; ++c) {           // stable partition by letter, buckets in order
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

// The clock-fibre gate: groups equal induce()'s residual (fibres.cpp::compare, re-stated).
Count compare(const Column &C, int l, int h, const Result &r, const Induced &ref) {
    Count bad = 0;
    if (Count(r.groups.size()) != ref.groups || r.S != ref.strip_visits) return 1;
    for (size_t k = 1; k < r.groups.size(); ++k)
        bad += r.groups[k - 1].origin + r.groups[k - 1].width > r.groups[k].origin;
    const Ints &tok = ref.residual.sym, &lfD = ref.residual.lf;
    for (int i = l; i < h; ++i) {
        int t = C.lf[i];
        auto it = std::upper_bound(r.groups.begin(), r.groups.end(), t,
                                   [](int v, const Group &g) { return v < g.origin; });
        if (it == r.groups.begin()) { ++bad; continue; }
        --it;
        if (t >= it->origin + it->width) { ++bad; continue; }
        int k = int(it - r.groups.begin());
        bad += tok[i - l] != k;
        bad += lfD[i - l] != it->exit + (t - it->origin) - l;
    }
    return bad;
}

// Tag and selector gate on one group: incremental state against the whole return word.
bool group_ok(const std::vector<Node> &T, const Group &g) {
    const Node &n = T[g.node];
    auto w = history(T, g.node);
    if (int(w.size()) != g.step + 1 || int(w.size()) != n.len) return false;
    if (direct(w) != n.e) return false;
    if (w[0] != n.head || w.back() != n.tail) return false;
    bool all_equal = true;
    for (int j = 1; j < 5; ++j) all_equal &= n.e[j] == n.e[0];
    if (n.k >= 2 && all_equal != n.synced) return false;
    if (n.k == 1 && (n.synced || all_equal)) return false;
    return true;
}

// ---------------------------------------------------------------- self-test

int selftest() {
    Count words = 0, bad_exit = 0, bad_sync = 0, bad_depth = 0, bad_bound = 0;
    auto check = [&](const std::vector<unsigned char> &w) {
        // Build the history by prepending from the tail.
        std::vector<Node> T{root(w.back())};
        for (int i = int(w.size()) - 2; i >= 0; --i) T.push_back(prepend(T.back(), int(T.size()) - 1, w[i]));
        const Node &n = T.back();
        ++words;
        bad_exit += direct(w) != n.e;
        bool all_equal = true;
        for (int j = 1; j < 5; ++j) all_equal &= n.e[j] == n.e[0];
        bad_sync += n.k >= 2 ? all_equal != n.synced : all_equal || n.synced;
        auto in = internal_runs(w);
        int depth = 0;
        for (size_t i = 0; i < in.size(); ++i)
            if (in[i] % 5 >= 1 && in[i] % 5 <= 3) { depth = int(i) + 1; break; }
        bad_depth += depth != (n.synced ? n.depth : 0);
    };
    for (int L = 1; L <= 9; ++L) {
        int total = 1;
        for (int k = 0; k < L; ++k) total *= 3;
        for (int code = 0; code < total; ++code) {
            std::vector<unsigned char> w(L);
            int v = code;
            for (int k = 0; k < L; ++k) { w[k] = (unsigned char)(v % 3); v /= 3; }
            check(w);
        }
    }
    std::mt19937 rng(20261208);
    for (int t = 0; t < 200000; ++t) {
        std::vector<unsigned char> w;
        int n = 1 + int(rng() % 60), a = 1 + int(rng() % 4);
        while (int(w.size()) < n) {
            unsigned char c = (unsigned char)(rng() % a);
            int len = 1 + int(rng() % (1 + rng() % 12));
            for (int k = 0; k < len && int(w.size()) < n; ++k) w.push_back(c);
        }
        check(w);
    }
    // The matching bound is never below the best whole-bucket order (brute force, small floors).
    for (int t = 0; t < 20000; ++t) {
        int m = 1 + int(rng() % 6), vals = 1 + int(rng() % 3);
        std::vector<std::pair<std::uint64_t, std::uint64_t>> ends(m);
        for (auto &e : ends) e = {rng() % vals, rng() % vals};
        Ints perm(m);
        for (int i = 0; i < m; ++i) perm[i] = i;
        Count best = 0;
        do {
            Count s = 0;
            for (int i = 0; i + 1 < m; ++i) s += ends[perm[i]].second == ends[perm[i + 1]].first;
            best = std::max(best, s);
        } while (std::next_permutation(perm.begin(), perm.end()));
        bad_bound += matching_bound(ends) < best;
    }
    std::cout << "selftest words " << words << " exit mismatches " << bad_exit << " sync mismatches "
              << bad_sync << " depth mismatches " << bad_depth << " matching-bound violations " << bad_bound << '\n';
    return bad_exit || bad_sync || bad_depth || bad_bound;
}

// ---------------------------------------------------------------- census

void census(const std::string &dir, int blocks, const std::string &split, const std::string &floors_path) {
    std::ofstream F(floors_path);
    F << "split\tblock\tstep\tpieces\tm\tg_full\tb_full\tu_full\tg_head\tb_head\tu_head\tg_tail\tb_tail\tu_tail"
         "\tsingle\tlive\tsynced\n";
    std::cout << "split\tblock\tn\tvalid\tmismatch\tgroup_bad\tgroups\trows\tW\tfloors"
                 "\tg_full\tb_full\tu_full\tg_head\tb_head\tu_head\tg_tail\tb_tail\tu_tail\tm_minus_1"
                 "\tvisit_single\tvisit_live\tvisit_synced"
                 "\tgr_single\tgr_noint\tgr_unsync\tgr_d1\tgr_d2\tgr_d3\tgr_d4plus"
                 "\trw_single\trw_noint\trw_unsync\trw_d1\trw_d2\trw_d3\trw_d4plus"
                 "\tsync_len_sum\tunsync_internal_hist\n";
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        const int n = int(L.size());
        auto gf = bucket_grid(L);
        int l = gf[1], h = gf[4];
        std::cout << split << '\t' << id << '\t' << n;
        if (l >= h) { std::cout << "\t0\n"; continue; }
        Induced ref = induce(C, l, h, true);
        if (!ref.valid) { std::cout << "\t0\n"; continue; }
        Result r = wavefront(C, l, h);
        Count bad = compare(C, l, h, r, ref), group_bad = 0;
        Count gr[7] = {}, rw[7] = {}, rows = 0, sync_len_sum = 0;
        std::map<int, Count> unsync_hist;   // internal run lengths of unsynchronised lineages
        for (const Group &g : r.groups) {
            group_bad += !group_ok(r.tree, g);
            const Node &nd = r.tree[g.node];
            int cat = nd.k == 1 ? 0 : nd.k == 2 ? 1 : !nd.synced ? 2 : 2 + std::min(nd.depth, 4);
            ++gr[cat]; rw[cat] += g.width; rows += g.width;
            if (nd.synced) sync_len_sum += nd.sync_len;
            if (cat == 2) for (int x : internal_runs(history(r.tree, g.node))) ++unsync_hist[x];
        }
        Count tot[9] = {}, m1 = 0, vs = 0, vl = 0, vy = 0;
        for (const FloorRow &fr : r.floors) {
            F << split << '\t' << id << '\t' << fr.step << '\t' << fr.pieces << '\t' << fr.m;
            for (int f = 0; f < NPHI; ++f) {
                F << '\t' << fr.g[f] << '\t' << fr.b[f] << '\t' << fr.u[f];
                tot[3 * f] += fr.g[f]; tot[3 * f + 1] += fr.b[f]; tot[3 * f + 2] += fr.u[f];
            }
            F << '\t' << fr.single << '\t' << fr.live << '\t' << fr.synced << '\n';
            m1 += fr.m - 1; vs += fr.single; vl += fr.live; vy += fr.synced;
        }
        std::cout << "\t1\t" << bad << '\t' << group_bad << '\t' << r.groups.size() << '\t' << rows << '\t'
                  << r.W << '\t' << r.floors.size();
        for (Count t : tot) std::cout << '\t' << t;
        std::cout << '\t' << m1 << '\t' << vs << '\t' << vl << '\t' << vy;
        for (Count g : gr) std::cout << '\t' << g;
        for (Count g : rw) std::cout << '\t' << g;
        std::cout << '\t' << sync_len_sum << '\t';
        bool firstk = true;
        for (auto &kv : unsync_hist) { std::cout << (firstk ? "" : ",") << kv.first << ':' << kv.second; firstk = false; }
        std::cout << '\n';
        std::cout.flush();
    }
}

}  // namespace lc

int main(int argc, char **argv) try {
    std::string mode = argc > 1 ? argv[1] : "";
    if (mode == "selftest") return lc::selftest();
    if (mode == "census" && argc == 6) { lc::census(argv[2], std::stoi(argv[3]), argv[4], argv[5]); return 0; }
    std::cerr << "usage: censuses selftest | census DIR BLOCKS SPLIT FLOORS_TSV\n";
    return 2;
} catch (const std::exception &e) {
    std::cerr << e.what() << '\n';
    return 1;
}

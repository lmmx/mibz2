// Word-stable first return and the frontier walk of Open's kept set.
// research/synthesis/residual-frontier-evaluation/README.md (frozen protocol, sections 3 and 4).
//
// The reference is research/synthesis/interval-cut-position-census/checker/cut_census.cpp,
// included by path and unmodified: from_bytes, retained, retained_mask, read_L.
//
// c++ -O2 -std=c++17 -Wall -Wextra frontier.cpp -o frontier
//   ./frontier selftest                 C1: every binary column n <= 10, ternary n <= 7, every row set
//   ./frontier census DIR BLOCKS SPLIT  C2: per block, word stability and the frontier walk census
#define main cut_census_main
#include "../../interval-cut-position-census/checker/cut_census.cpp"
#undef main

#include <list>
#include <unordered_map>

namespace fe {

// First return to a row set: word id, g, word length, for every kept row (others -1).
struct Return {
    Ints wid, g, len;
    std::vector<std::string> words;   // by id
};

Return first_return(const Column &C, const std::vector<char> &keep) {
    const int n = int(C.sym.size());
    Return R;
    R.wid.assign(n, -1);
    R.g.assign(n, -1);
    R.len.assign(n, 0);
    std::unordered_map<std::string, int> ids;
    std::string w;
    for (int r = 0; r < n; ++r) {
        if (!keep[r]) continue;
        w.clear();
        int x = r;
        do {
            w.push_back(char(C.sym[x]));
            x = C.lf[x];
            require(int(w.size()) <= n, "no return");
        } while (!keep[x]);
        auto it = ids.find(w);
        if (it == ids.end()) {
            it = ids.emplace(w, int(R.words.size())).first;
            R.words.push_back(w);
        }
        R.wid[r] = it->second;
        R.g[r] = x;
        R.len[r] = int(w.size());
    }
    return R;
}

// Descents of g along each word class in row order (Theorem A says zero).
Count stability_violations(const Return &R) {
    std::vector<int> last(R.words.size(), -1);
    Count bad = 0;
    for (size_t r = 0; r < R.wid.size(); ++r) {
        int u = R.wid[r];
        if (u < 0) continue;
        if (last[u] >= 0 && R.g[r] < last[u]) ++bad;
        last[u] = R.g[r];
    }
    return bad;
}

// Rank of each word id by its reversed word, lexicographically (bytes unsigned).
Ints reversed_order(const Return &R) {
    const int W = int(R.words.size());
    std::vector<std::string> rev(W);
    for (int u = 0; u < W; ++u) rev[u] = std::string(R.words[u].rbegin(), R.words[u].rend());
    Ints idx(W);
    for (int u = 0; u < W; ++u) idx[u] = u;
    std::sort(idx.begin(), idx.end(), [&](int a, int b) {
        return std::lexicographical_compare(rev[a].begin(), rev[a].end(), rev[b].begin(), rev[b].end(),
            [](char x, char y) { return (unsigned char)x < (unsigned char)y; });
    });
    Ints ord(W);
    for (int i = 0; i < W; ++i) ord[idx[i]] = i;
    return ord;
}

bool nest(const std::string &a, const std::string &b) {   // one reversed word a proper prefix of the other
    if (a.size() == b.size()) return false;
    const std::string &s = a.size() < b.size() ? a : b, &t = a.size() < b.size() ? b : a;
    return std::equal(s.rbegin(), s.rend(), t.rbegin());
}

// Stable concatenation of a row-sorted X: images in order; returns its descents.
Count stable_concat(const Return &R, const Ints &ord, const Ints &X, Ints &out) {
    Ints tmp(X);
    std::stable_sort(tmp.begin(), tmp.end(), [&](int a, int b) { return ord[R.wid[a]] < ord[R.wid[b]]; });
    out.clear();
    Count d = 0;
    for (int x : tmp) {
        int y = R.g[x];
        if (!out.empty() && y < out.back()) ++d;
        out.push_back(y);
    }
    return d;
}

// ---- C1 -------------------------------------------------------------------------------------
int selftest() {
    Count columns = 0, sets = 0, violations = 0, nonnest_sets = 0, nonnest_descents = 0,
          nest_sets = 0, nest_with_descent = 0;
    auto check_column = [&](const std::vector<unsigned char> &L) {
        Column C = from_bytes(L, 0);
        const int n = int(L.size());
        ++columns;
        for (int mask = 1; mask < (1 << n); ++mask) {
            std::vector<char> keep(n);
            for (int i = 0; i < n; ++i) keep[i] = (mask >> i) & 1;
            Return R = first_return(C, keep);
            ++sets;
            violations += stability_violations(R);
            bool nested = false;
            for (size_t a = 0; a < R.words.size() && !nested; ++a)
                for (size_t b = a + 1; b < R.words.size() && !nested; ++b) nested = nest(R.words[a], R.words[b]);
            Ints X, out, ord = reversed_order(R);
            for (int r = 0; r < n; ++r) if (keep[r]) X.push_back(r);
            Count d = stable_concat(R, ord, X, out);
            if (nested) { ++nest_sets; nest_with_descent += d > 0; }
            else { ++nonnest_sets; nonnest_descents += d; }
        }
    };
    for (int n = 1; n <= 10; ++n)
        for (int v = 0; v < (1 << n); ++v) {
            std::vector<unsigned char> L(n);
            for (int i = 0; i < n; ++i) L[i] = (unsigned char)((v >> i) & 1);
            check_column(L);
        }
    for (int n = 1; n <= 7; ++n) {
        int total = 1;
        for (int i = 0; i < n; ++i) total *= 3;
        for (int v = 0; v < total; ++v) {
            std::vector<unsigned char> L(n);
            for (int i = 0, x = v; i < n; ++i, x /= 3) L[i] = (unsigned char)(x % 3);
            check_column(L);
        }
    }
    std::cout << "columns\t" << columns << "\nrow_sets\t" << sets
              << "\nword_stability_violations\t" << violations
              << "\nnon_nesting_sets\t" << nonnest_sets << "\nnon_nesting_descents\t" << nonnest_descents
              << "\nnesting_sets\t" << nest_sets << "\nnesting_sets_with_descent\t" << nest_with_descent
              << "\nresult\t" << ((violations == 0 && nonnest_descents == 0) ? "PASS" : "FAIL") << "\n";
    return (violations == 0 && nonnest_descents == 0) ? 0 : 1;
}

// ---- C2 -------------------------------------------------------------------------------------
struct LRU {
    size_t cap;
    std::list<long long> order;
    std::unordered_map<long long, std::list<long long>::iterator> where;
    explicit LRU(size_t c) : cap(c) { where.reserve(2 * c); }
    bool touch(long long line) {   // true on a hit
        auto it = where.find(line);
        if (it != where.end()) { order.splice(order.begin(), order, it->second); return true; }
        order.push_front(line);
        where[line] = order.begin();
        if (order.size() > cap) { where.erase(order.back()); order.pop_back(); }
        return false;
    }
};

struct Walk {
    Count A = 0, rounds = 0, processed = 0, read_jumps = 0, read_streamed = 0, read_lines = 0,
          w4k = 0, w32k = 0, ws4k = 0, ws32k = 0, descents = 0, wide_rounds_elems = 0;
};

Walk frontier_walk(const Return &R, const Ints &ord, const std::vector<char> &keep, int c) {
    const int n = int(R.wid.size());
    Ints kappa(n, -1);
    int K = 0;
    for (int r = 0; r < n; ++r) if (keep[r]) kappa[r] = K++;
    std::vector<char> anchor(n, 0);
    Ints lane(n, -1);
    Ints X;
    for (int r = 0; r < n; ++r)
        if (keep[r] && kappa[r] % c == 0) { anchor[r] = 1; X.push_back(r); }
    Walk out;
    out.A = Count(X.size());
    std::vector<long long> offset(X.size(), 0), last_line(X.size(), -2);
    for (size_t a = 0; a < X.size(); ++a) lane[X[a]] = int(a);
    LRU small(4096), large(32768);
    Ints Y;
    while (!X.empty()) {
        ++out.rounds;
        out.processed += Count(X.size());
        if (X.size() > 4096) out.wide_rounds_elems += Count(X.size());
        long prev = -2;
        for (int x : X) {                                  // reads, row order
            long lam = kappa[x] / 8;
            if (lam != prev) {
                ++out.read_lines;
                if (lam == prev + 1) ++out.read_streamed; else ++out.read_jumps;
                prev = lam;
            }
        }
        for (int x : X) {                                  // writes, same order
            int l = lane[x];
            long long a0 = ((long long)l << 36) + offset[l], a1 = a0 + R.len[x] - 1;
            for (long long line = a0 / 64; line <= a1 / 64; ++line) {
                const bool seq = line == last_line[l] + 1;   // Amendment 1: next line of the same lane
                if (!small.touch(line)) { if (seq) ++out.ws4k; else ++out.w4k; }
                if (!large.touch(line)) { if (seq) ++out.ws32k; else ++out.w32k; }
                last_line[l] = line;
            }
            offset[l] += R.len[x];
        }
        out.descents += stable_concat(R, ord, X, Y);
        Ints next;
        next.reserve(Y.size());
        for (size_t i = 0; i < Y.size(); ++i) {
            int y = Y[i];
            if (anchor[y]) continue;
            next.push_back(y);
        }
        // carry lanes: the image of x in X inherits x's lane
        for (int x : X) { int y = R.g[x]; if (!anchor[y]) lane[y] = lane[x]; }
        std::sort(next.begin(), next.end());
        X.swap(next);
    }
    return out;
}

void census(const std::string &dir, int blocks, const std::string &split) {
    const int cs[] = {2, 4, 8, 16, 64};
    std::cout << "split\tblock\tn\tV\twords\tbytes\tviolations\tc\tA\trounds\tprocessed\tread_lines\tread_streamed\tread_jumps\twrite_miss_4k\twrite_streamed_4k\twrite_miss_32k\twrite_streamed_32k\tdescents\twide_round_elems\n";
    for (int id = 0; id < blocks; ++id) {
        int primary;
        auto L = read_L(dir, id, primary);
        Column C = from_bytes(L, primary);
        auto keep = retained_mask(C.sym, C.mark);
        const Count V = retained(C.sym, C.mark);
        Return R = first_return(C, keep);
        Count bytes = 0;
        for (int r = 0; r < int(L.size()); ++r) if (keep[r]) bytes += R.len[r];
        const Count bad = stability_violations(R);
        Ints ord = reversed_order(R);
        for (int c : cs) {
            Walk w = frontier_walk(R, ord, keep, c);
            std::cout << split << '\t' << id << '\t' << L.size() << '\t' << V << '\t' << R.words.size() << '\t'
                      << bytes << '\t' << bad << '\t' << c << '\t' << w.A << '\t' << w.rounds << '\t'
                      << w.processed << '\t' << w.read_lines << '\t' << w.read_streamed << '\t' << w.read_jumps
                      << '\t' << w.w4k << '\t' << w.ws4k << '\t' << w.w32k << '\t' << w.ws32k << '\t' << w.descents << '\t' << w.wide_rounds_elems << '\n';
        }
    }
}

}  // namespace fe

int main(int argc, char **argv) try {
    std::string mode = argc > 1 ? argv[1] : "";
    if (mode == "selftest") return fe::selftest();
    if (mode == "census" && argc == 5) { fe::census(argv[2], std::atoi(argv[3]), argv[4]); return 0; }
    std::cerr << "usage: frontier selftest | census DIR BLOCKS SPLIT\n";
    return 2;
} catch (const std::exception &e) {
    std::cerr << "error: " << e.what() << "\n";
    return 1;
}

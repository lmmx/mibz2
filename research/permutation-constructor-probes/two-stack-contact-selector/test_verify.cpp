#include "gen_stacks.hpp"
using namespace gen_stacks;

mt19937 rng(104);
long long cases = 0, slots = 0, paths = 0, rot = 0;
int mx = 0, kmax = 0;

void check_mode(const Graph &g, SelectorMode mode, uint64_t seed) {
    int W = g.verify();
    vector<pair<int, int>> out;
    vector<int> coord(g.a.size(), -1);
    for (int i : g.X)
        for (int a = 0; a < g.a[i].w; a++)
            out.emplace_back(i, a);
    int n = 0;
    for (int i : g.Y) {
        coord[i] = n;
        n += g.a[i].w;
    }
    assert(n == W);

    GenSolver v(g, mode, seed);
    Reader<1> r1(v.book);
    Reader<3> r3(v.book);
    Reader<8> r8(v.book);

    vector<int> from(W, -1), dest(W, -1);
    int total = 0, seen = 0;
    for (auto e : g.a)
        if (e.u < 0)
            total += e.w;
    for (int i = 0; i < int(v.output.size()); i++) {
        auto a = v.output[i];
        assert(min(a.x, a.y) >= 0 && max(a.x, a.y) + a.w <= W);
        for (int j = 0; j < a.w; j++) {
            assert(from[a.y + j] < 0 && dest[a.x + j] < 0);
            from[a.y + j] = i;
            dest[a.x + j] = i;
            seen++;
        }
    }
    assert(total == seen);

    int checks = 0;
    for (int j = 0; j < int(g.a.size()); j++) {
        auto b = g.a[j];
        if (b.u < 0) {
            vector<int> prior;
            for (int offset = 0; offset < b.w; offset++) {
                int i = j, t = offset, z = from[~b.u + offset];
                assert(z >= 0);
                auto a = v.output[z];
                vector<Byte> word;
                vector<int> sequence;
                while (true) {
                    auto e = g.a[i];
                    sequence.push_back(i);
                    if (e.label)
                        word.push_back(e.label - 1);
                    if (e.v < 0) {
                        assert(~e.v + t == a.x + (~b.u + offset) - a.y);
                        break;
                    }
                    assert(++checks <= W);
                    tie(i, t) = out[coord[i] + t];
                }
                if (offset) {
                    int k = from[~b.u + offset - 1];
                    assert((z == k) == (prior == sequence));
                }
                prior = move(sequence);
                if (~b.u + offset == a.y) {
                    assert(v.book.expand(a.label) == word);
                    assert(r1.expand(a.label) == word);
                    assert(r3.expand(a.label) == word);
                    assert(r8.expand(a.label) == word);
                }
            }
        }
    }
    assert(checks <= W);
    cases++;
    slots += W;
    paths += v.output.size();
    rot += v.s.turns;
    kmax = max(kmax, v.s.laps);
    mx = max(mx, v.s.deep);
}

void check_all_modes(Graph g, SelectorMode mode, bool flip = false) {
    if (flip) {
        for (auto &e : g.a) {
            swap(e.u, e.v);
            if (e.label == 0)
                e.label = 8;
        }
        swap(g.X, g.Y);
    }
    check_mode(g, mode, 0x123456789abcdef0ULL ^ uint64_t(cases * 2654435761ULL));
}

void make(const vector<int> &widths, const vector<int> &ids, int vertices, int rate,
          SelectorMode mode, bool full = false) {
    int W = accumulate(widths.begin(), widths.end(), 0);
    vector<int> v(W + 1);
    for (int i = 1; i < vertices; i++)
        v[1 + rng() % W] = 1;
    partial_sum(v.begin(), v.end(), v.begin());
    vector<int> x(widths.size()), y(x);
    for (int i = 1; i < int(x.size()); i++)
        x[i] = x[i - 1] + widths[i - 1];
    int s = 0;
    for (int i : ids) {
        y[i] = s;
        s += widths[i];
    }
    Graph g;
    g.V = v[W - 1] + 1;
    vector<pair<int, int>> z;
    int start = 0, stop = 0;
    for (int j = 0; j < int(x.size()); j++) {
        int a = x[j], b = y[j], end = a + widths[j];
        bool split = int(rng() % 100) < rate;
        while (a < end) {
            int w = 1;
            while (a + w < end && v[a + w] == v[a] && v[b + w] == v[b])
                w++;
            int c = 1 + rng() % 7;
            if (split) {
                int i = g.add(~start, v[b], w, c);
                z.emplace_back(b, i);
                g.X.push_back(g.add(v[a], ~stop, w, rng() % 8));
                start += w;
                stop += w;
            } else {
                int i = g.add(v[a], v[b], w, c);
                z.emplace_back(b, i);
                g.X.push_back(i);
            }
            a += w;
            b += w;
        }
    }
    sort(z.begin(), z.end());
    for (auto [a, i] : z)
        g.Y.push_back(i);
    check_all_modes(g, mode);
    if (full)
        check_all_modes(g, mode, true);
    if (full || rng() % 5 == 0) {
        int d = (W + int(g.a.size()) - 1) / int(g.a.size());
        check_all_modes(g.split(d), mode, rng() % 2);
    }
}

void run_suite(const char *name, SelectorMode mode, bool full_perm7) {
    rng.seed(104);
    cases = slots = paths = rot = 0;
    mx = kmax = 0;
    int max_n = full_perm7 ? 7 : 6;
    for (int n = 1; n <= max_n; n++) {
        vector<int> ord(n);
        iota(ord.begin(), ord.end(), 0);
        do {
            vector<int> w(n);
            for (auto &x : w)
                x = 1 + rng() % 5;
            for (int k : {0, 1, 20, 50, 100})
                make(w, ord, 1 + rng() % n, k, mode, true);
        } while (next_permutation(ord.begin(), ord.end()));
    }
    for (int i = 0; i < 1800; i++) {
        int n = 1 + rng() % 45;
        vector<int> w(n), id(n);
        for (int &x : w)
            x = 1 + rng() % 45;
        iota(id.begin(), id.end(), 0);
        shuffle(id.begin(), id.end(), rng);
        make(w, id, 1 + rng() % (n + 2), rng() % 85, mode, true);
    }
    // 900,000-slot feedback cases (both orientations + positive and negative cycle shifts!)
    for (int n : {100, 101, 10001, 900000})
        for (int t : {1, 13, 37}) {
            Graph g;
            g.V = 1;
            g.add(0, 0, n - t, 1);
            g.add(~0, 0, t, 2);
            g.add(0, ~0, t, 3);
            g.X = {0, 2};
            g.Y = {1, 0};
            check_all_modes(g, mode);
            reverse(g.X.begin(), g.X.end());
            reverse(g.Y.begin(), g.Y.end());
            check_all_modes(g, mode);
        }
    cout << "[" << name << "] PASS: cases=" << cases << " slots=" << slots << " reports=" << paths
         << " cycles=" << rot << " max_depth=" << mx << " max_laps=" << kmax << endl;
}

int main(int argc, char **argv) {
    bool full = (argc > 1 && string(argv[1]) == "--full");
    run_suite("RightEnd", SelectorMode::RightEnd, full);
    run_suite("LeftEnd", SelectorMode::LeftEnd, full);
    run_suite("SubtreeFixedJacobi", SelectorMode::SubtreeFixedJacobi, full);
    run_suite("SubtreeFixedGS", SelectorMode::SubtreeFixedGS, full);
    run_suite("CaterpillarExact", SelectorMode::CaterpillarExact, full);
    run_suite("CaterpillarCount", SelectorMode::CaterpillarCount, full);
    run_suite("RandomStress", SelectorMode::RandomStress, full);
    return 0;
}

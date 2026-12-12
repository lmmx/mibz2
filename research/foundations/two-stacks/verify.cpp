#include "test_gapstacks.hpp"
#include "stack_read.hpp"
using namespace stacks;
mt19937 rng(104);
long long cases = 0, slots = 0, paths = 0, pure = 0, rot = 0, act = 0, eq = 0;
int mx = 0, kmax = 0, arity = 0;
void check(Graph g, bool flip = false) {
    if (flip) {
        for (auto &e : g.a) {
            swap(e.u, e.v);
            if (e.label == 0)
                e.label = 8;
        }
        swap(g.X, g.Y);
    }
    dense::check(g);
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
    Solver v(g);
    Reader<1> r1(v.book);
    Reader<3> r3(v.book);
    Reader<8> r8(v.book);

    vector<int> from(W, -1), dest(W, -1);
    int total = 0, seen = 0;
    for (auto e : g.a) {
        if (e.u < 0)
            total += e.w;
    }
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
    pure += W - checks;
    cases++;
    slots += W;
    act += g.V > 1;
    paths += v.output.size();
    eq += int(v.output.size()) == int(g.a.size()) - g.V;
    rot += v.s.turns;
    kmax = max(kmax, v.s.laps);
    mx = max(mx, v.s.deep);
    arity = max(arity, g.V);
}
void make(const vector<int> &widths, const vector<int> &ids, int vertices, int rate,
          bool full = false) {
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
    check(g);
    if (full)
        check(g, true);
    if (full || rng() % 5 == 0) {
        int d = (W + g.a.size() - 1) / g.a.size();
        check(g.split(d), rng() % 2);
    }
}
int main() {
    for (int n = 1; n <= 7; n++) {
        vector<int> ord(n);
        iota(ord.begin(), ord.end(), 0);
        do {
            vector<int> w(n);
            for (auto &x : w)
                x = 1 + rng() % 5;
            for (int k : {0, 1, 20, 50, 100})
                make(w, ord, 1 + rng() % n, k, true);
        } while (next_permutation(ord.begin(), ord.end()));
    }
    for (int i = 0; i < 1800; i++) {
        int n = 1 + rng() % 45;
        vector<int> w(n), id(n);
        for (int &x : w)
            x = 1 + rng() % 45;
        iota(id.begin(), id.end(), 0);
        shuffle(id.begin(), id.end(), rng);
        make(w, id, 1 + rng() % (n + 2), rng() % 85, true);
    }
    // A self-translation of blocks of t, with the other arc cut.
    for (int n : {100, 101, 10001, 900000})
        for (int t : {1, 13, 37}) {
            Graph g;
            g.V = 1;
            g.add(0, 0, n - t, 1);
            g.add(~0, 0, t, 2);
            g.add(0, ~0, t, 3);
            g.X = {0, 2};
            g.Y = {1, 0};
            check(g);
            reverse(g.X.begin(), g.X.end());
            reverse(g.Y.begin(), g.Y.end());
            check(g);
        }
    cout << "tests " << cases << " slots " << slots << " reports " << paths << " pure " << pure
         << " cycles processed " << rot << " depth " << mx << " laps " << kmax
         << " nontrivial graphs " << act << " vertices " << arity << " equal " << eq << endl;
    cout << "stages " << dense::stages << " gaps " << dense::rows << " components "
         << dense::components << " cycles " << dense::cyc << " bad " << dense::bad << endl;
}

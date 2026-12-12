#include "program.hpp"
using namespace local_split;
long long cases = 0, stages = 0, smoothings = 0, cuts = 0, arrows = 0, claims = 0,
          shortened = 0;
struct Audit {

    long long phi = 0;
    // Reconstruct every slot from the incident lists and every gap
    // path by a direct map. This checker is never needed by the solver.
    pair<long long, long long> score(Network &a, int pivot, bool final) {
        int K = a.z.K, m = a.z.m;
        auto &t = a.t;
        int ev = 0, n = 0, nv = 0, bytes = 0;
        vector<int> base(a.v.size(), -1), incoming(a.e.size(), -1), outgoing(a.e.size(), -1);
        vector<int> next(m, -1), prior(m, -1), flank(m, -1), up(m, -1), down(m, -1);
        for (int i = 0; i < int(a.v.size()); i++)
            if (a.v[i].word) {
                nv++;
                base[i] = n;
                int w = a.width(i);
                bytes += a.grammar.len(a.v[i].word) * w;
                for (int side : {0, 1}) {
                    int root = a.v[i].root[side];
                    t.check(root, ~i);
                    vector<int> list;
                    t.collect(root, list);
                    int j = 0;
                    for (int e : list) {
                        int u = a.e[e].leaf[side];
                        assert((t.locate(u) == make_pair(i, j)));
                        (side ? outgoing : incoming).at(e) = n + j;
                        if (!side)
                            ev++;
                        for (int k = 0; k < a.weight(e); k++)
                            assert((t.find(root, j + k) == make_pair(e, k)));
                        j += a.weight(e);
                    }
                    assert(w == j);
                }
                for (int k = 1; k < w; k++)
                    flank[n + k] = i;
                n += w;
            }
        assert(n == m && nv == a.z.V && ev == a.z.E && bytes == a.n);
        for (int i = 0; i < int(a.e.size()); i++) {
            if (incoming[i] < 0) {
                assert(outgoing[i] < 0);
                continue;
            }
            assert(outgoing[i] >= 0);
            if (final && i != a.primary) {
                assert(t.a[a.e[i].leaf[0]].p > 0 || t.a[a.e[i].leaf[1]].p > 0);
            }
            for (int j = 1; j < a.weight(i); j++) {
                int x = outgoing[i] + j, y = incoming[i] + j;
                assert(flank[x] >= 0 && flank[y] >= 0);
                next[x] = y;
                prior[y] = x;
            }
        }
        int active = 0, h = 0;
        for (int i = 0; i < m; i++)
            if (flank[i] >= 0 && prior[i] < 0) {
                vector<int> line;
                h++;
                for (int j = i; j != -1; j = next[j]) {
                    assert(up[j] < 0);
                    up[j] = int(line.size());
                    line.push_back(j);
                    active++;
                }
                for (int j : line)
                    down[j] = int(line.size()) - 1 - up[j];
                if (final)
                    assert(int(line.size()) > K);
            }
        assert(active == m - nv && h == ev - nv);
        arrows += active;
        long long value = 0, outer = 0;
        for (int i = 0; i < int(a.v.size()); i++)
            if (base[i] >= 0) {
                int w = a.width(i), s = base[i];
                for (int l = 0; l < K; l++) {
                    int y = w, z = w;
                    long long old = a.z.hops;
                    for (int x = w - 1; x > 0; x--) {
                        if (up[s + x] <= l)
                            y = x;
                        if (down[s + x] <= l)
                            z = x;
                        assert(a.next(i, 0, x, l) == y && a.next(i, 1, x, l) == z);
                        claims += 2;
                    }
                    a.z.hops = old;
                    for (int b = 0; b + l < K; b++) {
                        int last = 0, changes = 0;
                        auto put = [&](int col) {
                            if (last && last != col)
                                changes++;
                            last = col;
                        };
                        for (int x = 1; x < w; x++) {
                            if (up[s + x] <= l)
                                put(1);
                            if (down[s + x] <= b)
                                put(2);
                        }
                        value += changes * (1LL << (K - 1 - l - b));
                        if (i == pivot && l + b == K - 1)
                            outer += changes;
                    }
                }
            }
        return {value, outer};
    }
    void start(Network &h) { phi = score(h, -1, false).first; }
    void glued(Network &h, int v) {
        auto [s, x] = score(h, v, false);
        assert(s - phi >= x);
        h.z.coverage += x;
        phi = s;
        smoothings++;
        shortened += x > 0;
    }
    void split(Network &h) {
        auto [s, x] = score(h, -1, false);
        long long cap = 4LL * h.path.size() * ((1LL << (h.z.K + 1)) - h.z.K - 2);
        assert(s <= phi && phi - s <= cap);
        h.z.released += phi - s;
        phi = s;
        cuts++;
    }
    void done(Network &h) { assert(score(h, -1, true).first == phi); }
};

// Dense direct criterion. No graph updates or matching lists. Horizontal
// paths are named explicitly and every round starts on original rows.
struct FixedPoint {
    int m = 0, B = 0, count = 0;
    FixedPoint(const Order &o, int p, int d) {
        int r = o.a.size(), n = o.n;
        vector<int> f(n), id(n + 1, r), X(n);
        for (int i : o.X) {
            auto u = o.a[i];
            for (int j = 0; j < u.w; j++) {
                X[u.x + j] = i;
                f[u.x + j] = u.y + j;
            }
        }
        vector<bool> keep(r + 1);
        int last = -1;
        for (int i : o.Y) {
            int x = o.a[i].y;
            keep[i] = last == o.a[i].label;
            last = o.a[i].label;
            if (!x)
                continue;
            for (;;) {
                id[x] = i;
                if (o.a[X[x]].x == x)
                    break;
                x = f[x];
            }
        }
        auto join = [&](int u) { return keep[id[u]]; };
        for (;;) {
            vector<int> q(r);
            m = B = count = 0;
            for (int x = 0; x < n;) {
                int y = x + 1;
                while (join(y))
                    y++;
                if ((x <= p && p < y) || X[x] != X[y - 1] || join(f[x]) || join(f[y - 1] + 1)) {
                    m += y - x;
                    B++;
                    for (int j = x + 1; j < y; ++j)
                        q[id[j]]++;
                }
                x = y;
            }
            bool change = false;
            for (int i = 0; i < r; i++)
                if (keep[i]) {
                    count++;
                    assert(q[i] > 0);
                    if (q[i] < d) {
                        keep[i] = false;
                        change = true;
                    }
                }
            if (!change)
                break;
        }
    }
};

void check(Block &b, bool tight) {
    auto o = split_F(Parts(b).o);
    auto want = oracle(b.last(), b.p);
    Network h(o, b.p);
    Audit audit;
    int top = tight ? min(5, b.n) : 4;
    for (int k = 1; k <= top; k++) {
        if (tight)
            h.solve(k, audit);
        else
            h.solve(k);
        FixedPoint c(o, b.p, k + 1);
        assert(c.m == h.z.m && c.count == h.z.E - h.z.V && c.B == h.z.V);
        assert(h.decode() == want);
        if (tight) {
            Network r(o, b.p);
            r.solve(k, audit);
            assert(c.m == r.z.m && c.count == r.z.E - r.z.V && c.B == r.z.V);
            assert(r.decode() == want);
        }
        stages++;
        if (h.root_word())
            break;
    }
    cases++;
}
int main() {
    for (int a : {2, 3}) {
        vector<int> v;
        function<void()> gen = [&]() {
            if (!v.empty()) {
                auto f = standard(v);
                int i = 0, n = 0;
                do {
                    n++;
                    i = f[i];
                } while (i);
                if (n == int(v.size())) {
                    Block b;
                    b.n = n;
                    for (auto c : v) {
                        if (b.runs.empty() || c != b.runs.back().a)
                            b.runs.push_back({c, 1});
                        else
                            b.runs.back().w++;
                    }
                    for (b.p = 0; b.p < n; b.p++)
                        check(b, n <= 9);
                }
            }
            if (v.size() < (a == 2 ? 11u : 8u))
                for (int i = 0; i < a; i++) {
                    v.push_back(i);
                    gen();
                    v.pop_back();
                }
        };
        gen();
    }
    for (int n : {17, 23, 29, 47})
        for (int k = 1; k < n; k++) {
            Block b;
            b.n = n;
            b.runs = {{1, k}, {0, n - k}};
            for (int p : {0, 1, k - 1, k, n - 1}) {
                b.p = p;
                check(b, true);
            }
        }
    mt19937 gen(902);
    for (int trial = 0; trial < 10000; trial++) {
        Block b;
        b.n = 2 + gen() % 80;
        b.p = gen() % b.n;
        int alphabet = 2 + gen() % 16;
        for (int i = 0; i < b.n; i++) {
            int c = gen() % alphabet;
            if (b.runs.empty() || b.runs.back().a != c)
                b.runs.push_back({c, 1});
            else
                b.runs.back().w++;
        }
        auto f = standard(b.last());
        int i = 0, n = 0;
        do {
            i = f[i];
            n++;
        } while (i);
        if (n == b.n)
            check(b, b.n <= 45);
    }
    cout << "cases " << cases << " stages " << stages << " smoothings " << smoothings
         << " charged " << shortened << " cuts " << cuts << " points " << arrows << " searches "
         << claims << endl;
}

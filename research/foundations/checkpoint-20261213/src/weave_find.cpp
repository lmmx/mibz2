// Seek full linear address freedom at the actual stored checks.
// Experimental proof search, not a parser. Input is weave_cut's optional summary file.
#include <bits/stdc++.h>
using namespace std;
using U = uint32_t;
using L = uint64_t;
using V = vector<int>;
constexpr int M = 2048, D = 27;
using Mask = bitset<M>;
using Dual = bitset<2 * M>;

constexpr U poly = 0x04c11db7u;
inline U step(U x) {
    return (x << 1) ^ (x >> 31 ? poly : 0);
}
inline U back(U x) {
    return ((x ^ ((x & 1) ? poly : 0)) >> 1) | (x << 31);
}
struct Linear {
    U t[4][256];
    U operator()(U x) const {
        return t[0][x & 255] ^ t[1][(x >> 8) & 255] ^ t[2][(x >> 16) & 255] ^ t[3][x >> 24];
    }
    template <typename F> void init(F f) {
        for (int k = 0; k < 4; k++) {
            auto *r = t[k];
            r[0] = 0;
            for (U i = 1; i < 256; i <<= 1) {
                U y = f(i << (8 * k));
                for (U j = 0; j < i; j++)
                    r[i + j] = r[j] ^ y;
            }
        }
    }
};
struct Shift {
    Linear t[3][256];
    explicit Shift(U (*f)(U)) {
        for (int i = 0; i < 3; i++) {
            auto *a = t[i];
            a[0].init([](U x) { return x; });
            a[1].init([&](U x) {
                for (int j = 0; j < 8; j++)
                    x = i ? t[i - 1][32](x) : f(x);
                return x;
            });
            for (int j = 2; j < 256; j++)
                a[j].init([&](U x) { return a[1](a[j - 1](x)); });
        }
    }
    U operator()(U x, int n) const {
        assert(unsigned(n) < (1 << 24));
        return t[2][n >> 16](t[1][(n >> 8) & 255](t[0][n & 255](x)));
    }
};
static const Shift advance_by(step), retreat(back);
struct Part {
    int n = 0;
    U y = 0;
    U run(U x) const { return advance_by(x, n) ^ y; }
    void add(Part q) {
        y = q.run(y);
        n += q.n;
    }
};
struct DS {
    V a;
    explicit DS(int n) : a(n) { iota(a.begin(), a.end(), 0); }
    int find(int x) {
        while (a[x] != x)
            x = a[x] = a[a[x]];
        return x;
    }
    bool join(int x, int y) {
        x = find(x);
        y = find(y);
        if (x == y)
            return false;
        a[x] = y;
        return true;
    }
};
struct RNG {
    L x;
    U next() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        return x >> 32;
    }
    void mix(V &v) {
        for (int i = v.size(); i > 1; --i)
            swap(v[i - 1], v[next() % i]);
    }
};
int id(int x) {
    return (x - 1) >> 1;
}
int mate(int x) {
    return ((x - 1) ^ 1) + 1;
}
struct Edge {
    int a, b;
};
struct Graph {
    int k, m, n, total, dim, rank = 0;
    int collect = 0;
    U target;
    vector<Part> part;
    V ref, go, u, v, scale, idx;
    vector<Dual> rows;
    bool read(istream &in) {
        if (!(in >> k >> target >> m))
            return false;
        target = ~target;
        assert(m <= M && m >= 1);
        n = 2 * m + 1;
        part.resize(n);
        ref.resize(n);
        go.resize(n);
        idx.resize(m);
        iota(idx.begin(), idx.end(), 0);
        V pos(n);
        Part sum;
        for (int j = 0; j < n; j++) {
            int x;
            in >> x;
            ref[j] = x;
            assert(in && 0 <= x && x < n && (!x) == (!j));
            pos[x] = sum.n;
            in >> part[x].n >> part[x].y;
            assert(in && part[x].n > 0);
            sum.add(part[x]);
        }
        assert(sum.run(~U(0)) == target);
        total = sum.n;
        for (int j = 0; j < n; j++)
            go[ref[j]] = ref[(j + 1) % n];
        u.resize(m);
        v.resize(m);
        scale.resize(m);
        DS d(m);
        dim = 0;
        for (int i = 0; i < m; i++) {
            int a = 2 * i + 1, b = a + 1;
            if (pos[a] > pos[b])
                swap(a, b);
            u[i] = a;
            v[i] = b;
            scale[i] = countr_zero(U(pos[b] - pos[a]));
            for (int j = 0; j < i; j++) {
                bool p = pos[a] < pos[u[j]] && pos[u[j]] < pos[b];
                bool q = pos[a] < pos[v[j]] && pos[v[j]] < pos[b];
                if (p != q)
                    dim += d.join(i, j);
            }
        }
        for (int i = 0; i < m; i++) {
            int j = d.find(i);
            scale[j] = min(scale[j], scale[i]);
        }
        for (int i = 0; i < m; i++)
            scale[i] = scale[d.find(i)];
        dim *= 2;
        V count(m);
        for (int i = 0; i < m; i++)
            count[d.find(i)]++;
        for (int j : count)
            dim -= j == 2;
        rank = 0;
        rows.assign(2 * m, Dual{});
        if (collect)
            dim = collect;
        return true;
    }
    int next(int x, const Mask &a) const {
        x = go[x];
        return x && a[id(x)] ? mate(x) : x;
    }
    V take(const Mask &a) const {
        V r(n);
        int x = 0;
        for (int j = 0; j < n; j++) {
            assert((!x) == (!j));
            r[j] = x;
            x = next(x, a);
        }
        assert(!x);
        return r;
    }
    // Unrestricted random transitions, then splice every remaining circuit.
    Mask random(RNG &rng) const {
        Mask a;
        DS d(n);
        for (int i = 0; i < m; i++)
            a[i] = rng.next() & 1;
        for (int j = 0; j < n; j++)
            d.join(j, next(j, a));
        V t = idx;
        rng.mix(t);
        for (int i : t)
            if (d.join(u[i], v[i]))
                a.flip(i);
        return a;
    }
    bool add(const Mask &a, ostream &out) {
        Part z;
        V pos(n);
        for (int x : take(a)) {
            pos[x] = z.n;
            z.add(part[x]);
        }
        assert(z.run(~U(0)) == target);
        if (collect) {
            out << k << ' ' << ++rank << ' ';
            for (int j = 0; j < m; j += 4) {
                int x = 0;
                for (int i = 0; i < 4; i++)
                    if (a[j + i])
                        x |= 1 << i;
                out << "0123456789abcdef"[x];
            }
            out << '\n';
            return true;
        }
        Dual r;
        for (int i = 0; i < m; i++)
            if (a[i]) {
                U b = U(pos[v[i]] - pos[u[i]]);
                assert(!(b & ((1u << scale[i]) - 1)));
                r[i] = (b >> scale[i]) & 1;
                r[i + m] = 1;
            }
        for (int i = 0; i < 2 * m; i++)
            if (r[i]) {
                if (!rows[i][i]) {
                    rows[i] = r;
                    ++rank;
                    out << k << ' ' << rank;
                    for (int j = 0; j < m; j += 4) {
                        int v = 0;
                        for (int t = 0; t < 4; t++)
                            if (a[j + t])
                                v |= 1 << t;
                        if (!j)
                            out << ' '; // one digit per nibble, low first
                        out << "0123456789abcdef"[v];
                    }
                    out << '\n';
                    assert(rank <= dim);
                    return true;
                }
                r ^= rows[i];
            }
        return false;
    }
};
struct Pic {
    int n, a, b;
    V order;
    vector<Edge> e;
    vector<Part> prefix;
    Pic(const Graph &g, const Mask &c)
        : n(g.n), order(g.take(c)), e(g.m, {-1, -1}), prefix(n + 1) {
        for (int j = 0; j < n; j++) {
            prefix[j + 1] = prefix[j];
            prefix[j + 1].add(g.part[order[j]]);
            if (j) {
                auto &h = e[id(order[j])];
                (h.a < 0 ? h.a : h.b) = j;
            }
        }
    }
    Part get(int x, int y) const {
        assert(x <= y && x >= 0 && y <= n);
        int d = prefix[y].n - prefix[x].n;
        return {d, prefix[y].y ^ advance_by(prefix[x].y, d)};
    }
    V side(bool out) const {
        V v;
        for (int i = 0; i < int(e.size()); i++) {
            auto [x, y] = e[i];
            if ((a <= x && x < b) == !out && (a <= y && y < b) == !out)
                v.push_back(i);
        }
        return v;
    }
};

// Exact interval-side count. Every principal minor of A is 0 or 1.
// det(I+A) adds them.
// Heuristic only. Compute pivots with floating point and round.
int volume(const Pic &p, const V &pick) {
    int n = pick.size();
    assert(n <= D);
    double a[D][D] = {};
    for (int i = 0; i < n; i++) {
        a[i][i] = 1;
        auto [l, r] = p.e[pick[i]];
        for (int j = 0; j < i; j++) {
            auto [s, t] = p.e[pick[j]];
            a[i][j] = (s < r && r < t) - (s < l && l < t);
            a[j][i] = -a[i][j];
        }
    }
    double x = 1;
    for (int i = 0; i < n; i++) {
        x *= a[i][i];
        double z = 1 / a[i][i];
        for (int j = i + 1; j < n; j++)
            if (a[j][i]) {
                double q = a[j][i] * z;
                for (int k = i + 1; k < n; k++)
                    a[j][k] -= q * a[i][k];
            }
    }
    int r = int(round(x));
    assert(abs(x - r) < .1);
    return r;
}
void trim(const Pic &p, V &v) {
    V t;
    for (int i : v) {
        auto [l, r] = p.e[i];
        for (int j : v) {
            if (i == j)
                continue;
            auto [s, u] = p.e[j];
            if ((l < s && s < r) != (l < u && u < r)) {
                t.push_back(i);
                break;
            }
        }
    }
    v = move(t);
}
struct Sample {
    V pick;
    int count = 0;
    double grade = -1;
    Sample(const Pic &p, RNG &rng, bool out, int size, int limit) {
        V source = p.side(out);
        trim(p, source);
        int trials = int(source.size()) > size ? 6 : 1;
        for (int i = 0; i < trials; i++) {
            rng.mix(source);
            V v = source;
            if (int(v.size()) > size)
                v.resize(size);
            trim(p, v);
            int z = volume(p, v);
            double rate = 1. * z / (1u << v.size());
            double score = double(min(z, limit)) * (rate + 0.005);
            if (score > grade) {
                count = z;
                pick = move(v);
                grade = score;
            }
        }
    }
};
struct Round {
    int a, b, m = 0;
    V l, r;
    int vl, vr;
    bool choose(Pic &p, RNG &rng, int size, int limit) {
        int q = p.n / 2;
        int stride = 1 + rng.next() % q;
        while (gcd(stride, q) != 1)
            ++stride;
        int k = rng.next() % q;
        double best = 0;
        for (int j = 0; j < min(24, q); j++, k = (k + stride) % q) {
            p.a = k + 1;
            p.b = p.a + q;
            int n = p.side(false).size();
            if (n < 19)
                continue;
            Sample x(p, rng, false, size, limit), y(p, rng, true, size, limit);
            if (x.pick.empty() || y.pick.empty())
                continue;
            double score = x.grade * y.grade;
            if (score > best) {
                a = p.a;
                b = p.b;
                m = n;
                l = move(x.pick);
                r = move(y.pick);
                vl = x.count;
                vr = y.count;
                best = score;
            }
        }
        if (best == 0)
            return false;
        p.a = a;
        p.b = b;
        return true;
    }
};

struct Item {
    U value, sel;
};
struct Walk {
    // Traverse a pair of labelled heads by taking either one still unconsumed.
    array<L, 2 * D + 1> options;
    array<int, 2 * D + 1> delta;
    array<U, 2 * D + 1> bit, gamma;
    array<Linear, 2 * D + 1> run;
    array<bool, 2 * D + 1> marker;
    L all;
    U need;
    vector<Item> list;
    V which;
    int limit;
    L calls, valid;
    template <bool outside> void dfs(int x, L rem, U value, int tail, U sel) {
        while (rem) {
            L q = options[x] & rem;
            calls++;
            if (!q)
                return;
            int j = countr_zero(q);
            if (q & (q - 1)) {
                int i = 63 - countl_zero(q);
                dfs<outside>(i + 1, rem ^ (1ull << i), run[i](value) ^ gamma[i],
                             outside ? delta[i] + (marker[i] ? 0 : tail) : 0,
                             sel | (i == x ? 0 : bit[x]));
                if (int(list.size()) >= limit)
                    return;
            }
            if (outside)
                tail = delta[j] + (marker[j] ? 0 : tail);
            if (j != x)
                sel |= bit[x];
            value = run[j](value) ^ gamma[j];
            rem ^= 1ull << j;
            x = j + 1;
        }
        valid++;
        assert(x == int(which.size() * 2));
        U r = value ^ need;
        if (outside)
            r = retreat(r, tail);
        // A moved head is encountered twice. Both visits set the same bit.
        list.push_back({r, sel});
    }
    void enumerate(const Pic &p, V pick, bool outside, U target, int maxcount) {
        which = move(pick);
        int m = which.size(), n = 2 * m, Lft = outside ? 0 : p.a, Rgt = outside ? p.n : p.b;
        assert(m && m <= D);
        V loc;
        for (int i : which) {
            loc.push_back(p.e[i].a);
            loc.push_back(p.e[i].b);
        }
        sort(loc.begin(), loc.end());
        auto index = [&](int x) {
            return lower_bound(loc.begin(), loc.end(), x) - loc.begin();
        };
        for (int j = 0; j < m; j++) {
            Edge q = p.e[which[j]];
            int x = index(q.a), y = index(q.b);
            options[x] = options[y] = (1ull << x) | (1ull << y);
            bit[x] = bit[y] = 1u << j;
        }
        options[n] = 0;
        loc.push_back(Rgt);
        for (int j = 0; j < n; j++) {
            Part t = p.get(loc[j], loc[j + 1]);
            run[j].init([&](U x) { return advance_by(x, t.n); });
            gamma[j] = t.y;
            marker[j] = outside && loc[j] < p.b && loc[j + 1] >= p.b;
            delta[j] = marker[j] ? p.get(p.b, loc[j + 1]).n : t.n;
        }
        all = (1ull << n) - 1;
        list.clear();
        list.reserve(maxcount);
        calls = valid = 0;
        limit = maxcount;
        Part first = p.get(Lft, loc.front());
        if (outside) {
            need = target;
            int tail = loc.front() >= p.b ? p.get(p.b, loc.front()).n : 0;
            dfs<true>(0, all, first.run(~U(0)), tail, 0);
        } else {
            need = p.get(p.a, p.b).y;
            dfs<false>(0, all, first.y, 0, 0);
        }
    }
    void apply(Mask &a, U z) const {
        while (z) {
            a.flip(which[countr_zero(z)]);
            z &= z - 1;
        }
    }
};

struct Ensemble {
    vector<V> picks;
    vector<Item> list;
    L calls;
    void init() {
        picks.clear();
        list.clear();
        calls = 0;
    }
    void add(const Walk &w) {
        assert(picks.size() < (1u << (32 - D)));
        U top = U(picks.size()) << D;
        picks.push_back(w.which);
        calls += w.calls;
        for (auto t : w.list)
            list.push_back({t.value, t.sel | top});
    }
    void apply(Mask &a, U z) const {
        const auto &v = picks[z >> D];
        z &= (1u << D) - 1;
        while (z) {
            a.flip(v[countr_zero(z)]);
            z &= z - 1;
        }
    }
};
struct Join {
    vector<int> head, link;
    int ask(Graph &g, const Mask &base, const Ensemble &l, const Ensemble &r, ostream &out) {
        int n = l.list.size(), w = bit_ceil(U(max(1, n * 2))) - 1;
        head.assign(w + 1, -1);
        link.resize(n);
        int total = 0;
        for (int j = 0; j < n; j++) {
            auto a = l.list[j];
            link[j] = exchange(head[a.value & w], j);
        }
        for (auto b : r.list) {
            for (int j = head[b.value & w]; j != -1; j = link[j]) {
                auto a = l.list[j];
                if (a.value != b.value)
                    continue;
                ++total;
                Mask u = base;
                l.apply(u, a.sel);
                r.apply(u, b.sel);
                g.add(u, out);
                if (g.rank == g.dim)
                    return total;
            }
        }
        return total;
    }
};

int main(int argc, char **argv) {
    assert(argc == 7 || argc == 8 || argc == 9);
    map<int, vector<Mask>> load;
    if (argc == 8) {
        ifstream f(argv[7]);
        assert(f);
        string t;
        int k, h;
        while (f >> k >> h >> t) {
            Mask a;
            int j = 0;
            for (char c : t) {
                int v = stoi(string(1, c), 0, 16);
                for (int i = 0; i < 4; i++)
                    a[j++] = (v >> i) & 1;
            }
            load[k].push_back(a);
        }
    }
    int low = stoi(argv[1]), high = stoi(argv[2]), attempts = stoi(argv[3]),
        size = stoi(argv[4]), limit = stoi(argv[5]);
    int key = stoi(argv[6]);
    ios::sync_with_stdio(false);
    cerr << "block,trial,inside,outside,microsteps,l,r,hits,rank,dim,ms\n";
    Graph g;
    if (argc == 9) {
        assert(string(argv[7]) == "collect");
        g.collect = stoi(argv[8]);
        assert(g.collect > 0);
    }
    Walk l, r;
    Ensemble Ls, Rs;
    Join j;
    while (g.read(cin)) {
        if (g.k < low || g.k >= high)
            continue;
        for (const Mask &m : load[g.k])
            g.add(m, cout);
        RNG rng{(0x38976ff5a3d92f5full ^ g.k) + L(key) * 0xc043a2b75fe4b563ull};
        for (int i = 0; i < attempts && g.rank < g.dim; i++) {
            clock_t t = clock();
            Mask base = i || key ? g.random(rng) : Mask{};
            Pic p(g, base);
            Round cut;
            if (!cut.choose(p, rng, size, limit))
                continue;
            int m = cut.m;
            int groups = g.m < 150 ? 1 : g.m < 320 ? 3 : g.m < 600 ? 5 : 9;
            int each = (limit + groups - 1) / groups;
            Ls.init();
            Rs.init();
            for (int u = 0; u < groups; u++) {
                if (u) {
                    Sample x(p, rng, false, size, each), y(p, rng, true, size, each);
                    if (x.pick.empty() || y.pick.empty())
                        continue;
                    cut.l = x.pick;
                    cut.r = y.pick;
                    cut.vl = x.count;
                    cut.vr = y.count;
                }
                l.enumerate(p, cut.l, false, g.target, each);
                r.enumerate(p, cut.r, true, g.target, each);
                assert(l.list.size() == size_t(min(each, cut.vl)));
                assert(r.list.size() == size_t(min(each, cut.vr)));
                Ls.add(l);
                Rs.add(r);
            }
            int hits = j.ask(g, base, Ls, Rs, cout);
            cerr << g.k << ',' << i << ',' << m << ',' << cut.l.size() << ','
                 << Ls.calls + Rs.calls << ',' << Ls.list.size() << ',' << Rs.list.size() << ','
                 << hits << ',' << g.rank << ',' << g.dim << ','
                 << 1000. * (clock() - t) / CLOCKS_PER_SEC << '\n';
        }
        cout.flush();
    }
}

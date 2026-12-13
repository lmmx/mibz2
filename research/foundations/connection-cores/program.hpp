#pragma once
// Trusted research data from ../connection-halving/entropy.rs. No production parser or
// malformed-input claim.
#include <bits/stdc++.h>
using namespace std;
using Byte = uint8_t;
struct Run {
    int a, w;
};
struct Block {
    int id = -1, p, n;
    uint32_t crc;
    array<Byte, 256> alphabet;
    vector<uint16_t> entropy;
    vector<Run> runs;
    bool read(istream &in) {
        uint32_t h[4];
        in.read((char *)h, 16);
        if (!in.gcount())
            return false;
        assert(in && h[2] >= 2 && h[2] <= 257 && h[3] <= 900100);
        id++;
        p = h[1];
        crc = h[0];
        in.read((char *)alphabet.data(), 256);
        entropy.resize(h[3]);
        in.read((char *)entropy.data(), entropy.size() * 2);
        assert(in && entropy.back() == h[2]);
        n = 0;
        runs.clear();
        auto m = alphabet;
        int z = 1, w = 0;
        for (auto v : entropy) {
            assert(v <= h[2]);
            if (v < 2) {
                w += (1 + v) * z;
                z *= 2;
                continue;
            }
            if (w) {
                runs.push_back({m[0], w});
                n += w;
            }
            if (v == h[2])
                break;
            rotate(m.begin(), m.begin() + v - 1, m.begin() + v);
            w = 1;
            z = 1;
        }
        assert(p < n && n <= 900000);
        return true;
    }
    vector<Byte> last() const {
        vector<Byte> l;
        l.reserve(n);
        for (auto [a, w] : runs)
            l.insert(l.end(), w, a);
        return l;
    }
};
template <class V> vector<int> standard(const V &l) {
    array<int, 257> c = {};
    for (auto a : l)
        c[a + 1]++;
    partial_sum(c.begin(), c.end(), c.begin());
    vector<int> f(l.size());
    int i = 0;
    for (auto a : l)
        f[i++] = c[a]++;
    return f;
}
vector<Byte> oracle(const vector<Byte> &l, int p) {
    auto f = standard(l);
    vector<Byte> text(l.size());
    for (int j = int(l.size()); j;) {
        text[--j] = l[p];
        p = f[p];
    }
    return text;
}
vector<Byte> finish(const vector<Byte> &text) {
    vector<Byte> v;
    int last = -1, k = 0;
    for (int a : text) {
        if (k == 4) {
            v.insert(v.end(), a, last);
            k = 0;
            last = -1;
        } else {
            v.push_back(a);
            k = a == last ? k + 1 : 1;
            last = a;
        }
    }
    assert(k != 4);
    return v;
}

namespace local_split {
struct Arc {
    int x, y, w, label;
};
struct Order {
    vector<Arc> a;
    vector<int> X, Y;
    int n = 0;
    void verify() const {
        int s = 0, t = 0;
        assert(X.size() == a.size() && Y.size() == a.size());
        for (int j : X) {
            assert(s == a.at(j).x && a[j].w > 0);
            s += a[j].w;
        }
        for (int j : Y) {
            assert(t == a.at(j).y);
            t += a[j].w;
        }
        assert(s == n && t == n);
    }
    static Order initial(const vector<Run> &input) {
        Order o;
        array<int, 257> mass{}, pieces{};
        for (auto [a, w] : input) {
            mass[a + 1] += w;
            pieces[a + 1]++;
        }
        for (int a = 1; a <= 256; a++) {
            mass[a] += mass[a - 1];
            pieces[a] += pieces[a - 1];
        }
        o.Y.resize(input.size());
        for (auto [c, w] : input) {
            int id = o.a.size();
            o.a.push_back({o.n, mass[c], w, c + 1});
            o.X.push_back(id);
            o.Y[pieces[c]++] = id;
            mass[c] += w;
            o.n += w;
        }
        return o;
    }
    void transpose() {
        X.swap(Y);
        for (auto &z : a)
            swap(z.x, z.y);
    }
    int islands(bool transpose) const {
        bool last = false;
        int v = 0;
        for (int i : (transpose ? Y : X)) {
            bool is = (a[i].x < a[i].y) != transpose;
            v += is && !last;
            last = is;
        }
        return v;
    }
    void reflect() {
        reverse(X.begin(), X.end());
        reverse(Y.begin(), Y.end());
        for (auto &z : a) {
            z.x = n - z.x - z.w;
            z.y = n - z.y - z.w;
        }
    }
};
struct Rules {
    struct Rule {
        int left, right, length;
    };
    vector<Rule> a;
    int powers = 0, products = 0;
    explicit Rules(int alphabet = 256) : a(alphabet + 1, {0, 0, 1}) { a[0].length = 0; }
    int len(int i) const { return a[i].length; }
    int prod(int u, int v) {
        if (!u || !v)
            return u + v;
        int i = a.size();
        a.push_back({u, v, len(u) + len(v)});
        products++;
        return i;
    }
    int power(int u, int k) {
        assert(k > 0);
        if (k == 1)
            return u;
        int i = a.size();
        a.push_back({u, -k, len(u) * k});
        powers++;
        return i;
    }
    int count() const { return a.size() - 257; }
    vector<Byte> emit(int root, int n) const {
        vector<Byte> out;
        out.reserve(n);
        vector<int> at(a.size(), -1);
        vector<pair<int, int>> stack{{root, 0}};
        auto copy = [&](int pos, int w) {
            int x = out.size();
            assert(pos >= 0 && pos + w <= x && w > 0 && x + w <= n);
            out.resize(x + w);
            memcpy(out.data() + x, out.data() + pos, w);
        };
        while (!stack.empty()) {
            auto [u, b] = stack.back();
            stack.pop_back();
            if (u < 0) {
                u = -u;
                if (a[u].right < 0)
                    while (int(out.size()) < b + len(u)) {
                        int w = out.size() - b;
                        copy(b, min(w, len(u) - w));
                    }
                assert(int(out.size()) == b + len(u));
                at[u] = b;
                continue;
            }
            if (u <= 256) {
                assert(u > 0);
                out.push_back(Byte(u - 1));
                continue;
            }
            if (at[u] >= 0) {
                copy(at[u], len(u));
                continue;
            }
            stack.emplace_back(-u, out.size());
            if (a[u].right > 0)
                stack.emplace_back(a[u].right, 0);
            stack.emplace_back(a[u].left, 0);
        }
        assert(int(out.size()) == len(root) && !out.empty());
        for (int j = 0; int(out.size()) < n; j++) {
            Byte b = out[j];
            out.push_back(b);
        }
        return out;
    }
};
struct Parts {
    Order o;
    int mark;
    Parts(const Block &b) {
        vector<Run> v;
        int z = 0;
        mark = -1;
        for (auto r : b.runs) {
            if (z <= b.p && b.p < z + r.w) {
                int l = b.p - z;
                if (l)
                    v.push_back({r.a, l});
                mark = v.size();
                v.push_back({r.a, 1});
                if (l + 1 < r.w)
                    v.push_back({r.a, r.w - 1 - l});
            } else
                v.push_back(r);
            z += r.w;
        }
        o = Order::initial(v);
        assert(mark >= 0 && o.a[mark].x == b.p);
    }
};
// Split only where necessary. F changes must be horizontal barriers. The
// existing split at p isolates the primary X row and prevents crossing it.
inline Order split_F(const Order &o) {
    vector<int> start;
    int last = -1;
    for (int i : o.Y) {
        auto z = o.a[i];
        if (z.label != last)
            start.push_back(z.y);
        last = z.label;
    }
    start.push_back(o.n);
    Order z;
    z.n = o.n;
    vector<pair<int, int>> first(o.a.size());
    int t = 0;
    for (int i : o.X) {
        int begin = z.a.size();
        auto [x, y, w, l] = o.a[i];
        while (w) {
            if (start[t] == x)
                t++;
            int a = min(start[t] - x, w);
            assert(a > 0);
            z.X.push_back(z.a.size());
            z.a.push_back({x, y, a, l});
            x += a;
            y += a;
            w -= a;
        }
        first[i] = {begin, z.a.size()};
    }
    for (int i : o.Y)
        for (int j = first[i].first; j < first[i].second; j++)
            z.Y.push_back(j);
    z.verify();
    return z;
}

// Destructive AVL lists of incident arcs. Each non-root points to its
// parent. Each live root points to its vertex encoded by bit complement.
struct Forest {
    struct Node {
        int l = 0, r = 0, p = 0, m = 0, h = 0, e = -1;
    };
    vector<Node> a{{}};
    int spare = 0;
    mutable long long up = 0, down = 0;
    long long cuts = 0, joins = 0, allocs = 0;
    int put(Node x) {
        int i;
        if (spare) {
            i = spare;
            spare = a[i].l;
            a[i] = x;
        } else {
            i = a.size();
            a.push_back(x);
        }
        allocs++;
        return i;
    }
    int leaf(int e, int w) { return put({0, 0, 0, w, 1, e}); }
    int width(int t) const { return a[t].m; }
    int height(int t) const { return a[t].h; }
    int branch(int l, int r) {
        assert(l && r && l != r && abs(height(l) - height(r)) <= 1);
        int i = put({l, r, 0, width(l) + width(r), 1 + max(height(l), height(r))});
        a[l].p = a[r].p = i;
        return i;
    }
    pair<int, int> open(int u) {
        auto &z = a[u];
        assert(z.h > 1);
        int x = z.l, y = z.r;
        z = {spare};
        spare = u;
        a[x].p = a[y].p = 0;
        return {x, y};
    }
    int balance(int l, int r) {
        int h = height(l) - height(r);
        assert(abs(h) <= 2);
        if (h > 1) {
            auto [x, y] = open(l);
            if (height(x) >= height(y))
                return branch(x, branch(y, r));
            auto [u, v] = open(y);
            return branch(branch(x, u), branch(v, r));
        }
        if (h < -1) {
            auto [x, y] = open(r);
            if (height(y) >= height(x))
                return branch(branch(l, x), y);
            auto [u, v] = open(x);
            return branch(branch(l, u), branch(v, y));
        }
        return branch(l, r);
    }
    int cat(int l, int r) {
        joins++;
        if (!l || !r)
            return l + r;
        if (height(l) > height(r) + 1) {
            auto [x, y] = open(l);
            return balance(x, cat(y, r));
        }
        if (height(r) > height(l) + 1) {
            auto [x, y] = open(r);
            return balance(cat(l, x), y);
        }
        return branch(l, r);
    }
    pair<int, int> split(int i, int k) {
        cuts++;
        assert(0 <= k && k <= width(i));
        if (!k)
            return {0, i};
        if (k == width(i))
            return {i, 0};
        auto [x, y] = open(i);
        int w = width(x);
        if (k == w)
            return {x, y};
        if (k < w) {
            auto [l, r] = split(x, k);
            return {l, cat(r, y)};
        }
        auto [l, r] = split(y, k - w);
        return {cat(x, l), r};
    }
    // Replace a leaf by its two parts. The left retains its handle.
    int fork(int root, int leaf, int offset, int fresh) {
        assert(height(leaf) == 1 && offset > 0 && offset < width(leaf));
        int p = a[leaf].p;
        a[leaf].m = offset;
        int now = branch(leaf, fresh), before = leaf;
        while (p > 0) {
            auto z = a[p];
            // The old parent is abandoned; neither of the new children
            // may have its freshly set parent link cleared by open().
            a[p] = {spare};
            spare = p;
            if (z.l == before)
                now = balance(now, z.r);
            else {
                assert(z.r == before);
                now = balance(z.l, now);
            }
            before = p;
            p = z.p;
            cuts++;
        }
        assert(before == root);
        return now;
    }
    int build(const vector<int> &v, int lo, int hi) {
        assert(lo < hi);
        if (lo + 1 == hi)
            return v[lo];
        int m = (lo + hi) / 2;
        return branch(build(v, lo, m), build(v, m, hi));
    }
    pair<int, int> locate(int t) const {
        int x = 0;
        up++;
        while (a[t].p > 0) {
            int p = a[t].p;
            up++;
            if (a[p].r == t)
                x += width(a[p].l);
            else
                assert(a[p].l == t);
            t = p;
        }
        assert(a[t].p < 0);
        return {~a[t].p, x};
    }
    pair<int, int> find(int t, int x) const {
        assert(0 <= x && x < width(t));
        down++;
        while (a[t].l) {
            int h = width(a[t].l);
            down++;
            if (x < h)
                t = a[t].l;
            else {
                x -= h;
                t = a[t].r;
            }
        }
        assert(a[t].h == 1 && a[t].e >= 0);
        return {a[t].e, x};
    }
    void collect(int t, vector<int> &out) const {
        if (a[t].l) {
            collect(a[t].l, out);
            collect(a[t].r, out);
        } else
            out.push_back(a[t].e);
    }
    int check(int t, int parent) const {
        auto v = a[t];
        assert(v.p == parent);
        if (v.h == 1) {
            assert(v.e >= 0 && v.m > 0);
            return 1;
        }
        int x = check(v.l, t), y = check(v.r, t);
        assert(abs(x - y) <= 1 && max(x, y) + 1 == v.h && width(v.l) + width(v.r) == v.m);
        return v.h;
    }
};
} // namespace local_split

namespace local_split {

struct Stats {
    int K = 0, V = 0, E = 0, m = 0;
    long long queries = 0, hops = 0, initial = 0, traced = 0, match = 0, newly = 0,
              duplicate = 0;
    long long smooth = 0, steps = 0, price = 0, headwalk = 0;
    int peak = 0, max_paid = 0;
    long long coverage = 0, released = 0;
};
struct Network {
    // Side 0 is incoming, side 1 outgoing.
    struct Edge {
        int leaf[2]{};
        bool pending = false, ready = false;
    };
    struct Vertex {
        int root[2]{};
        int word = 0;
    };

    vector<Edge> e;
    vector<Vertex> v;
    vector<int> free_edges;
    vector<int> jobs;
    vector<pair<int, int>> path, crossings;
    Forest t;
    Rules grammar;
    Stats z;
    int primary = -1, n;
    int width(int i) const { return t.width(v[i].root[0]); }
    int weight(int j) const { return t.width(e[j].leaf[0]); }
    int root(int i, int side, int u) {
        assert(u);
        v[i].root[side] = u;
        t.a[u].p = ~i;
        return u;
    }
    int new_edge(int w) {
        int j = e.size();
        Edge q;
        for (int s : {0, 1})
            q.leaf[s] = t.leaf(j, w);
        e.push_back(q);
        z.E++;
        return j;
    }
    void eligible(int j) {
        auto &q = e[j];
        if (j != primary && !q.ready && t.a[q.leaf[0]].p < 0 && t.a[q.leaf[1]].p < 0) {
            assert(!q.pending);
            q.ready = true;
            free_edges.push_back(j);
        }
    }
    Network(const Order &o, int p) : n(o.n) {
        int r = o.a.size();
        e.reserve(2 * r);
        v.reserve(2 * r);
        t.a.reserve(8 * r + 2);
        for (auto a : o.a)
            new_edge(a.w);
        int last = -1;
        vector<int> where;
        vector<array<vector<int>, 2>> arrays;
        for (int i : o.Y) {
            auto a = o.a[i];
            if (a.label != last) {
                last = a.label;
                v.push_back({{0, 0}, a.label});
                arrays.emplace_back();
                where.push_back(a.y);
            }
            arrays.back()[0].push_back(e[i].leaf[0]);
        }
        int s = 0;
        for (int i : o.X) {
            auto a = o.a[i];
            if (s + 1 < int(where.size()) && a.x == where[s + 1])
                s++;
            assert(s + 1 == int(where.size()) || a.x + a.w <= where[s + 1]);
            arrays[s][1].push_back(e[i].leaf[1]);
            if (a.x == p) {
                assert(a.w == 1);
                primary = i;
            }
        }
        assert(primary >= 0);
        z.V = v.size();
        z.m = n;
        for (int i = 0; i < z.V; i++)
            for (int j : {0, 1}) {
                auto &u = arrays[i][j];
                root(i, j, t.build(u, 0, u.size()));
            }
        for (int i = 0; i < r; i++)
            eligible(i);
    }
    // Return a lower bound in P_h or Q_h. The one-past width is infinity.
    int next(int i, int side, int offset, int h) {
        z.hops++;
        auto [j, d] = t.find(v[i].root[side], offset);
        if (!d)
            return offset;
        int remaining = weight(j) - d;
        if (h) {
            auto [b, q] = t.locate(e[j].leaf[side ^ 1]);
            int y = next(b, side, q + d, h - 1);
            assert(y >= q + d);
            return offset + min(remaining, y - q - d);
        }
        return offset + remaining;
    }
    void queue(int head) {
        if (!e[head].pending) {
            e[head].pending = true;
            jobs.push_back(head);
            z.newly++;
            z.peak = max(z.peak, int(jobs.size()));
        } else
            z.duplicate++;
    }
    void notify(int i, int x, int h) {
        while (true) {
            z.headwalk++;
            auto [j, d] = t.find(v[i].root[0], x);
            if (!d) {
                queue(j);
                return;
            }
            assert(h > 0);
            h--;
            auto [a, b] = t.locate(e[j].leaf[1]);
            i = a;
            x = b + d;
        }
    }
    void discover(int i) {
        int m = width(i);
        if (m == 1)
            return;
        for (int a = 0; a < z.K; a++) {
            int b = z.K - 1 - a;
            auto left = [&](int x) {
                if (x >= m)
                    return m;
                z.queries++;
                return next(i, 0, x, a);
            };
            auto right = [&](int x) {
                if (x >= m)
                    return m;
                z.queries++;
                return next(i, 1, x, b);
            };
            int x = left(1), y = right(1);
            while (x < m && y < m) {
                if (x < y)
                    x = left(y);
                else if (y < x)
                    y = right(x);
                else {
                    z.match++;
                    notify(i, x, a);
                    x = left(x + 1);
                    y = right(y + 1);
                }
            }
        }
    }
    bool trace(int head, bool initial) {
        auto [i, x] = t.locate(e[head].leaf[0]);
        assert(x > 0);
        path.clear();
        crossings.clear();
        for (int j = 0; j < z.K; j++) {
            if (initial)
                z.initial++;
            else
                z.traced++;
            path.push_back({i, x});
            auto [a, d] = t.find(v[i].root[1], x);
            if (!d)
                return true;
            if (j + 1 == z.K)
                break;
            crossings.push_back({a, d});
            auto [b, c] = t.locate(e[a].leaf[0]);
            i = b;
            x = c + d;
        }
        return false;
    }
    void open_edge(int id, int off) {
        int w = weight(id);
        assert(off > 0 && off < w);
        int j = new_edge(w - off);
        for (int s : {0, 1}) {
            int l = e[id].leaf[s];
            auto [i, x] = t.locate(l);
            int k = t.fork(v[i].root[s], l, off, e[j].leaf[s]);
            root(i, s, k);
        }
    }
    void separate(int id, int off) {
        assert(off > 0 && off < width(id));
        int j = v.size();
        v.push_back({{0, 0}, v[id].word});
        z.V++;
        for (int s : {0, 1}) {
            auto [x, y] = t.split(v[id].root[s], off);
            root(id, s, x);
            root(j, s, y);
        }
    }
    void refresh(int i) {
        for (int s : {0, 1}) {
            int x = v[i].root[s];
            if (t.height(x) == 1)
                eligible(t.a[x].e);
        }
    }
    void cut(int head) {
        assert(e[head].pending && free_edges.empty());
        e[head].pending = false;
        bool found = trace(head, false);
        if (!found)
            throw logic_error("queued path grew");
        int q = path.size();
        z.steps++;
        z.price += q;
        z.max_paid = max(z.max_paid, q);
        assert(q <= z.K && int(crossings.size()) == q - 1);
        int before = v.size();
        sort(crossings.rbegin(), crossings.rend());
        sort(path.rbegin(), path.rend());
        for (auto [i, x] : crossings)
            open_edge(i, x);
        for (auto [i, x] : path)
            separate(i, x);
        for (auto [i, x] : path)
            refresh(i);
        for (int i = before; i < int(v.size()); i++)
            refresh(i);
    }
    int smooth(int j) {
        auto &q = e[j];
        assert(j != primary && q.ready && !q.pending);
        q.ready = false;
        int u = ~t.a[q.leaf[1]].p, w = ~t.a[q.leaf[0]].p;
        assert(u >= 0 && w >= 0 && u != w && width(u) == width(w));
        int word = grammar.prod(v[w].word, v[u].word);
        v[u].word = word;
        root(u, 1, v[w].root[1]);
        v[w] = {};
        t.a[q.leaf[0]].p = t.a[q.leaf[1]].p = 0;
        z.V--;
        z.E--;
        z.m -= width(u);
        z.smooth++;
        return u;
    }
    struct NoCheck {
        void start(Network &) {}
        void glued(Network &, int) {}
        void split(Network &) {}
        void done(Network &) {}
    };
    template <class Check> void solve(int k, Check &audit) {
        assert(jobs.empty() && k > 0);
        z.K = k;
        // A continuous threshold increase is also allowed.
        audit.start(*this);
        for (int i = 0; i < int(e.size()); i++) {
            int leaf = e[i].leaf[0];
            if (t.a[leaf].p <= 0)
                continue;
            if (t.locate(leaf).second > 0 && trace(i, true))
                queue(i);
        }
        while (!free_edges.empty() || !jobs.empty()) {
            while (!free_edges.empty()) {
                int id = free_edges.back();
                free_edges.pop_back();
                int u = smooth(id);
                audit.glued(*this, u);
                discover(u);
            }
            if (!jobs.empty()) {
                int h = jobs.back();
                jobs.pop_back();
                cut(h);
                audit.split(*this);
            }
        }
        audit.done(*this);
        assert(z.newly == z.steps && z.price == z.traced && z.E >= z.V && z.m >= z.V);
    }
    void solve(int k) {
        NoCheck a;
        solve(k, a);
    }
    int root_word() const {
        if (z.m != 1)
            return 0;
        assert(z.V == 1 && z.E == 1);
        int u = ~t.a[e[primary].leaf[1]].p;
        assert(u >= 0 && grammar.len(v[u].word) == n);
        return v[u].word;
    }
    // Executable completion when a residual exists. This is allowed to
    // visit all remaining slots one by one. It is not used to find paths.
    vector<Byte> decode() const {
        if (int w = root_word())
            return grammar.emit(w, n);
        vector<int> pos(v.size(), -1), word(z.m), prev(z.m, -1);
        int k = 0;
        for (int i = 0; i < int(v.size()); i++)
            if (v[i].word) {
                pos[i] = k;
                for (int j = 0; j < width(i); j++)
                    word[k++] = v[i].word;
            }
        assert(k == z.m);
        for (int j = 0; j < int(e.size()); j++)
            if (t.a[e[j].leaf[0]].p) {
                auto [a, x] = t.locate(e[j].leaf[0]);
                auto [b, y] = t.locate(e[j].leaf[1]);
                for (int l = 0; l < weight(j); l++)
                    prev[pos[a] + x + l] = pos[b] + y + l;
            }
        auto [a, x] = t.locate(e[primary].leaf[1]);
        int p = pos[a] + x, u = p;
        vector<Byte> vout;
        vout.reserve(n);
        for (int i = 0; i < z.m; i++) {
            int w = word[u];
            auto v = grammar.emit(w, grammar.len(w));
            vout.insert(vout.end(), v.begin(), v.end());
            u = prev[u];
        }
        assert(u == p && int(vout.size()) == n);
        return vout;
    }
};
} // namespace local_split

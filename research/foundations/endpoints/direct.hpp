#pragma once
#include "../two-stacks/data.hpp"
// Ordered contacts. JoinStream is the two-stack engine with length as a parameter.

namespace stacks {
struct Wire {
    int u, v, w, label; // node or bitwise complement of the terminal address
};
struct Graph {
    int V = 0;
    vector<Wire> a;
    vector<int> X, Y;
    int add(int u, int v, int w, int label) {
        assert(w > 0 && (v >= 0 || u >= 0));
        assert(v < 0 || label > 0);
        int j = a.size();
        a.push_back({u, v, w, label});
        return j;
    }
    int maxwidth() const {
        int ans = 0;
        for (auto e : a)
            if (e.u >= 0 && e.v >= 0)
                ans = max(ans, e.w);
        return ans;
    }
    Graph split(int bound) const {
        Graph g;
        g.V = V;
        vector<int> first;
        for (auto e : a) {
            first.push_back(g.a.size());
            if (e.u >= 0 && e.v >= 0)
                while (e.w > bound) {
                    g.add(e.u, e.v, bound, e.label);
                    e.w -= bound;
                }
            g.a.push_back(e);
        }
        first.push_back(g.a.size());
        auto copy = [&](const vector<int> &a, vector<int> &b) {
            for (int i : a)
                for (int j = first[i]; j < first[i + 1]; j++)
                    b.push_back(j);
        };
        copy(X, g.X);
        copy(Y, g.Y);
        return g;
    }
    int verify() const {
        vector<int> w(V), y(V), a1(a.size(), 0), b1(a.size(), 0);
        int last = -1;
        for (int i : X) {
            auto e = a.at(i);
            assert(e.u >= 0 && e.u < V && e.u >= last);
            last = e.u;
            w[e.u] += e.w;
            a1[i]++;
        }
        last = -1;
        for (int i : Y) {
            auto e = a.at(i);
            assert(e.v >= 0 && e.v < V && e.v >= last);
            last = e.v;
            y[e.v] += e.w;
            b1[i]++;
        }
        for (int i = 0; i < int(a.size()); i++) {
            assert(a[i].w > 0 && a1[i] == (a[i].u >= 0) && b1[i] == (a[i].v >= 0));
            assert(a1[i] + b1[i] > 0);
        }
        assert(w == y);
        int W = 0;
        for (int t : w) {
            assert(t > 0);
            W += t;
        }
        return W;
    }
};

struct Stats {
    long long levels = 0, wires = 0, vertices = 0, contacts = 0, bad = 0, mass = 0, seeds = 0,
              smass = 0, meets = 0, pushes = 0, legs = 0, land = 0, turns = 0, scans = 0,
              spins = 0, closed = 0, transfers = 0, both = 0, volume = 0, pass = 0, units = 0;
    int laps = 0, deep = 0, peak = 0;
};
struct State {
    int to = -1, w = 0, first = -1, sibling = -1; // ordered children, last first
    int depth = 0, sum = 0;
    int born = -1, end = -1, head = -1, tail = -1; // linked orders of legs
};
struct Leg {
    int born, x, w, steps, len, bybirth = -1, bymeet = -1, lo = -1, hi = -1;
};
struct Part {
    int birth, x, w;
};
struct Hole {
    int meet, prior, w;
};
struct Stops {
    int seed = 0, meet = 0, id = -1;
};
template <class Metric> struct JoinStream {
    const Graph &g;
    const Metric &book;
    Stats &s;
    const vector<Stops> &stop;
    bool reverse;
    vector<State> a;
    vector<Leg> b;
    vector<Part> stack;
    vector<Hole> late;
    vector<Byte> seen;
    JoinStream(const Graph &g, const Metric &bk, Stats &s, const vector<Stops> &o, bool rev)
        : g(g), book(bk), s(s), stop(o), reverse(rev), a(g.a.size()), seen(g.a.size()) {}
    int weight(int j) const { return book.length(g.a[j].label); }
    int opens(int j) const {
        auto e = g.a[j];
        return (reverse ? e.v : e.u) < 0 ? e.w : stop[j].seed;
    }
    void add(int i, int j, int w) {
        assert(a[i].to < 0 && w > 0);
        a[i].to = j;
        a[i].w = w;
        a[i].sibling = a[j].first;
        a[j].first = i;
    }
    void origin(int i) {
        auto &z = a[b[i].born];
        if (z.end < 0)
            z.born = i;
        else {
            assert(b[z.end].x + b[z.end].w == b[i].x);
            b[z.end].bybirth = i;
        }
        z.end = i;
    }
    int make(int from, int m, int x, int w, int extra = 0, int cost = 0) {
        int i = b.size();
        int d = a[from].depth - a[m].depth + extra;
        int len = a[from].sum - a[m].sum + cost;
        assert(d >= 0 && len >= 0 && w > 0 && x >= 0 && x + w <= opens(from));
        b.push_back({from, x, w, d, len}); // len excludes the meeting
        return i;
    }
    void push(int j, int depth, int sum) {
        assert(seen[j] != 2);
        seen[j] = 2;
        auto &z = a[j];
        z.depth = depth;
        z.sum = sum;
        int w = opens(j);
        if (w) {
            stack.push_back({j, 0, w});
            s.pushes++;
        }
        s.peak = max(s.peak, int(stack.size()));
        s.deep = max(s.deep, depth);
    }
    void close(int m) {
        int d = stop[m].meet;
        State &z = a[m];
        while (d) {
            assert(!stack.empty());
            auto &t = stack.back();
            int w = min(d, t.w);
            if (t.birth < 0) {
                late.push_back({m, z.tail, w});
                s.land++;
            } else {
                int i = make(t.birth, m, t.x, w);
                if (z.tail < 0)
                    z.head = i;
                else
                    b[z.tail].bymeet = i;
                z.tail = i;
                origin(i);
            }
            t.x += w;
            t.w -= w;
            d -= w;
            if (!t.w)
                stack.pop_back();
        }
    }
    void tree(int root, bool cycle) {
        assert(stack.empty());
        late.clear();
        int parent = root, child = a[root].first;
        push(root, 0, 0);
        while (true) {
            if (child >= 0) {
                if (child == root) {
                    assert(cycle);
                    stack.push_back({-1, 0, a[root].w});
                    child = a[child].sibling;
                } else {
                    push(child, a[parent].depth + 1, a[parent].sum + weight(child));
                    parent = child;
                    child = a[parent].first;
                }
            } else {
                close(parent);
                if (parent == root)
                    break;
                child = a[parent].sibling;
                parent = a[parent].to;
            }
        }
        if (!cycle) {
            assert(late.empty() && stack.empty());
            return;
        }
        int N = a[root].w, q = 0;
        for (auto v : late)
            q += v.w;
        assert(q <= N);
        if (!q) {
            assert(stack.size() == 1 && stack[0].birth < 0 && stack[0].w == N);
            s.closed++;
            stack.clear();
            return;
        }
        int period = 1 + a[a[root].to].depth;
        int sum = weight(root) + a[a[root].to].sum;
        int idx = int(stack.size()) - 1, zero = 0;
        if (q < N) {
            assert(stack[idx].birth < 0 && stack[idx].w == N - q);
            idx--;
        }
        int first = idx;
        auto next = [&](int pos) {
            if (pos < zero) {
                idx = first;
                zero = 0;
            }
            while (pos >= zero + stack[idx].w) {
                zero += stack[idx].w;
                idx--;
                s.scans++;
                assert(idx >= 0);
            }
        };
        int i0 = b.size(), cut = N % q, i1 = i0, t = 0;
        for (auto h : late) {
            int &where = h.prior < 0 ? a[h.meet].head : b[h.prior].bymeet;
            int prior = h.prior, after = where;
            while (h.w) {
                int k = (N - 1 - t) / q;
                int pos = t + k * q - (N - q);
                assert(pos >= 0 && pos < q);
                next(pos);
                auto z = stack[idx];
                assert(z.birth >= 0);
                int w = min(h.w, zero + z.w - pos);
                int i =
                    make(z.birth, h.meet, z.x + pos - zero, w, (k + 1) * period, (k + 1) * sum);
                if (prior < 0)
                    a[h.meet].head = i;
                else
                    b[prior].bymeet = i;
                b[i].bymeet = after;
                prior = i;
                t += w;
                h.w -= w;
                if (t == cut)
                    i1 = b.size();
                s.spins++;
                s.laps = max(s.laps, k + 1);
            }
        }
        assert(t == q);
        for (int i = i1; i < int(b.size()); i++)
            origin(i);
        for (int i = i0; i < i1; i++)
            origin(i);
        stack.clear();
    }
    void solve() {
        int n = a.size();
        for (int i = 0; i < n; i++)
            if (a[i].to < 0)
                tree(i, false);
        for (int i = 0; i < n; i++)
            if (!seen[i]) {
                int j = i;
                while (!seen[j]) {
                    seen[j] = 1;
                    j = a[j].to;
                    assert(j >= 0);
                }
                assert(seen[j] == 1);
                int root = j;
                for (int k = a[j].to; k != j; k = a[k].to)
                    if (a[k].w < a[root].w)
                        root = k;
                s.turns++;
                tree(root, true);
            }
        s.legs += b.size();
        for (int i = 0; i < n; i++) {
            int w = 0;
            for (int j = a[i].born; j >= 0; j = b[j].bybirth) {
                assert(b[j].x == w);
                w += b[j].w;
            }
            assert(w == opens(i));
            w = 0;
            for (int j = a[i].head; j >= 0; j = b[j].bymeet)
                w += b[j].w;
            assert(w == stop[i].meet);
        }
    }
    void arrange(vector<int> &ids) const {
        for (int i = 0; i < int(a.size()); i++)
            if (stop[i].seed) {
                for (int j = a[i].born; j >= 0; j = b[j].bybirth) {
                    assert(b[j].lo >= 0 && b[j].lo < b[j].hi);
                    for (int k = b[j].lo; k < b[j].hi; k++)
                        ids.push_back(k);
                }
            }
    }
};

} // namespace stacks

namespace spans {
using namespace stacks;
using U = uint64_t;
struct Job {
    int dst, src, len, kind;
    static constexpr U mask = (U(1) << 20) - 1;
    enum { COPY = 0, TEXT = 1, UP = 2, DOWN = 3 };
    U pack() const {
        assert(len > 0 && min(dst, src) >= 0 && max({len, dst, src}) <= int(mask) &&
               0 <= kind && kind <= 3);
        return U(dst) | U(src) << 20 | U(len) << 40 | U(kind) << 60;
    }
    static Job decode(U u) {
        return {int(u & mask), int(u >> 20 & mask), int(u >> 40 & mask), int(u >> 60)};
    }
};
struct Program {
    int n;
    vector<Byte> literals;
    vector<U> jobs;
    explicit Program(int n) : n(n) { assert(n <= int(Job::mask)); }
    size_t bytes() const { return literals.size() + jobs.size() * 8; }
    template <class F> void slices(F f) const {
        for (U u : jobs) {
            auto [d, s, n, t] = Job::decode(u);
            if (t < 2) {
                f(d, s, n, t);
                continue;
            }
            int built = s;
            while (n) {
                int w = min(n, built);
                assert(built > 0);
                if (t == Job::UP) {
                    f(d, d - built, w, 0);
                    d += w;
                } else {
                    f(d - w, d + built - w, w, 0);
                    d -= w;
                }
                n -= w;
                built += w;
            }
        }
    }
    void audit() const {
        vector<char> seen(n);
        slices([&](int d, int s, int k, int type) {
            assert(d >= 0 && d + k <= n && s >= 0 &&
                   s + k <= (type ? int(literals.size()) : n));
            for (int i = s; i < s + k && !type; i++)
                assert(seen[i]);
            for (int i = d; i < d + k; i++) {
                assert(!seen[i]);
                seen[i] = 1;
            }
        });
        assert(find(seen.begin(), seen.end(), char(0)) == seen.end());
    }
    void write(Byte *dst) const {
        slices([&](int d, int s, int k, int type) {
            memcpy(dst + d, (type ? literals.data() : dst) + s, k);
        });
    }
    vector<Byte> emit() const {
        vector<Byte> v(n);
        write(v.data());
        return v;
    }
};

} // namespace spans

// The marked single-lap case. Every rightmost child lies on a rightmost
// parent. Only lengths, representatives and right-end contacts survive.
namespace boundary {
using namespace stacks;
using spans::Job;
using spans::Program;
struct Counts {
    int length(int x) const { return x; }
};
struct Cell {
    int len;
    int f = -1, b = -1;       // tie encoded by ~f in edge, not in these indices
    int head = -1, tail = -1; // last departing and arriving parent
    bool equal = false;
};
struct Transfer {
    int u, v, front, back;
    int len() const { return front + back; }
};
struct Layer {
    vector<Cell> a;
    vector<Transfer> t;
    int input = -1, output = -1;
    explicit Layer(int n) : a(n) {}
    Graph route(const Graph &g, Stats &s) {
        int n = a.size(), q = 0;
        vector<Stops> stop(n);
        Counts c;
        JoinStream<Counts> f(g, c, s, stop, false), b(g, c, s, stop, true);
        s.wires += n;
        s.levels++;
        int p = 0, h = 0, x = 0, y = 0;
        while (x < int(g.X.size())) {
            int i = g.Y[y], j = g.X[x];
            int m = g.a[i].w - p, d = g.a[j].w - h, w = min(m, d);
            if (m <= d) {
                f.add(i, j, w);
                a[i].equal = m == d;
            } else
                b.add(j, i, w);
            if (w == m) {
                y++;
                p = 0;
            } else
                p += w;
            if (w == d) {
                x++;
                h = 0;
            } else
                h += w;
            s.contacts++;
        }
        assert(y == int(g.Y.size()));
        for (int i = 0; i < n; i++) {
            int m = f.a[i].w, d = b.a[i].w, w = g.a[i].w, r = min(m, d);
            if (g.a[i].u < 0) {
                assert(w == 1 && input < 0);
                input = i;
            }
            if (g.a[i].v < 0) {
                assert(w == 1 && output < 0);
                output = i;
            }
            stop[i] = {r, w - max(m, d), r ? q++ : -1};
            a[i].f = f.a[i].to;
            a[i].b = b.a[i].to;
            a[i].len = g.a[i].label;
        }
        s.seeds += q;
        assert(input >= 0 && output >= 0);
        f.solve();
        b.solve();
        Graph r;
        r.V = q;
        auto record = [](Leg &l, int id) {
            if (l.lo == -1)
                l.lo = id;
            else
                assert(l.hi == id);
            l.hi = id + 1;
        };
        for (int k = 0; k < n; k++) {
            int i = f.a[k].head, j = b.a[k].head;
            p = h = 0;
            while (i >= 0) {
                assert(j >= 0);
                auto &l = f.b[i], &z = b.b[j];
                int w = min(l.w - p, z.w - h), u = l.born, v = z.born;
                int U = u == input ? ~0 : stop[u].id, V = v == output ? ~0 : stop[v].id;
                int F = l.len + a[k].len, R = z.len - ((z.steps && V >= 0) ? a[v].len : 0);
                assert(F > 0 && R >= 0);
                int id = t.size();
                t.push_back({u, v, F, R});
                if (l.x + p + w == f.opens(u)) {
                    assert(a[u].head < 0);
                    a[u].head = id;
                }
                if (z.x + h + w == b.opens(v)) {
                    assert(a[v].tail < 0);
                    a[v].tail = id;
                }
                if (U < 0 && V < 0) {
                    assert(q == 0 && id == 0 && w == 1);
                } else {
                    int m = r.add(U, V, w, F + R);
                    assert(m == id);
                    if (U >= 0)
                        record(l, m);
                    if (V >= 0)
                        record(z, m);
                }
                p += w;
                h += w;
                if (p == l.w) {
                    p = 0;
                    i = l.bymeet;
                }
                if (h == z.w) {
                    h = 0;
                    j = z.bymeet;
                }
            }
            assert(j < 0 && !p && !h);
        }
        f.arrange(r.X);
        b.arrange(r.Y);
        assert(q || t.size() == 1);
        return r;
    }
};
struct Data {
    int n;
    vector<Layer> layers;
    vector<Byte> letters;
    Stats s;
    Data(Graph g, int n) : n(n) {
        letters.resize(g.a.size());
        for (int i = 0; i < int(g.a.size()); i++) {
            int c = g.a[i].label;
            letters[i] = Byte(c - 1);
            g.a[i].label = c > 0;
        }
        while (g.V) {
            layers.emplace_back(g.a.size());
            g = layers.back().route(g, s);
        }
        assert(layers.back().t.size() == 1 && layers.back().t[0].len() == n);
    }
};
struct Count {
    long long literals = 0, chains = 0, strict = 0, major = 0, F = 0, B = 0, other = 0, C = 0,
              cycle = 0, maxperiod = 0, turn = 0, prefix = 0, ends = 0;
};
// In chronological f coordinates, a transfer starts at x and ends at x+len.
// All offsets in the final buffer are reversed once, when issuing commands.
struct Fill {
    Program p;
    int n;
    Count s;
    explicit Fill(int n) : p(n), n(n) {}
    void copy(int d, int a, int w) {
        assert(w > 0 && min(d, a) >= 0 && max(d, a) + w <= n && abs(d - a) >= w);
        p.jobs.push_back(Job{n - d - w, n - a - w, w, Job::COPY}.pack());
    }
    void repeat(bool up, int edge, int period, int w) {
        assert(period > 0 && w > 0);
        p.jobs.push_back(Job{n - edge, period, w, up ? Job::UP : Job::DOWN}.pack());
        s.turn++;
    }
    void text(int start, int first) {
        int w = int(p.literals.size()) - first;
        if (!w)
            return;
        reverse(p.literals.begin() + first, p.literals.end());
        p.jobs.push_back(Job{n - start - w, first, w, Job::TEXT}.pack());
        s.literals += w;
        s.chains++;
    }
};
struct Piece {
    int d = 0, src = 0, w = 0, seed = 0, parent = -1;
};
template <bool up> void solve(const vector<Piece> &a, Fill &z) {
    vector<uint8_t> state(a.size());
    vector<int> st;
    constexpr int delta = up ? -1 : 1;
    auto run = [&](int d, int s, int n) { z.copy(up ? d - n : d, up ? s - n : s, n); };
    for (int i = 0; i < int(a.size()); i++) {
        if (!a[i].w || state[i])
            continue;
        int j = i;
        st.clear();
        while (j >= 0 && !state[j]) {
            auto r = a[j];
            assert(r.w > 0 && r.seed > 0);
            st.push_back(j);
            state[j] = 1;
            if (r.w <= r.seed)
                j = -1;
            else {
                assert(r.parent >= 0 && a[r.parent].w >= r.w - r.seed);
                assert(r.src + delta * r.seed == a[r.parent].d);
                j = r.parent;
            }
        }
        if (j >= 0 && state[j] == 1) {
            int d = a[j].d, w = a[j].w, t = j, done = 0;
            z.s.cycle++;
            do {
                auto r = a[t];
                int n = min(w - done, r.seed);
                run(d + delta * done, r.src, n);
                done += n;
                t = r.parent;
                z.s.C++;
            } while (done < w && t != j);
            z.s.maxperiod = max(z.s.maxperiod, (long long)done);
            if (done < w)
                z.repeat(up, d + delta * done, done, w - done);
            state[j] = 2;
        }
        while (!st.empty()) {
            int h = st.back();
            st.pop_back();
            if (state[h] == 2)
                continue;
            auto r = a[h];
            run(r.d, r.src, r.w);
            state[h] = 2;
        }
    }
}
struct Locations {
    vector<int> a;
    explicit Locations(int n) : a(n, -1) {}
};
struct Construction {
    const Data &v;
    Fill z;
    vector<Locations> where;
    explicit Construction(const Data &v) : v(v), z(v.n) {
        for (auto &a : v.layers)
            where.emplace_back(a.a.size());
        where.emplace_back(1);
        where.back().a[0] = 0;
        for (int i = int(v.layers.size()) - 1; i >= 0; i--)
            locate(i);
        for (int i = 0; i < int(v.layers.size()); i++)
            finish(i);
    }
    void locate(int k) {
        auto &g = v.layers[k];
        auto &dst = where[k].a, &next = where[k + 1].a;
        for (int u = 0; u < int(g.a.size()); u++) {
            int id = g.a[u].head;
            if (id < 0)
                continue;
            int pos = next[id], j = u, base = pos;
            int old = z.p.literals.size();
            while (true) {
                auto c = g.a[j];
                assert(dst[j] < 0);
                dst[j] = pos;
                if (!k && c.len)
                    z.p.literals.push_back(v.letters[j]);
                pos += c.len;
                if (!c.equal)
                    break;
                j = c.f;
            }
            if (!k)
                z.text(base, old);
        }
        int vout = g.output;
        if (dst[vout] < 0) {
            dst[vout] = v.n - g.a[vout].len;
            if (!k && g.a[vout].len) {
                int i = z.p.literals.size();
                z.p.literals.push_back(v.letters[vout]);
                z.text(dst[vout], i);
            }
        }
        for (int j = 0; j < int(g.a.size()); j++) {
            auto e = g.a[j];
            assert(dst[j] >= 0);
            if (e.tail >= 0) {
                auto t = g.t[e.tail];
                int right = next[e.tail] + t.len();
                assert(dst[j] + (j == vout ? e.len : 0) == right);
            }
        }
    }
    void finish(int k) {
        auto &g = v.layers[k];
        auto &dst = where[k].a, &next = where[k + 1].a;
        int n = g.a.size();
        vector<int> end(n, -1), root(n, -1);
        for (int i = 0; i < n; i++)
            if (g.a[i].head >= 0) {
                int j = i;
                while (true) {
                    root[j] = i;
                    if (!g.a[j].equal)
                        break;
                    j = g.a[j].f;
                }
                end[i] = dst[j] + g.a[j].len;
            }
        vector<Piece> f(n), b(n);
        for (int i = 0; i < n; i++) {
            auto c = g.a[i];
            if (c.head >= 0) {
                int d = end[i], t = i;
                while (g.a[t].equal)
                    t = g.a[t].f;
                int w = dst[i] + g.t[c.head].front - d;
                assert(w >= 0);
                if (w) {
                    int j = g.a[t].f;
                    assert(j >= 0 && root[j] >= 0);
                    int r = root[j];
                    f[i] = {d, dst[j], w, end[r] - dst[j], r};
                    z.s.F++;
                    z.s.prefix += w;
                }
            }
            if (c.tail >= 0 && c.b >= 0) {
                int w = g.t[c.tail].back - (i == g.output ? c.len : 0);
                assert(w >= 0);
                if (w) {
                    int j = c.b;
                    b[i] = {dst[i], dst[j] + g.a[j].len, w, g.a[j].len, j};
                    z.s.B++;
                    z.s.ends += w;
                }
            }
        }
        solve<false>(f, z);
        solve<true>(b, z);
        for (int id = 0; id < int(g.t.size()); id++) {
            auto h = g.t[id];
            int pos = next[id];
            if (g.a[h.u].head != id) {
                assert(g.a[h.u].head >= 0 && h.front <= g.t[g.a[h.u].head].front);
                z.copy(pos, dst[h.u], h.front);
                z.s.other++;
            }
            if (h.back && g.a[h.v].tail != id) {
                assert(g.a[h.v].tail >= 0 && h.back <= g.t[g.a[h.v].tail].back &&
                       h.v != g.output);
                z.copy(pos + h.front, dst[h.v] - h.back, h.back);
                z.s.other++;
            }
        }
    }
};
} // namespace boundary

// Carried values below T bytes. Only longer words may retain an address.
namespace large {
using namespace stacks;
using boundary::Layer;
using spans::Job;
using spans::Program;
struct Pos {
    int id = -1, at = 0;
    Pos operator+(int d) const { return {id, at + d}; }
    bool operator==(const Pos &) const = default;
};
struct Parent {
    Pos link;
    int size;
};
struct Literal {
    Pos d;
    int src, len;
};
struct Action {
    Pos d, s;
    int w, sign;
};
struct Extension {
    int offset = 0, len = 0, seed = 0, parent = -1;
    Pos source;
};
struct Tallies {
    long long big = 0, shorts = 0, active = 0, smallseeds = 0, crosses = 0, extra = 0,
              saved = 0, aliases = 0, free = 0, mixed = 0, cycles = 0, periods = 0;
};
struct Pattern {
    int n, master = -1;
    vector<Parent> a;
    vector<Literal> l;
    vector<Byte> pool;
    vector<Action> c;
    Tallies stats;
    explicit Pattern(int n) : n(n) {}
    void done(int first) {}
    int name(int size) {
        int i = a.size();
        a.push_back({{}, size});
        return i;
    }
    void assign(int i, Pos b) {
        assert(i >= 0 && b.id > i && a[i].link.id < 0 && b.at >= 0 &&
               b.at + a[i].size <= a[b.id].size);
        a[i].link = b;
    }
    template <class U> void text(Pos p, U u, int k, bool rev) {
        if (!k)
            return;
        assert(p.id >= 0 && p.at >= 0 && p.at + k <= a[p.id].size && k <= int(sizeof(U)));
        int v = pool.size();
        pool.resize(v + k);
        if (!rev)
            memcpy(pool.data() + v, &u, k);
        else
            for (int j = 0; j < k; j++) {
                pool[v + k - 1 - j] = Byte(u);
                u >>= 8;
            }
        if (!l.empty() && l.back().d + l.back().len == p) {
            l.back().len += k;
        } else
            l.push_back({p, v, k});
    }
    void move(Pos d, Pos s, int len) {
        assert(d.id >= 0 && s.id >= 0 && d.at >= 0 && d.at + len <= a[d.id].size && len > 0);
        c.push_back({d, s, len, 0});
    }
    void power(Pos d, int period, int len, int dir) {
        assert(d.id >= 0 && period > 0 && len > 0);
        c.push_back({d, {-1, period}, len, dir});
        stats.periods++;
    }
    size_t weight() const {
        return a.size() * sizeof(Parent) + l.size() * sizeof(Literal) + pool.size() +
               c.size() * sizeof(Action);
    }
    vector<int> positions() const {
        vector<int> loc(a.size());
        assert(master == int(a.size()) - 1 && a.back().size == n);
        for (int i = master - 1; i >= 0; i--) {
            auto p = a[i].link;
            assert(p.id > i);
            loc[i] = loc[p.id] + p.at;
        }
        return loc;
    }
    Program resolve() const {
        Program p(n);
        auto loc = positions();
        auto inv = [&](Pos q) { return n - loc[q.id] - q.at; };
        p.literals.resize(pool.size());
        p.jobs.reserve(l.size() + c.size());
        for (auto [d, x, k] : l) {
            reverse_copy(pool.data() + x, pool.data() + x + k, p.literals.data() + x);
            p.jobs.push_back(Job{inv(d) - k, x, k, Job::TEXT}.pack());
        }
        for (auto [d, s, k, dir] : c) {
            if (dir)
                p.jobs.push_back(Job{inv(d), s.at, k, dir < 0 ? Job::UP : Job::DOWN}.pack());
            else
                p.jobs.push_back(Job{inv(d) - k, inv(s) - k, k, Job::COPY}.pack());
        }
        return p;
    }
};
template <int T, class Collector = Pattern> struct Builder {
    static_assert(1 <= T && T <= 16);
    using U = conditional_t<(T <= 8), uint64_t, __uint128_t>;
    struct Token {
        U v = 0;
        int id = -1;
    };
    Collector h;
    Stats stats;
    explicit Builder(Graph g, int n) : h(n) {
        vector<Token> val(g.a.size());
        for (int i = 0; i < int(val.size()); i++) {
            int c = g.a[i].label;
            g.a[i].label = c > 0;
            if (c > 0)
                val[i] = {U(c - 1), -1};
        }
        while (g.V) {
            Layer u(g.a.size());
            auto next = u.route(g, stats);
            Work step(h, u, val);
            val = step.apply(next.V == 0);
            g = std::move(next);
        }
        assert(val.size() == 1 && val[0].id >= 0);
        h.master = val[0].id;
    }
    static U mask(int k) {
        if (k == 0)
            return 0;
        return k >= int(sizeof(U)) ? ~U(0) : (U(1) << (8 * k)) - 1;
    }
    static U rev(U x, int k) {
        assert(k >= 0 && k < int(sizeof(U)) + 1);
        if (!k)
            return 0;
        if constexpr (sizeof(U) == 8)
            return U(__builtin_bswap64(x)) >> ((8 - k) * 8);
        else {
            U a = __builtin_bswap64(uint64_t(x));
            U b = __builtin_bswap64(uint64_t(x >> 64));
            return ((a << 64) | b) >> ((16 - k) * 8);
        }
    }
    struct Work {
        Collector &h;
        const Layer &g;
        const vector<Token> &old;
        int n, m;
        vector<Token> y;
        vector<U> F, B;
        vector<Pos> pt;
        vector<int> tail, group;
        vector<Extension> forward, back;
        explicit Work(Collector &h, const Layer &g, const vector<Token> &v)
            : h(h), g(g), old(v), n(g.a.size()), m(g.t.size()), y(m), F(n), B(n), pt(n),
              tail(n, -1), group(n, -1), forward(m), back(m) {}
        // x is one point on a deterministic contact function. Only prefixes
        // ending before the first large token can be requested.
        template <bool up> void cache(vector<U> &z) {
            auto next = [&](int x) { return up ? g.a[x].b : g.a[x].f; };
            auto put = [&](int x, U b) {
                int l = g.a[x].len;
                if (l >= T)
                    return U(0);
                U w = old[x].v;
                return ((up ? rev(w, l) : w) & mask(l)) | (b << (8 * l));
            };
            vector<int> st;
            vector<Byte> seen(n);
            for (int i = 0; i < n; i++)
                if (!seen[i]) {
                    int j = i;
                    st.clear();
                    while (j >= 0 && !seen[j]) {
                        seen[j] = 1;
                        st.push_back(j);
                        j = next(j);
                    }
                    U v = 0;
                    if (j >= 0 && seen[j] == 1) {
                        int q = j;
                        int r[T];
                        for (int k = 0; k < T; k++) {
                            r[k] = q;
                            q = next(q);
                        }
                        for (int k = T - 1; k >= 0; k--)
                            v = put(r[k], v);
                    } else if (j >= 0)
                        v = z[j];
                    for (auto it = st.rbegin(); it != st.rend(); ++it) {
                        j = *it;
                        seen[j] = 2;
                        z[j] = v = put(j, v);
                    }
                }
        }
        U back_value(int v, int len) const {
            if (!len)
                return U(0);
            int j = v == g.output ? v : g.a[v].b;
            assert(j >= 0 && len < T);
            return rev(B[j], len);
        }
        void names(bool last) {
            if constexpr (T > 1) {
                cache<false>(F);
                cache<true>(B);
            }
            for (int i = 0; i < m; i++) {
                auto t = g.t[i];
                if (t.len() >= T || last) {
                    y[i].id = h.name(t.len());
                    h.stats.big++;
                } else {
                    y[i].v =
                        (F[t.u] & mask(t.front)) | (back_value(t.v, t.back) << (8 * t.front));
                    h.stats.shorts++;
                }
            }
        }
        void child(int j, Pos p) {
            int w = g.a[j].len;
            if (!w)
                return;
            if (old[j].id >= 0)
                h.assign(old[j].id, p);
            else {
                assert(w <= T);
                h.text(p, old[j].v, w, false);
                h.stats.smallseeds += w;
            }
        }
        void index() {
            for (int j = 0; j < n; j++)
                if (g.a[j].head >= 0) {
                    int e = g.a[j].head;
                    if (y[e].id < 0)
                        continue;
                    int i = j, u = 0;
                    for (;;) {
                        pt[i] = {y[e].id, u};
                        group[i] = e;
                        u += g.a[i].len;
                        if (!g.a[i].equal)
                            break;
                        i = g.a[i].f;
                    }
                    tail[j] = i;
                    assert(u <= g.t[e].front);
                }
        }
        Pos at(int i, int k = 0) const {
            assert(i >= 0 && y[i].id >= 0);
            return {y[i].id, k};
        }
        void start(int i) {
            auto t = g.t[i];
            int u = t.u;
            if (g.a[u].head != i) {
                if (t.front < T)
                    h.text(at(i), F[u], t.front, false);
                else {
                    h.move(at(i), pt[u], t.front);
                    h.stats.aliases++;
                }
                return;
            }
            int k = u;
            for (;;) {
                child(k, pt[k]);
                if (!g.a[k].equal)
                    break;
                k = g.a[k].f;
            }
            int s = pt[k].at + g.a[k].len, w = t.front - s;
            assert(w >= 0);
            if (!w)
                return;
            int j = g.a[k].f;
            assert(j >= 0);
            if (w < T)
                h.text(at(i, s), F[j], w, false);
            else {
                int p = group[j];
                assert(p >= 0 && pt[j].id >= 0);
                int q = tail[g.t[p].u], seed = pt[q].at + g.a[q].len - pt[j].at;
                assert(seed > 0);
                forward[i] = {s, w, seed, p, pt[j]};
            }
        }
        void end(int i) {
            auto t = g.t[i];
            if (!t.back)
                return;
            int v = t.v;
            auto z = g.a[v];
            if (z.tail != i) {
                if (t.back < T)
                    h.text(at(i, t.front), back_value(v, t.back), t.back, false);
                else {
                    int p = z.tail;
                    h.move(at(i, t.front), at(p, g.t[p].len() - t.back), t.back);
                    h.stats.aliases++;
                }
                return;
            }
            int w = t.back, edge = t.len();
            if (v == g.output) {
                edge -= z.len;
                w -= z.len;
            }
            assert(w >= 0);
            if (w) {
                int j = z.b;
                assert(j >= 0);
                int k = g.a[j].len, d = g.a[j].tail;
                if (w < T)
                    h.text(at(i, t.front), B[j], w, true);
                else if (pt[j].id >= 0) {
                    back[i] = {edge, w, k, d, pt[j] + k};
                } else if (d >= 0 && y[d].id >= 0) {
                    back[i] = {edge, w, k, d, at(d, g.t[d].len() + k)};
                    h.stats.crosses++;
                } else {
                    // The whole source lies in two short neighbouring words.
                    assert(w > k && w - k < T && k < T && g.a[j].b >= 0);
                    int x = w - k;
                    h.text(at(i, t.front), B[g.a[j].b], x, true);
                    h.text(at(i, t.front + x), old[j].v, k, false);
                    h.stats.extra += w;
                    h.stats.mixed++;
                }
            }
            if (v == g.output)
                child(v, at(i, edge));
        }
        template <int dir> void schedule(const vector<Extension> &a) {
            vector<Byte> seen(m);
            vector<int> st;
            auto run = [&](Pos d, Pos s, int w) {
                int h0 = dir == 1 ? 0 : -w;
                h.move(d + h0, s + h0, w);
            };
            for (int i = 0; i < m; i++)
                if (a[i].len && !seen[i]) {
                    int j = i;
                    st.clear();
                    while (j >= 0 && !seen[j]) {
                        auto c = a[j];
                        seen[j] = 1;
                        st.push_back(j);
                        j = c.seed >= c.len ? -1 : c.parent;
                        if (j >= 0 && !a[j].len)
                            j = -1;
                    }
                    if (j >= 0 && seen[j] == 1) {
                        h.stats.cycles++;
                        int q = j, w = a[j].len, n = 0;
                        auto d = at(j, a[j].offset);
                        do {
                            int k = min(w - n, a[q].seed);
                            run(d + dir * n, a[q].source, k);
                            q = a[q].parent;
                            n += k;
                        } while (n < w && q != j);
                        if (n < w)
                            h.power(d + dir * n, n, w - n, dir);
                        seen[j] = 2;
                    }
                    while (!st.empty()) {
                        int k = st.back();
                        st.pop_back();
                        if (seen[k] == 2)
                            continue;
                        auto c = a[k];
                        run(at(k, c.offset), c.source, c.len);
                        seen[k] = 2;
                    }
                }
        }
        vector<Token> apply(bool last) {
            names(last);
            index();
            int first = h.c.size();
            for (int i = 0; i < m; i++)
                if (y[i].id >= 0) {
                    start(i);
                    end(i);
                }
            int mid = h.c.size();
            schedule<1>(forward);
            schedule<-1>(back);
            rotate(h.c.begin() + first, h.c.begin() + mid, h.c.end());
            h.done(first);
            return std::move(y);
        }
    };
};
} // namespace large

namespace literal {
using spans::Job;
using spans::Program;
using U = uint64_t;
struct Plan {
    int n, k;
    vector<Byte> stream;
    vector<unsigned> runs;
    vector<U> copies;
    static constexpr unsigned mask = (1 << 20) - 1;
    Plan(int n, int k) : n(n), k(k) {}
    Plan(const Program &p, const vector<Byte> &full, int k) : n(p.n), k(k) {
        vector<uint8_t> literal(n, 1);
        p.slices([&](int d, int s, int l, int type) {
            if (!type && l >= k) {
                fill_n(literal.data() + d, l, 0);
                copies.push_back(Job{d, s, l, 0}.pack());
            }
        });
        for (int i = 0; i < n;) {
            if (!literal[i]) {
                i++;
                continue;
            }
            int j = i;
            while (i < n && literal[i] && i - j < 4095)
                i++;
            runs.push_back(unsigned(j) | (unsigned(i - j) << 20));
            stream.insert(stream.end(), full.begin() + j, full.begin() + i);
        }
        stream.resize(stream.size() + 32);
    }
    size_t bytes() const { return stream.size() + 4 * runs.size() + 8 * copies.size(); }
    size_t amount() const { return stream.size() - 32; }
    template <int L> static void small(Byte *a, const Byte *b, int r) {
        memcpy(a, b, L);
        memcpy(a + r - L, b + r - L, L);
    }
    template <int K> static void swim(Byte *a, const Byte *b, int r) {
        if (K < 2 && r < 2) {
            *a = *b;
            return;
        }
        if (K < 4 && r < 4)
            return small<2>(a, b, r);
        if (K < 8 && r < 8)
            return small<4>(a, b, r);
        if (K < 16 && r < 16)
            return small<8>(a, b, r);
        if (K < 32 && r < 32)
            return small<16>(a, b, r);
        int i = 0;
        for (; i < r - 32; i += 32)
            memcpy(a + i, b + i, 32);
        memcpy(a + r - 32, b + r - 32, 32);
    }
    template <int K> void write(Byte *dst, bool exact = false) const {
        const Byte *s = stream.data();
        for (unsigned v : runs) {
            int d = v & mask, l = v >> 20;
            if (l <= 32 && d <= n - 32 && !exact)
                memcpy(dst + d, s, 32);
            else
                memcpy(dst + d, s, l);
            s += l;
        }
        assert(s - stream.data() + 32 == ptrdiff_t(stream.size()));
        for (auto q : copies) {
            int d = q & mask, s = (q >> 20) & mask, l = q >> 40;
            if (exact)
                memcpy(dst + d, dst + s, l);
            else
                swim<K>(dst + d, dst + s, l);
        }
    }
    void emit(Byte *dst, bool exact = false) const {
        switch (k) {
        case 1:
            write<1>(dst, exact);
            break;
        case 4:
            write<4>(dst, exact);
            break;
        case 8:
            write<8>(dst, exact);
            break;
        case 16:
            write<16>(dst, exact);
            break;
        default:
            assert(k >= 32);
            write<32>(dst, exact);
            break;
        }
    }
};
} // namespace literal

namespace tiles {
using namespace large;
// The global list is ordered in forward text direction, the reverse of f.
// Each tile has one immutable body of size >= T and a short prefix in f,
// which can change when a new neighbour appears. Body starts never change.
template <int T> struct Tape {
    using U = typename Builder<T>::U;
    static constexpr int D = sizeof(U);
    struct Tile {
        U front;
        int b, prev, tag; // tag > 0 hole length, < 0 complemented pool index
        int size() const { return tag < 0 ? T : tag; }
    };
    struct Word {
        U after = 0;
        int t = 0, head = -1, tail = -1;
        int len = 0, done = 0;
    };
    int n, master = -1;
    Tallies stats;
    vector<Action> c;
    vector<Tile> a;
    vector<U> pool;
    vector<Word> live, build;
    explicit Tape(int n) : n(n) {}
    size_t weight() const {
        return a.size() * sizeof(Tile) + pool.size() * sizeof(U) + c.size() * sizeof(Action);
    }
    int name(int len) {
        int i = build.size();
        build.emplace_back();
        build.back().len = len;
        return i;
    }
    void add(Word &x, int tag) {
        int i = a.size();
        assert(tag < 0 || tag >= T);
        a.push_back({x.after, x.t, x.tail, tag});
        if (x.head < 0)
            x.head = i;
        x.tail = i;
        x.after = 0;
        x.t = 0;
    }
    void gap(Word &x, int at) {
        assert(at >= x.done && at <= x.len);
        if (x.done < at)
            add(x, at - x.done);
        x.done = at;
    }
    void bytes(Word &x, U v, int k) {
        assert(0 <= k && k <= T);
        v &= Builder<T>::mask(k);
        x.after |= v << (8 * x.t);
        x.t += k;
        if (x.t >= T) {
            int b = x.t - T, j = pool.size();
            pool.push_back(x.after & Builder<T>::mask(T));
            x.t = 0;
            x.after = 0;
            add(x, ~j);
            x.t = b;
            x.after = b ? v >> ((k - b) * 8) : 0;
        }
    }
    void assign(int i, Pos p) {
        auto &x = build[p.id];
        auto &y = live[i];
        gap(x, p.at);
        assert(y.head >= 0 && y.done == y.len);
        int h = y.head;
        bytes(x, a[h].front, a[h].b);
        auto &q = a[h];
        q.front = x.after;
        q.b = x.t;
        assert(q.prev < 0);
        q.prev = x.tail;
        if (x.head < 0)
            x.head = h;
        x.tail = y.tail;
        x.t = y.t;
        x.after = y.after;
        x.done += y.len;
        y.head = -1;
    }
    void text(Pos p, U v, int k, bool rev) {
        if (!k)
            return;
        auto &x = build[p.id];
        gap(x, p.at);
        bytes(x, rev ? Builder<T>::rev(v, k) : v, k);
        x.done += k;
    }
    void move(Pos d, Pos s, int len) { c.push_back({d, s, len, 0}); }
    void power(Pos d, int period, int len, int dir) {
        c.push_back({d, {-1, period}, len, dir});
        stats.periods++;
    }
    void done(int start) {
        for (auto &x : build)
            gap(x, x.len);
        auto point = [&](Pos p) {
            int j = build[p.id].head;
            assert(j >= 0);
            return Pos{j, p.at - a[j].b};
        };
        for (int i = start; i < int(c.size()); i++) {
            c[i].d = point(c[i].d);
            if (!c[i].sign)
                c[i].s = point(c[i].s);
        }
        for (auto &q : live)
            assert(q.head < 0);
        live.swap(build);
        build.clear();
        assert(a.size() * T <= size_t(n));
    }
    literal::Plan compile() const {
        constexpr int K = (T >= 16 ? 16 : T >= 8 ? 8 : T >= 4 ? 4 : 1);
        literal::Plan p(n, K);
        p.stream.reserve(pool.size() * T + a.size() * (T / 3) + 32);
        p.copies.reserve(c.size());
        p.runs.reserve(c.size() + n / 4095 + 1);
        int d = 0, from = 0;
        vector<int> seen(a.size(), -1);
        auto flush = [&]() {
            while (from < d) {
                unsigned u = min(4095, d - from);
                p.runs.push_back(unsigned(from) | (u << 20));
                from += u;
            }
        };
        auto give = [&](U v, int len) {
            if (!len)
                return;
            v = Builder<T>::rev(v, len);
            int offset = p.stream.size();
            p.stream.resize(offset + len);
            memcpy(p.stream.data() + offset, &v, len);
            d += len;
        };
        auto &w = live.at(master);
        give(w.after, w.t);
        for (int i = w.tail; i >= 0; i = a[i].prev) {
            auto x = a[i];
            assert(seen[i] < 0);
            if (x.tag < 0)
                give(pool[~x.tag], T);
            else {
                flush();
                d += x.tag;
                from = d;
            }
            seen[i] = d;
            give(x.front, x.b);
        }
        flush();
        assert(d == n && (a.empty() || *min_element(seen.begin(), seen.end()) >= 0));
        p.stream.resize(p.stream.size() + 32);
        auto here = [&](Pos h) { return seen[h.id] - h.at; };
        auto send = [&](int d, int s, int k) {
            assert(k > 0 && min(d, s) >= 0 && max(d, s) + k <= n && abs(d - s) >= k);
            if (k < K)
                p.k = 1;
            p.copies.push_back(Job{d, s, k, 0}.pack());
        };
        for (auto [d0, s0, k, dir] : c) {
            int t = here(d0);
            if (!dir)
                send(t - k, here(s0) - k, k);
            else {
                int u = s0.at;
                while (k) {
                    int l = min(k, u);
                    if (dir < 0)
                        send(t, t - u, l);
                    else
                        send(t - l, t + u - l, l);
                    t -= dir * l;
                    u += l;
                    k -= l;
                }
            }
        }
        return p;
    }
};
template <int T> using Make = Builder<T, Tape<T>>;
inline Program audit(const literal::Plan &p) {
    Program z(p.n);
    int i = 0;
    for (unsigned q : p.runs) {
        int x = q & literal::Plan::mask, w = q >> 20;
        z.jobs.push_back(Job{x, i, w, Job::TEXT}.pack());
        i += w;
    }
    assert(i == int(p.amount()));
    z.literals.assign(p.stream.begin(), p.stream.begin() + i);
    for (auto q : p.copies)
        z.jobs.push_back(q);
    z.audit();
    vector<Byte> a(p.n);
    p.emit(a.data());
    assert(a == z.emit());
    return z;
}
} // namespace tiles

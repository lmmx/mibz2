#pragma once
#include "data.hpp"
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
struct Report {
    int y, x, w, label;
};

struct Tag {
    int word, next, prev;
};
struct Path {
    int start = -1, count = 0, len = 0;
};
struct Rule {
    Path down, up;
};
struct Stage {
    int wires, n, first, last;
};
struct Book {
    vector<Tag> a;
    vector<Rule> r;
    vector<Stage> stages;
    Book() : r(257) {}
    int length(int j) const { return j <= 256 ? int(j > 0) : r[j].down.len + r[j].up.len; }
    int name(Path f, Path b) {
        assert(f.count > 0 && f.len > 0 && b.count >= 0 && b.len >= 0);
        if (f.count == 1 && !b.count) {
            assert(length(a[f.start].word) == f.len);
            return a[f.start].word;
        }
        int j = r.size();
        r.push_back({f, b});
        return j;
    }
    void spell(int j, Byte *out) const {
        assert(j > 0);
        if (j <= 256) {
            *out = j - 1;
            return;
        }
        auto [f, b] = r[j];
        int x = 0, y = f.len + b.len;
        for (int k = 0; k < f.count; k++) {
            auto z = a[f.start];
            spell(z.word, out + x);
            x += length(z.word);
            f.start = z.next;
        }
        for (int k = 0; k < b.count; k++) {
            auto z = a[b.start];
            y -= length(z.word);
            spell(z.word, out + y);
            b.start = z.prev;
        }
        assert(x == f.len && x == y);
    }
    vector<Byte> expand(int id) const {
        vector<Byte> w(length(id));
        spell(id, w.data());
        return w;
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
struct Stream {
    const Graph &g;
    const Book &book;
    Stats &s;
    const vector<Stops> &stop;
    bool reverse;
    vector<State> a;
    vector<Leg> b;
    vector<Part> stack;
    vector<Hole> late;
    vector<Byte> seen;
    Stream(const Graph &g, const Book &bk, Stats &s, const vector<Stops> &o, bool rev)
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

struct Round {
    const Graph &g;
    Stats &s;
    Book &book;
    vector<Report> &output;
    int n, bad = 0, q = 0, T = 0;
    vector<Stops> stop;
    Stream f, b;
    Round(const Graph &g, Book &k, Stats &st, vector<Report> &out)
        : g(g), s(st), book(k), output(out), n(g.a.size()), stop(n), f(g, k, s, stop, false),
          b(g, k, s, stop, true) {
        s.levels++;
        s.vertices += g.V;
        s.wires += n;
        int x = 0, y = 0, u = 0, v = 0;
        while (x < int(g.X.size())) {
            int i = g.X[x], j = g.Y[y];
            auto in = g.a[j], o = g.a[i];
            assert(in.v == o.u);
            int a = in.w - u, c = o.w - v;
            int w = min(a, c);
            if (a <= c)
                f.add(j, i, w);
            else
                b.add(i, j, w);
            bad += a != c;
            s.contacts++;
            s.mass += w;
            if (a == w) {
                u = 0;
                y++;
            } else
                u += w;
            if (c == w) {
                v = 0;
                x++;
            } else
                v += w;
        }
        assert(!u && !v && y == int(g.Y.size()));
        s.bad += bad;
        for (int i = 0; i < n; i++) {
            int a = f.a[i].w, c = b.a[i].w;
            int origin = min(a, c), meet = g.a[i].w - max(a, c);
            stop[i] = {origin, meet, origin ? q++ : -1};
            s.smass += origin;
            s.meets += meet > 0;
            T += origin;
        }
        s.seeds += q;
        assert(q <= bad);
        f.solve();
        b.solve();
    }
    Graph next() {
        int start = book.a.size(), first = book.r.size();
        for (int i = 0; i < n; i++) {
            int a = f.a[i].to, c = b.a[i].to;
            book.a.push_back({g.a[i].label, a >= 0 ? start + a : -1, c >= 0 ? start + c : -1});
        }
        Graph h;
        h.V = q;
        auto range = [&](Leg &a, int id) {
            if (a.lo < 0)
                a.lo = id;
            else
                assert(a.hi == id);
            a.hi = id + 1;
        };
        for (int m = 0; m < n; m++) {
            int i = f.a[m].head, j = b.a[m].head, p = 0, t = 0;
            while (i >= 0) {
                assert(j >= 0);
                Leg &l = f.b[i], &r = b.b[j];
                int w = min(l.w - p, r.w - t), u = l.born, v = r.born;
                assert(w > 0);
                int A = g.a[u].u < 0 ? g.a[u].u - l.x - p : stop[u].id;
                int B = g.a[v].v < 0 ? g.a[v].v - r.x - t : stop[v].id;
                int len = book.length(g.a[m].label);
                Path down{start + u, l.steps + int(len > 0), l.len + len}, up{};
                if (r.steps) {
                    bool skip = B >= 0 || !g.a[v].label;
                    up = {start + (skip ? b.a[v].to : v), r.steps - int(skip),
                          r.len - (skip ? b.weight(v) : 0)};
                    if (!up.count)
                        up = {};
                }
                int label = book.name(down, up);
                s.transfers++;
                s.both += bool(up.count);
                s.pass += down.count == 1 && !up.count;
                s.units += w == 1;
                if (A < 0 && B < 0) {
                    output.push_back({~A, ~B, w, label});
                    s.volume += book.length(label);
                } else {
                    int id = h.add(A, B, w, label);
                    if (A >= 0)
                        range(l, id);
                    if (B >= 0)
                        range(r, id);
                }
                p += w;
                t += w;
                if (p == l.w) {
                    p = 0;
                    i = l.bymeet;
                }
                if (t == r.w) {
                    t = 0;
                    j = r.bymeet;
                }
            }
            assert(j < 0 && !p && !t);
        }
        if (int(book.r.size()) > first)
            book.stages.push_back({start, n, first, int(book.r.size())});
        else
            book.a.resize(start);
        f.arrange(h.X);
        b.arrange(h.Y);
        assert(int(h.X.size() + h.Y.size()) <= bad + 2 * h.V);
        assert(h.verify() == T);
        return h;
    }
};
struct Solver {
    Book book;
    vector<Report> output;
    Stats s;
    explicit Solver(Graph g) {
        int W = g.verify(), last = 2 * int(g.a.size());
        while (g.V) {
            Round r(g, book, s, output);
            assert(r.bad <= last);
            last = r.bad;
            g = r.next();
            assert(2 * r.T <= W);
            W = r.T;
        }
    }
};
} // namespace stacks

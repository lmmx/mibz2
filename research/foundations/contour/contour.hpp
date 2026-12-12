#pragma once
#include "../two-stacks/data.hpp"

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

namespace grid {
using namespace stacks;
// Both graphs are interval equalities. Route::label chooses the next annotation.
template <class Route> struct Step {
    const Graph &g;
    Stats &s;
    Route &op;
    int n, q = 0;
    vector<Stops> stop;
    JoinStream<Route> f, b;
    Step(const Graph &g, Stats &s, Route &op)
        : g(g), s(s), op(op), n(g.a.size()), stop(n), f(g, op, s, stop, false),
          b(g, op, s, stop, true) {
        s.wires += n;
        s.levels++;
        s.vertices += g.V;
        int x = 0, y = 0, u = 0, v = 0;
        while (x < int(g.X.size())) {
            int i = g.Y[y], j = g.X[x];
            assert(g.a[i].v == g.a[j].u);
            int A = g.a[i].w - u, B = g.a[j].w - v, k = min(A, B);
            if (A <= B)
                f.add(i, j, k);
            else
                b.add(j, i, k);
            s.bad += A != B;
            s.contacts++;
            s.mass += k;
            if (A == k) {
                u = 0;
                y++;
            } else
                u += k;
            if (B == k) {
                v = 0;
                x++;
            } else
                v += k;
        }
        assert(u == 0 && v == 0 && y == int(g.Y.size()));
        for (int i = 0; i < n; i++) {
            int l = f.a[i].w, r = b.a[i].w, k = min(l, r);
            stop[i] = {k, g.a[i].w - max(l, r), k ? q++ : -1};
            s.smass += k;
        }
        s.seeds += q;
    }
    Graph run() {
        Graph h;
        h.V = q;
        if (!op.start(*this))
            return h;
        f.solve();
        b.solve();
        if constexpr (requires { op.prepare(*this); })
            op.prepare(*this);
        auto record = [](Leg &l, int w) {
            if (l.lo == -1)
                l.lo = w;
            else
                assert(l.hi == w);
            l.hi = w + 1;
        };
        for (int k = 0; k < n; k++) {
            int i = f.a[k].head, j = b.a[k].head, x = 0, y = 0;
            while (i >= 0) {
                assert(j >= 0);
                auto &l = f.b[i], &r = b.b[j];
                int w = min(l.w - x, r.w - y), u = l.born, v = r.born;
                int iu = l.x + x, iv = r.x + y;
                int U = g.a[u].u < 0 ? g.a[u].u - iu : stop[u].id;
                int V = g.a[v].v < 0 ? g.a[v].v - iv : stop[v].id;
                s.transfers++;
                int z = l.len + f.weight(k) + r.len - ((r.steps && V >= 0) ? b.weight(v) : 0);
                if constexpr (requires { op.capture(*this, i, j, x, y, w, z); })
                    op.capture(*this, i, j, x, y, w, z);
                if (U < 0 && V < 0)
                    op.match(~U, ~V, w, z);
                else {
                    int label = op.label(*this, u, iu, v, iv, w, z);
                    int e = h.add(U, V, w, 1);
                    h.a[e].label = label;
                    if (U >= 0)
                        record(l, e);
                    if (V >= 0)
                        record(r, e);
                }
                if ((x += w) == l.w) {
                    x = 0;
                    i = l.bymeet;
                }
                if ((y += w) == r.w) {
                    y = 0;
                    j = r.bymeet;
                }
            }
            assert(j < 0 && !x && !y);
        }
        if constexpr (requires { op.close(); })
            op.close();
        f.arrange(h.X);
        b.arrange(h.Y);
        assert(bool(h.a.size()) == bool(q));
        return h;
    }
};
template <class R> Stats route(Graph g, R &t) {
    Stats s;
    while (g.V) {
        Step<R> st(g, s, t);
        g = st.run();
    }
    return s;
}

} // namespace grid

namespace dye {
using namespace grid;
// A node is either a job (~init id or after id), or a hole replaced by the
// next level. The top-level X order is physical. Each later X order is
// physical within a single hole.
struct Layout {
    struct Part {
        int id;
        bool hole;
    };
    vector<vector<Part>> part{1};
    vector<int> in{0}, early, children;
    void transfer(int init_job) { early.push_back(init_job); }
    void assigned(int j) { children.push_back(j); }
    template <class P> void seal(const Step<P> &a, int begin) {
        vector<vector<int>> edges(2 * a.n);
        int job = begin;
        for (int j : children)
            edges[j].push_back(job++);
        children.clear();
        vector<int> next(a.q, -1), stack;
        int root = 0;
        for (int i : a.g.X) {
            auto x = a.g.a[i];
            int parent = in[x.u];
            if (x.v < 0) {
                int ix = early.empty() ? root++ : early[i];
                assert(ix >= 0);
                part[parent].push_back({~ix, false});
                continue;
            }
            const auto &arms = a.f.a[i].w >= a.b.a[i].w ? a.f.a : a.b.a;
            stack.clear();
            for (int j = arms[i].first; j >= 0; j = arms[j].sibling) {
                int key = j * 2 + (&arms == &a.b.a);
                assert(!edges[key].empty());
                stack.insert(stack.end(), edges[key].begin(), edges[key].end());
            }
            for (auto t = stack.rbegin(); t != stack.rend(); ++t)
                part[parent].push_back({*t, false});
            if (a.stop[i].seed) {
                int h = part.size();
                part[parent].push_back({h, true});
                part.emplace_back();
                next[a.stop[i].id] = h;
            }
        }
        early.clear();
        in.swap(next);
    }
    void scan(vector<int> &out, int x = 0) const {
        for (auto p : part[x]) {
            if (p.hole)
                scan(out, p.id);
            else
                out.push_back(p.id);
        }
    }
};
} // namespace dye

namespace dye {
using namespace grid;
using spans::Job;
using spans::Program;
struct Link {
    int to = -1, dst = 0, src = 0, len = 0;
};
struct Measures {
    long long chains = 0, normal = 0, early = 0, cycle = 0, turn = 0, split = 0, immed = 0,
              front = 0;
    long long once = 0, mass = 0, origin = 0, places = 0, copied = 0;
    int peak = 0;
};
struct Paint {
    Layout *layout = nullptr;
    int external = 0;
    int n;
    vector<Byte> src;
    vector<Job> init, after;
    vector<int> cuts{0};
    Stats stat;
    Measures m;
    explicit Paint(int n) : n(n) {}
    int length(int) const { return 0; }
    void move(vector<Job> &a, int d, int s, int w) {
        assert(w > 0 && d >= 0 && d + w <= n);
        assert(s < 0 ? (~s + w <= max(external, int(src.size())))
                     : (s + w <= n && abs(s - d) >= w));
        a.push_back({d, s < 0 ? ~s : s, w, s < 0 ? Job::TEXT : Job::COPY});
    }
    static int shift(int loc, int d) { return loc < 0 ? loc - d : loc + d; }
    void match(int, int, int, int) {}
    int label(const Step<Paint> &a, int u, int i, int v, int j, int w, int) {
        auto x = a.g.a[u], y = a.g.a[v];
        int pos = x.u < 0 ? shift(x.label, i) : x.label + x.w - a.stop[u].seed + i;
        if (y.v < 0) {
            assert(x.u >= 0);
            move(init, pos, shift(y.label, j), w);
            m.early++;
            m.origin += w;
        }
        if (layout)
            layout->transfer(y.v < 0 ? int(init.size()) - 1 : -1);
        return pos;
    }
    bool start(const Step<Paint> &a) {
        const auto &g = a.g.a;
        vector<Link> edges(a.n);
        auto tag = [&](int j, int i) { return j * 2 + (a.f.a[i].w < a.b.a[i].w); };
        vector<int> before(a.n), order;
        for (int i = 0; i < a.n; i++) {
            auto x = g[i];
            if (x.u < 0 || x.v < 0)
                continue;
            m.places++;
            int d = x.w - a.stop[i].seed;
            if (!d)
                continue;
            auto &arms = a.f.a[i].w >= a.b.a[i].w ? a.f.a : a.b.a;
            m.front += &arms == &a.f.a;
            for (int j = arms[i].first; j >= 0; j = arms[j].sibling) {
                int w = arms[j].w;
                d -= w;
                auto y = g[j];
                int target = x.label + d, source = shift(y.label, y.w - w);
                if (y.u < 0 || y.v < 0 || w == a.stop[j].seed) {
                    if (layout)
                        layout->assigned(tag(j, i));
                    move(after, target, source, w);
                    m.immed++;
                } else {
                    assert(w > a.stop[j].seed && edges[j].to < 0 && source >= 0);
                    edges[j] = {i, target, source, w};
                    before[i]++;
                }
            }
            assert(!d);
        }
        auto fire = [&](int j) {
            auto e = edges[j];
            assert(e.to >= 0);
            if (layout)
                layout->assigned(tag(j, e.to));
            move(after, e.dst, e.src, e.len);
            m.normal++;
            if (--before[e.to] == 0 && edges[e.to].to >= 0)
                order.push_back(e.to);
            edges[j].to = -1;
        };
        for (int i = 0; i < a.n; i++)
            if (edges[i].to >= 0 && !before[i])
                order.push_back(i);
        while (!order.empty()) {
            int k = order.back();
            order.pop_back();
            fire(k);
        }
        vector<int> prev(a.n, -1);
        for (int j = 0; j < a.n; j++)
            if (edges[j].to >= 0) {
                int k = edges[j].to;
                assert(before[k] == 1 && prev[k] < 0 && edges[k].to >= 0);
                prev[k] = j;
            }
        for (int i = 0; i < a.n; i++)
            if (edges[i].to >= 0) {
                m.cycle++;
                int h = i;
                for (int j = edges[i].to; j != i; j = edges[j].to)
                    if (edges[j].len < edges[h].len)
                        h = j;
                Link r = edges[h];
                int j = h, d = r.dst + r.len, done = 0;
                do {
                    auto x = g[j];
                    auto l = edges[prev[j]];
                    int z = x.label + x.w, delta = z - (l.dst + l.len);
                    assert(delta >= 0 && r.len <= l.len);
                    int k = min(r.len - done, delta);
                    if (k) {
                        if (layout)
                            layout->assigned(tag(h, r.to));
                        move(after, d - done - k, z - k, k);
                        m.split++;
                        done += k;
                    }
                    j = prev[j];
                } while (j != h && done < r.len);
                assert(done > 0);
                m.peak = max(m.peak, done);
                if (done < r.len) {
                    if (layout)
                        layout->assigned(tag(h, r.to));
                    after.push_back({d - done, done, r.len - done, Job::DOWN});
                    m.turn++;
                }
                edges[h].to = -1;
                for (int j = r.to; j != h;) {
                    auto e = edges[j];
                    if (layout)
                        layout->assigned(tag(j, e.to));
                    move(after, e.dst, e.src, e.len);
                    m.normal++;
                    edges[j].to = -1;
                    j = e.to;
                }
            }
        if (layout)
            layout->seal(a, cuts.back());
        cuts.push_back(after.size());
        return a.q > 0;
    }
};
} // namespace dye

namespace orbit {
using namespace grid;
// The cells in [x,x+w) receive values from [d,d+w). Different sources may
// intersect arbitrarily. The target intervals must be disjoint.
struct Box {
    int x, d, w;
};
struct Section {
    int from, to, w;
};
struct Event {
    int x, id;
};
template <class F> inline void radix(vector<int> &ids, F key, int bound) {
    int n = ids.size();
    if (!n)
        return;
    int bits = max(1, int(bit_width((unsigned)n)));
    int k = 1 << bits;
    vector<int> buf(n), freq(k);
    for (int shift = 0; shift < bit_width((unsigned)bound); shift += bits) {
        auto digit = [&](int j) { return (key(j) >> shift) & (k - 1); };
        fill(freq.begin(), freq.end(), 0);
        for (int j : ids)
            freq[digit(j)]++;
        int p = 0;
        for (int &x : freq) {
            int y = p;
            p += x;
            x = y;
        }
        for (int j : ids)
            buf[freq[digit(j)]++] = j;
        ids.swap(buf);
    }
}
inline vector<int> range(int n) {
    vector<int> r(n);
    iota(r.begin(), r.end(), 0);
    return r;
}
struct Volume {
    long long mass = 0;
    int n = 0;
    int length(int x) const { return x; }
    bool start(const Step<Volume> &) const { return true; }
    int label(const Step<Volume> &, int, int, int, int, int, int z) const { return z; }
    void match(int i, int j, int w, int z) {
        assert(i == j && z > 0);
        mass += 1LL * w * z;
        n++;
    }
};
struct Tour {
    int n, m;
    vector<Section> a;
    vector<pair<int, int>> root;
    bool valid = true;
    explicit Tour(int n, const vector<Box> &v) : n(n), m(v.size()) {
        if (n <= 0 || n > INT_MAX / 16 || v.size() > size_t(n)) {
            valid = false;
            return;
        }
        vector<Event> events;
        vector<int> delta(m + 1), prev(m + 1), next(m + 1), start(m + 1);
        for (int j = 0; j < m; j++) {
            auto [x, d, w] = v[j];
            if (w <= 0 || min(x, d) < 0 || w > n || max(x, d) > n - w) {
                valid = false;
                return;
            }
            if (x == d) {
                valid = false;
                return;
            }
            events.push_back({d, j + 1});
            events.push_back({d + w, -j - 1});
            delta[j + 1] = x - d;
        }
        int p = 0;
        auto ordered = range(m);
        radix(ordered, [&](int j) { return v[j].x; }, n);
        for (int j : ordered) {
            if (v[j].x < p) {
                valid = false;
                return;
            }
            if (v[j].x > p)
                root.emplace_back(p, v[j].x - p);
            p = v[j].x + v[j].w;
        }
        if (p < n)
            root.emplace_back(p, n - p);
        if (root.empty()) {
            valid = false;
            return;
        }
        auto close = [&](int i, int x) {
            int b = start[i], j = next[i];
            assert(b <= x);
            if (b < x)
                a.push_back({i ? n + b + delta[i] : b, j ? b + delta[j] : n + b, x - b});
            start[i] = x;
        };
        auto time = range(events.size());
        radix(time, [&](int j) { return events[j].x; }, n);
        for (int h : time) {
            auto [x, j] = events[h];
            if (j > 0) {
                close(0, x);
                int r = next[0];
                start[j] = x;
                next[0] = prev[r] = j;
                next[j] = r;
                prev[j] = 0;
            } else {
                j = -j;
                int l = prev[j], r = next[j];
                close(l, x);
                close(j, x);
                next[l] = r;
                prev[r] = l;
            }
        }
        assert(next[0] == 0 && prev[0] == 0);
        close(0, n);
        assert(int(a.size()) <= 3 * m + 1);
    }
    Graph graph(bool lengths, bool placed = false) const {
        assert(valid);
        Graph g;
        g.V = 1;
        vector<int> from, to;
        for (auto z : a) {
            int i = g.add(0, 0, z.w, 1);
            if (!lengths)
                g.a[i].label = z.from;
            from.push_back(z.from);
            to.push_back(z.to);
            g.X.push_back(i);
            g.Y.push_back(i);
        }
        int k = 0;
        for (auto [x, w] : root) {
            int i = g.add(0, ~k, w, lengths ? 1 : n + x);
            g.X.push_back(i);
            from.push_back(n + x);
            to.push_back(-1);
            int j = g.add(~k, 0, w, 1);
            g.a[j].label = lengths ? 0 : ~(placed ? x : k);
            g.Y.push_back(j);
            from.push_back(-1);
            to.push_back(x);
            k += w;
        }
        radix(g.X, [&](int i) { return from[i]; }, 2 * n);
        radix(g.Y, [&](int i) { return to[i]; }, 2 * n);
        assert(g.verify() == 2 * n);
#ifndef NDEBUG
        k = 0;
        for (int i : g.X) {
            assert(from[i] == k);
            k += g.a[i].w;
        }
        k = 0;
        for (int i : g.Y) {
            assert(to[i] == k);
            k += g.a[i].w;
        }
#endif
        return g;
    }
    bool resolves() const {
        if (!valid)
            return false;
        Volume v;
        route(graph(true), v);
        return v.mass == 2LL * n;
    }
    // The downward tape is the actual answer. The upward tape is scratch.
    void generate(dye::Paint &out, bool placed = false) const {
        assert(out.n == 2 * n);
        if (placed)
            out.external = n;
        int p = 0;
        for (auto [x, w] : root) {
            out.move(out.init, n + x, ~(placed ? x : p), w);
            p += w;
        }
        assert(placed || p == int(out.src.size()));
        out.stat = route(graph(false, placed), out);
    }
};
template <bool check> inline void spell(const dye::Paint &p, Byte *raw) {
    vector<Byte> seen;
    if constexpr (check)
        seen.resize(p.n);
    auto send = [&](int d, int s, int k, int t) {
        if constexpr (check) {
            assert(d >= 0 && d + k <= p.n && s >= 0 && s + k <= (t ? int(p.src.size()) : p.n));
            if (!t)
                for (int i = s; i < s + k; i++)
                    assert(seen[i]);
            for (int i = d; i < d + k; i++) {
                assert(!seen[i]);
                seen[i] = 1;
            }
        }
        memcpy(raw + d, (t ? p.src.data() : raw) + s, k);
    };
    auto fire = [&](spans::Job z) {
        if (z.kind < 2) {
            send(z.dst, z.src, z.len, z.kind);
            return;
        }
        assert(z.kind == spans::Job::DOWN && z.src > 0);
        int end = z.dst, w = z.len, h = z.src;
        while (w) {
            int t = min(w, h);
            send(end - t, end + h - t, t, 0);
            end -= t;
            h += t;
            w -= t;
        }
    };
    for (auto z : p.init)
        fire(z);
    for (int i = int(p.cuts.size()) - 1; i > 0; i--)
        for (int j = p.cuts[i - 1]; j < p.cuts[i]; j++)
            fire(p.after[j]);
    if constexpr (check)
        assert(find(seen.begin(), seen.end(), Byte(0)) == seen.end());
}
} // namespace orbit

namespace orbit {
using spans::Job;
// Consecutive [a,b) intervals to be filled. The complement is already known.
using Want = vector<pair<int, int>>;
inline int left(Job j) {
    return j.dst - (j.kind == Job::DOWN ? j.len : 0);
}
struct Cover {
    vector<Job> a;
    int fragments = 0, splits = 0, repeats = 0;
    explicit Cover(const dye::Paint &p, const dye::Layout &l) : Cover(p, l, {{0, p.n / 2}}) {}
    Cover(const dye::Paint &p, const dye::Layout &l, const Want &want) {
        int n = p.n / 2;
        assert(n * 2 == p.n && n);
        vector<Job> jobs = p.init;
        vector<int> time(p.after.size());
        for (int i = int(p.cuts.size()) - 1; i > 0; i--)
            for (int j = p.cuts[i - 1]; j < p.cuts[i]; j++) {
                time[j] = jobs.size();
                jobs.push_back(p.after[j]);
            }
        vector<int> order;
        l.scan(order);
        assert(jobs.size() == order.size());
        int begin = 0, half = -1;
        for (int i = 0; i < int(order.size()); i++) {
            int &id = order[i];
            id = id < 0 ? ~id : time[id];
            auto j = jobs[id];
            assert(left(j) == begin && j.len > 0);
            if (begin == n)
                half = i;
            begin += j.len;
        }
        assert(half > 0 && begin == 2 * n);
        struct Link {
            Job job;
            int prev;
        };
        vector<Link> emit;
        vector<int> tail(jobs.size(), -1);
        int i = 0, j = half, k = 0;
        for (int x = 0, y = 0; x < n; x = y) {
            int u = order[i], v = order[j], w = min(u, v);
            int r = left(jobs[u]) + jobs[u].len, s = left(jobs[v]) + jobs[v].len - n;
            y = min(r, s);
            assert(y > x);
            fragments++;
            auto z = jobs[w];
            while (k < int(want.size()) && want[k].first < y) {
                int lo = max(x, want[k].first), hi = min(y, want[k].second);
                assert(lo < hi);
                int d = lo - (left(z) % n), width = hi - lo;
                Job t;
                if (z.kind == Job::DOWN) {
                    t = {hi, z.src, width, Job::DOWN};
                    assert(t.dst + t.src <= n);
                    repeats++;
                } else {
                    int src = z.src + d;
                    if (z.kind == Job::COPY)
                        src %= n;
                    t = {lo, src, width, z.kind};
                    assert(t.kind == Job::TEXT ||
                           (abs(t.dst - t.src) >= width && t.src + width <= n));
                }
                assert(tail[w] < 0 ||
                       left(t) >= left(emit[tail[w]].job) + emit[tail[w]].job.len);
                // Coalesce adjacent pieces surviving from the same winner.
                if (tail[w] >= 0 && left(emit[tail[w]].job) + emit[tail[w]].job.len == lo) {
                    auto &q = emit[tail[w]].job;
                    q.len += width;
                    if (q.kind == Job::DOWN) {
                        q.dst = hi;
                        repeats--;
                    }
                } else {
                    splits += tail[w] >= 0;
                    emit.push_back({t, tail[w]});
                    tail[w] = int(emit.size()) - 1;
                }
                if (want[k].second > y)
                    break;
                k++;
            }
            i += r == y;
            j += s == y;
        }
        assert(k == int(want.size()) && i == half && j == int(order.size()) &&
               fragments < int(order.size()));
        for (int t : tail)
            for (; t >= 0; t = emit[t].prev)
                a.push_back(emit[t].job);
    }
    template <bool verify> vector<Byte> execute(const dye::Paint &p) const {
        dye::Paint q(p.n / 2);
        q.src = p.src;
        q.init = a;
        vector<Byte> v(q.n);
        spell<verify>(q, v.data());
        return v;
    }
};
} // namespace orbit

#pragma once
#include "support.hpp"

namespace valley {
using namespace stacks;
struct Hit {
    int height = INT_MAX, mark = -1, step = -1;
    void take(Hit x) {
        if (x.height < height)
            *this = x;
    }
};
struct Node {
    int mark, width, tail, span;
    Hit up, down;
};
struct Arc {
    int to = -1, w = 0, len = 0, rise = 0;
};
struct Map {
    vector<Arc> a;
    vector<int> order;
    explicit Map(int n) : a(n) { order.reserve(n); }
    int length(int j) const { return a[j].len; }
    void set(int i, int j, int w, int len, int rise) {
        assert(a[i].to < 0 && w > 0 && len > 0 && rise >= 0);
        a[i] = {j, w, len, rise};
    }
};
struct Layer {
    int n;
    vector<Node> v;
    Map F, B;
    explicit Layer(int n) : n(n), v(n), F(n), B(n) {}
    explicit Layer(const mono::Order &o) : Layer(o.a.size()) {
        for (int i = 0; i < n; i++)
            v[i] = {i, o.a[i].w, i, 0, {}, {}};
        int u = 0, t = 0, x = 0;
        while (u < n) {
            int i = o.Y[u], j = o.X[t];
            auto a = o.a[i], b = o.a[j];
            int y = a.y + a.w, z = b.x + b.w, l = min(y, z) - x;
            if (y <= z) {
                F.set(i, j, l, 1, z - y);
                F.order.push_back(i);
                if (y < z)
                    v[i].up = {z - y, j, 1};
            } else {
                B.set(j, i, l, 1, y - z);
                B.order.push_back(j);
                v[j].down = {y - z, i, 1};
            }
            x += l;
            u += y <= z;
            t += z <= y;
        }
        assert(x == o.n && t == n);
    }
    void audit() const {

        auto check = [&](const Map &a, const Map &b, bool rev) {
            vector<int> end(n);
            for (int j = 0; j < n; j++)
                end[j] = v[j].width;
            for (int i : a.order) {
                auto e = a.a[i];
                assert(e.to >= 0 && e.w > 0 && e.w <= v[i].width);
                int j = e.to;
                end[j] -= e.w;
                assert(e.rise == end[j] && (!rev || e.rise));
            }
            for (int j = 0; j < n; j++)
                assert(end[j] == b.a[j].w);
        };
        check(F, B, 0);
        check(B, F, 1);
        assert(F.order.size() == v.size());
    }
};
struct Scheme {
    int n, r;
    vector<int> C, b, life;
    vector<Hit> best;
    vector<int> levels;
    Stats stat;
    long long ties = 0, strict = 0;
    explicit Scheme(int n, int r) : n(n), r(r), C(r, -1), b(r), life(r), best(r) {}
};
} // namespace valley

namespace plateau {
using namespace valley;
struct Profile {
    long long seeds = 0, peaks = 0, updates = 0, negative = 0;
    int debt = 0;
};
struct Board {
    int q;
    vector<Stops> gate; // meeting indexed by the B child, seed by vertex
    vector<Arc> F, B;   // weights allowed to be negative on F
    vector<int> first, last, previous, link, tail;
    explicit Board(int q)
        : q(q), gate(q), F(q), B(q), first(q, -1), last(q, -1), previous(q, -1),
          link(q * 2, -1), tail(q, -1) {}
    void append(int j, int k, bool reverse) {
        int code = 2 * k + int(reverse);
        if (tail[j] < 0)
            first[j] = code;
        else
            link[tail[j]] = code;
        tail[j] = code;
        if (reverse) {
            previous[k] = last[j];
            last[j] = k;
        }
    }
    // Each maximal chain contributes one chain-head vertex, one departing
    // positive link, one arriving negative link, and a signed event list.
    void load(const Layer &g, Layer &h, Profile &s) {
        vector<int> home(g.n, -1), end(q), begin, child(g.n, -1), back(g.n, -1), prev(g.n, -1),
            next(g.n, -1);
        for (int i = 0; i < g.n; i++)
            if (g.B.a[i].w) {
                int j = i, z = 0, k = begin.size();
                begin.push_back(i);
                for (;;) {
                    assert(home[j] < 0);
                    home[j] = k;
                    auto e = g.F.a[j];
                    if (e.rise)
                        break;
                    z += e.len;
                    j = e.to;
                }
                end[k] = j;
                auto u = g.v[i], v = g.v[j];
                h.v[k] = {u.mark, 0, v.tail, z + v.span, v.up, u.down};
                F[k] = g.F.a[j];
                F[k].len += z;
                B[k] = g.B.a[i];
            }
        assert(int(begin.size()) == q);
        for (int i : g.F.order)
            if (auto e = g.F.a[i]; e.rise) {
                prev[i] = child[e.to];
                child[e.to] = i;
            }
        for (auto it = g.B.order.rbegin(); it != g.B.order.rend(); ++it) {
            int i = *it;
            auto e = g.B.a[i];
            next[i] = back[e.to];
            back[e.to] = i;
        }
        long long pos = 0;
        for (int k = 0; k < q; k++) {
            int j = begin[k], level = B[k].w, low = level, t = 0;
            for (;;) {
                for (int z = child[j]; z >= 0; z = prev[z]) {
                    int u = home[z];
                    auto &a = F[u];
                    assert(a.rise == level && z == end[u]);
                    a.to = k;
                    a.len -= t;
                    s.negative += a.len < 0;
                    s.debt = min(s.debt, a.len);
                    append(k, u, false);
                    level += a.w;
                }
                assert(level == g.v[j].width);
                for (int z = back[j]; z >= 0; z = next[z]) {
                    int u = home[z];
                    auto &a = B[u];
                    assert(a.rise + a.w == level && z == begin[u]);
                    a.to = k;
                    a.len += t;
                    append(k, u, true);
                    int w = min(a.w, level - low);
                    gate[u].meet = w;
                    s.peaks += bool(w);
                    pos += w;
                    level -= a.w;
                    low = min(low, level);
                }
                if (j == end[k])
                    break;
                auto e = g.F.a[j];
                assert(!e.rise && level == e.w);
                t += e.len;
                j = e.to;
            }
            assert(level == F[k].w && low > 0);
            gate[k].seed = low;
            gate[k].id = k;
            h.v[k].width = low;
            s.seeds += low;
            pos -= low;
        }
        assert(!pos);
        s.updates += 2 * q;
    }
};

} // namespace plateau

namespace zeros {
using namespace plateau;
struct Pin {
    int i = -1, laps = 0;
};
struct Pole {
    int y = 0, t = 0;
    Pole operator+(Pole b) const { return {y + b.y, t + b.t}; }
    Pole operator-(Pole b) const { return {y - b.y, t - b.t}; }
    Pole operator*(int k) const { return {y * k, t * k}; }
};
struct Report {
    long long comparisons = 0, next = 0, partial = 0, terminal = 0, roots = 0, borrowed = 0,
              two = 0, unsplit = 0, simultaneous = 0, latePartial = 0, turnSplit = 0;
    int maximum = 0;
};
struct Tree {
    const Board &g;
    bool back;
    const vector<Arc> &edge;
    Report &stats;
    vector<Pole> coord;
    vector<Pin> first, more;
    vector<int> pending, before;
    vector<int> visit, root;
    vector<Part> stack;
    vector<Hole> late;
    Tree(const Board &g, bool b, Report &stats)
        : g(g), back(b), edge(b ? g.B : g.F), stats(stats), coord(g.q), first(g.q), more(g.q),
          pending(g.q, -1), before(g.q, -1), visit(g.q), root(g.q, -1) {}
    int head(int i) const { return back ? (g.last[i] < 0 ? -1 : 2 * g.last[i]) : g.first[i]; }
    int next(int e) const {
        if (!back)
            return g.link[e];
        int v = g.previous[e / 2];
        return !(e & 1) ? e + 1 : v < 0 ? -1 : 2 * v;
    }
    Pole link(int i) const { return {edge[i].rise, edge[i].len}; }
    Pole orbit(int i) const {
        int c = root[i];
        return coord[edge[c].to] + link(c);
    }
    Pole base(Pin token, int v) const {
        assert(token.i >= 0 && root[token.i] == root[v]);
        Pole r = coord[token.i] - coord[v];
        return token.laps ? r + orbit(v) * token.laps : r;
    }
    Pin &slot(int i) { return i < 0 ? first[~i] : more[i]; }
    void leave(int i, int m) {
        before[m] = pending[i];
        pending[i] = m;
        stats.partial++;
    }
    void close(int m) {
        int w = g.gate[m].meet, p = ~m;
        while (w) {
            auto &x = stack.back();
            int d = min(x.w, w);
            if (x.birth < 0)
                late.push_back({m, p, d});
            else {
                slot(p) = {x.birth};
                p = x.birth;
                if (d < x.w)
                    leave(p, m);
            }
            w -= d;
            x.w -= d;
            if (!x.w)
                stack.pop_back();
        }
    }
    void resolve(int c) {
        int N = edge[c].w, q = 0;
        for (auto h : late)
            q += h.w;
        assert(0 < q && q <= N);
        int idx = stack.size() - 1, z = 0;
        if (q < N) {
            int i = idx;
            while (i >= 0 && stack[i].birth >= 0)
                z += stack[i--].w;
            assert(i >= 0 && stack[i].w == N - q);
        }
        stats.two += z > 0;
        int period = q - z, offset = 0, t = 0;
        int split = z + (N - z) % period;
        assert(period > 0);
        // Only partial endpoints need their order restored.
        vector<pair<int, int>> pendingLate;
        int cut = 0;
        for (auto h : late) {
            int p = h.prior;
            Pin after = slot(p);
            while (h.w) {
                int k = t < z ? 0 : (N - 1 - t) / period;
                int pos = t < z ? t : z + t + k * period - (N - period);
                if (pos < offset) {
                    idx = stack.size() - 1;
                    offset = 0;
                }
                while (true) {
                    assert(idx >= 0);
                    if (stack[idx].birth >= 0) {
                        if (pos < offset + stack[idx].w)
                            break;
                        offset += stack[idx].w;
                    }
                    idx--;
                }
                auto x = stack[idx];
                int r = x.w + offset - pos, d = min(h.w, r);
                slot(p) = {x.birth, k + 1};
                ++stats.borrowed;
                stats.maximum = max(stats.maximum, k + 1);
                p = x.birth;
                if (d < r) {
                    assert(h.w == d && after.i < 0);
                    pendingLate.emplace_back(p, h.meet);
                    ++stats.latePartial;
                }
                h.w -= d;
                t += d;
                if (t == split)
                    cut = pendingLate.size();
            }
            if (after.i >= 0)
                slot(p) = after;
        }
        assert(t == q);
        if (cut > 0 && cut < int(pendingLate.size()))
            stats.turnSplit++;
        for (int j = cut; j < int(pendingLate.size()); j++)
            leave(pendingLate[j].first, pendingLate[j].second);
        for (int j = 0; j < cut; j++)
            leave(pendingLate[j].first, pendingLate[j].second);
        stack.clear();
    }
    template <class Audit> void solve(Audit &op) {
        for (int i = 0; i < g.q; i++)
            if (!visit[i]) {
                int c = i;
                while (!visit[c]) {
                    visit[c] = 1;
                    c = edge[c].to;
                }
                assert(visit[c] == 1);
                stats.roots++;
                late.clear();
                auto put = [&](int i) {
                    visit[i] = 2 + head(i);
                    root[i] = c;
                    if constexpr (requires { op.enter(*this, i, c); })
                        op.enter(*this, i, c);
                    stack.push_back({i, 0, g.gate[i].seed});
                };
                int i0 = c;
                put(c);
                for (;;) {
                    int e = visit[i0] - 2;
                    if (e < 0) {
                        visit[i0] = -1;
                        if (i0 == c)
                            break;
                        i0 = edge[i0].to;
                        continue;
                    }
                    visit[i0] = 2 + next(e);
                    int k = e / 2;
                    if (e & 1)
                        close(k);
                    else if (k == c)
                        stack.push_back({-1, 0, edge[k].w});
                    else {
                        assert(edge[k].to == i0);
                        coord[k] = coord[i0] + link(k);
                        i0 = k;
                        put(k);
                    }
                }
                resolve(c);
            }
    }
};
struct Order {
    const Tree &t;
    int q, first = -1, last = -1;
    vector<int> link; // child, list header, continuation
    explicit Order(const Tree &t) : t(t), q(t.g.q), link(3 * q, -1) {}
    void append(int a) {
        if (first < 0)
            first = a;
        else
            link[last] = a;
        last = a;
    }
    void finish(int i, int m, bool open) {
        int p = open ? t.before[m] : t.pending[i];
        assert(!open || first >= 0);
        int j = p < 0 ? q + i : 2 * q + p;
        assert(link[j] < 0);
        link[j] = first;
        if (open)
            link[last] = 2 * q + m;
        first = last = -1;
    }
    void give(Map &a) {
        for (int i = 0; i < q; i++)
            for (int j = link[i + q]; j >= 0; j = link[j])
                if (j < q)
                    a.order.push_back(j);
    }
};
struct Sweep : Scheme {
    Profile profile;
    Report report;
    template <class Audit> Sweep(const mono::Order &o, Audit &&op) : Scheme(o.n, o.a.size()) {
        Layer g(o);
        for (;;) {
            levels.push_back(g.n);
            op(g);
            Layer h = round(g, op);
            if (!h.n)
                break;
            g = move(h);
        }
        assert(ties == r && report.comparisons ==
                                2 * (stat.vertices - r) - (levels.size() > 1 ? levels[1] : 0));
    }
    explicit Sweep(const mono::Order &o) : Sweep(o, [](const Layer &) {}) {}
    template <class Audit> Layer round(const Layer &g, Audit &op) {
        int m = g.n, q = g.B.order.size();
        Layer h(q);
        stat.levels++;
        stat.vertices += m;
        stat.contacts += m + q;
        for (int i = 0; i < m; i++) {
            auto u = g.v[i];
            auto f = g.F.a[i];
            stat.mass += u.width;
            life[u.mark] += g.B.a[i].w > 0;
            if (f.rise)
                continue;
            int x = u.tail;
            assert(C[x] < 0);
            C[x] = g.v[f.to].mark;
            b[x] = f.len - u.span;
            best[x] = u.up;
            if constexpr (requires { op.close(g, i); })
                op.close(g, i);
            ties++;
        }
        if (!q)
            return h;
        Board board(q);
        board.load(g, h, profile);
        Tree F(board, false, report), B(board, true, report);
        if constexpr (requires { op.before(g, h, board); })
            op.before(g, h, board);
        F.solve(op);
        B.solve(op);
        if constexpr (requires { op.start(g, h, board, F, B); })
            op.start(g, h, board, F, B);
        Order ff(F), bb(B);
        for (int k = 0; k < q; k++)
            if (board.gate[k].meet) {
                int v = board.B[k].to;
                int top = board.B[k].rise + board.B[k].w;
                int stop = top - board.gate[k].meet;
                Pin x = F.first[k], y = B.first[k];
                Pole l = F.base(x, v), r = B.base(y, v);
                int z = 0;
                while (true) {
                    int a = x.i, b = y.i;
                    int end = max(l.y, r.y);
                    int w = top - end, L = end - l.y, R = end - r.y;
                    assert(end >= stop && w > 0);
                    auto &u = h.v[a], &t = h.v[b];
                    assert(L + w <= u.width && R + w <= t.width);
                    int len = l.t + r.t;
                    if constexpr (requires { op.arc(F, B, k, x, y, L, len); })
                        op.arc(F, B, k, x, y, L, len);
                    report.comparisons++;
                    z++;
                    if (!L) {
                        bb.append(a);
                        h.F.set(a, b, w, len, R);
                        assert(len > u.span);
                        if (R)
                            u.up.take({R, t.mark, len - u.span});
                        else {
                            report.simultaneous++;
                            auto hit = t.down;
                            hit.step = len - u.span - hit.step;
                            u.up.take(hit);
                        }
                    } else {
                        ff.append(b);
                        h.B.set(b, a, w, len, L);
                        t.down.take({L, u.mark, len});
                    }
                    if (end == stop) {
                        report.terminal++;
                        report.unsplit += z == 1;
                        ff.finish(a, k, L > 0);
                        bb.finish(b, k, R > 0);
                        break;
                    }
                    top = end;
                    if (!L) {
                        ff.finish(a, k, false);
                        x = F.more[a];
                        l = F.base(x, v);
                        report.next++;
                    }
                    if (!R) {
                        bb.finish(b, k, false);
                        y = B.more[b];
                        r = B.base(y, v);
                        report.next++;
                    }
                }
            }
        ff.give(h.B);
        bb.give(h.F);
        if constexpr (requires { op.advance(); })
            op.advance();
        return h;
    }
};
} // namespace zeros

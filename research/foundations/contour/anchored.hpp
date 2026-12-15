#pragma once
#include "contour.hpp"

namespace mono {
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

} // namespace mono

namespace grid {
using namespace stacks;

struct Trace {
    vector<int> dest, len;
    explicit Trace(int r) : dest(r, -1), len(r) {}
    int length(int v) const { return v; }
    bool start(const Step<Trace> &a) const { return true; }
    int label(const Step<Trace> &a, int u, int i, int v, int j, int w, int z) const {
        return z;
    }
    void match(int i, int j, int w, int z) {
        assert(z > 0);
        for (int k = 0; k < w; k++) {
            assert(dest[i + k] == -1);
            dest[i + k] = j + k;
            len[i + k] = z;
        }
    }
};
// A cyclic permutation given in a linear order starting at an arbitrary mark.
inline vector<int> nexts(const vector<int> &order) {
    vector<int> a(order.size(), -1);
    int prev = order.back();
    for (int x : order) {
        a[prev] = x;
        prev = x;
    }
    return a;
}
inline vector<int> inverse(const vector<int> &p) {
    vector<int> a(p.size(), -1);
    for (int i = 0; i < int(a.size()); i++) {
        assert(p[i] >= 0 && p[i] < int(a.size()) && a[p[i]] == -1);
        a[p[i]] = i;
    }
    return a;
}
struct Chart {
    int n, r, mark;
    vector<int> A, B, S,
        a; // successor at source, successor at image, defect and widths leaving each mark
    vector<int> C, D, b; // vertical orders and metric
    vector<int> at, other;
    vector<int> P, Q;
    vector<Byte> letter;
    Stats trace;
    explicit Chart(const mono::Order &o, int p) : Chart(o, p, Trace(o.a.size())) {}
    template <class T>
    Chart(const mono::Order &o, int p, T &&t)
        : n(o.n), r(o.a.size()), mark(p), A(nexts(o.X)), B(nexts(o.Y)), S(r), a(r), C(r, -1),
          D(r, -1), b(r), at(r, -1), other(r, -1), letter(r) {
        auto pre = inverse(B);
        assert(o.a[mark].w == 1);
        for (int i = 0; i < r; i++) {
            a[i] = o.a[A[i]].w;
            S[i] = pre[A[i]];
            letter[i] = o.a[i].label - 1;
        }
        Graph g;
        g.V = 1;
        vector<int> id(r, -1);
        for (int i = 0; i < r; i++)
            if (o.a[i].w > 1)
                id[i] = g.add(0, 0, o.a[i].w - 1, 1);
        auto place = [&](const vector<int> &order, vector<int> &t, bool left) {
            int j = 0;
            auto put = [&](int k) {
                if (k > j)
                    t.push_back(left ? g.add(0, ~j, k - j, 0) : g.add(~j, 0, k - j, 1));
                j = k;
            };
            for (int i = 0; i < r; i++)
                if (id[order[i]] >= 0) {
                    put(i);
                    t.push_back(id[order[i]]);
                }
            put(r);
        };
        place(o.X, g.X, true);
        place(o.Y, g.Y, false);
        if constexpr (requires { t.initialize(o, g, id); })
            t.initialize(o, g, id);
        trace = route(move(g), t);
        for (int i = 0; i < r; i++) {
            C[o.Y[i]] = o.X.at(t.dest[i]);
            b[o.Y[i]] = t.len[i];
        }
        for (int i = 0; i < r; i++)
            D[i] = C[S[i]];
        int j = mark, x = 0;
        do {
            assert(at[j] == -1 && b[j] >= 1);
            at[j] = x;
            P.push_back(j);
            x += b[j];
            j = C[j];
        } while (j != mark);
        assert(x == n && int(P.size()) == r);
        int begin = inverse(A)[mark];
        j = begin;
        x = 0;
        do {
            assert(other[j] == -1);
            other[j] = x;
            Q.push_back(j);
            x += b[S[j]];
            j = D[j];
        } while (j != begin);
        assert(x == n && int(Q.size()) == r);
    }
    void audit(const mono::Order &o) const {
        vector<int> h(n), rank(n), v(n, -1);
        for (auto e : o.a)
            for (int k = 0; k < e.w; k++)
                h[e.x + k] = e.y + k;
        int i = o.a[mark].x;
        for (int j = 0; j < n; j++) {
            assert(v[i] < 0);
            v[i] = j;
            rank[j] = i;
            i = h[i];
        }
        assert(i == o.a[mark].x);
        auto inv = inverse(S);
        for (i = 0; i < r; i++) {
            auto e = o.a[i];
            int x = e.x + e.w - 1;
            assert(v[x] == at[i] && v[(x + 1) % n] == other[i]);
            assert(D[inv[i]] == C[i]);
            for (int k = 1; k <= b[i]; k++)
                assert(rank[(other[inv[i]] + k) % n] == (rank[(at[i] + k) % n] + 1) % n);
        }
    }
    static pair<mono::Order, int> initial(const Block &b) {
        int x = 0, p = -1;
        vector<Run> t;
        for (auto [c, w] : b.runs) {
            if (x <= b.p && b.p < x + w) {
                int k = b.p - x;
                if (k)
                    t.push_back({c, k});
                p = t.size();
                t.push_back({c, 1});
                if (w > k + 1)
                    t.push_back({c, w - k - 1});
            } else
                t.push_back({c, w});
            x += w;
        }
        return {mono::Order::initial(t), p};
    }
};
} // namespace grid

namespace ancmin {
using namespace std;
// Offline rooted tree path minima on integer weights. Forest nodes are
// visited in depth-first preorder. All queries include the first vertex.
struct Query {
    int from, count;
};
struct Batch {
    const vector<int> &par, &pre, &key;
    int n, w;
    vector<int> size, block, marked, base, rank, sorted, depth, above;
    vector<uint64_t> mask;
    vector<vector<int>> table;
    Batch(const vector<int> &par, const vector<int> &pre, const vector<int> &key, int width = 0)
        : par(par), pre(pre), key(key), n(par.size()),
          w(width ? width : max(1, int(bit_width((unsigned)n)))), size(n, 1), block(n, -1),
          marked(n, -1), base(n, -1), rank(n), depth(n), above(n), mask(n) {
        assert(int(pre.size()) == n && int(key.size()) == n && w > 0 && w <= 64);
        for (auto it = pre.rbegin(); it != pre.rend(); ++it) {
            int j = *it, p = par[j];
            if (size[j] >= w) {
                marked[j] = table.size();
                table.emplace_back();
            } else if (p >= 0)
                size[p] += size[j];
        }
        vector<int> list;
        int start = 0;
        for (int j : pre) {
            int p = par[j];
            depth[j] = p < 0 ? 0 : depth[p] + 1;
            above[j] = p < 0 ? 0 : above[p] + (marked[p] >= 0);
            if (marked[j] >= 0)
                continue;
            if (p < 0 || marked[p] >= 0) {
                block[j] = j;
                base[j] = start;
                start += size[j];
            } else
                block[j] = block[p];
        }
        for (int i = 0; i < n; i++)
            if (marked[i] < 0)
                list.push_back(i);
        assert(int(list.size()) == start);
        sort_keys(list);
        vector<int> offset = base;
        sorted.resize(start);
        for (int j : list) {
            int b = block[j], x = offset[b]++;
            sorted[x] = j;
            rank[j] = x - base[b];
            assert(rank[j] < 64);
        }
        for (int j : pre)
            if (marked[j] < 0)
                mask[j] = (par[j] < 0 ? 0 : mask[par[j]]) | (uint64_t(1) << rank[j]);
    }
    void sort_keys(vector<int> &a) const {
        if (a.size() <= 1)
            return;
        int lo = key[a[0]], hi = lo;
        for (int x : a) {
            lo = min(lo, key[x]);
            hi = max(hi, key[x]);
        }
        if (lo == hi)
            return;
        int bits = (bit_width(unsigned(hi) - unsigned(lo)) + 1) / 2, k = 1 << bits;
        vector<int> buf(a.size()), h(k);
        for (int shift : {0, bits}) {
            auto get = [&](int j) {
                return ((unsigned(key[j]) - unsigned(lo)) >> shift) & (k - 1);
            };
            fill(h.begin(), h.end(), 0);
            for (int j : a)
                h[get(j)]++;
            int r = 0;
            for (int &b : h) {
                int t = r;
                r += b;
                b = t;
            }
            for (int j : a)
                buf[h[get(j)]++] = j;
            a.swap(buf);
        }
    }
    int better(int i, int j) const {
        if (i < 0 || j < 0)
            return i < 0 ? j : i;
        return key[i] != key[j] ? (key[i] < key[j] ? i : j) : min(i, j);
    }
    int small(int x, int stop = -1) const {
        assert(x >= 0 && marked[x] < 0);
        uint64_t w = mask[x] ^ (stop >= 0 ? mask[stop] : 0);
        assert(w);
        return sorted[base[block[x]] + countr_zero(w)];
    }
    vector<int> run(const vector<Query> &q) {
        vector<int> list(n, -1), prev(q.size()), result(q.size(), -1);
        for (int i = 0; i < int(q.size()); i++) {
            int x = q[i].from;
            assert(q[i].count > 0 && q[i].count <= depth[x] + 1);
            prev[i] = list[x];
            list[x] = i;
        }
        vector<int> path(n), top(table.size());
        for (int x : pre) {
            path[depth[x]] = x;
            if (marked[x] >= 0) {
                auto &z = table[marked[x]];
                top[above[x]] = x;
                z.clear();
                int m = x, p = par[x];
                if (p >= 0 && marked[p] < 0)
                    m = better(m, small(p));
                z.push_back(m);
                for (int k = 1; (1 << k) <= above[x] + 1; k++) {
                    int j = top[above[x] - (1 << (k - 1))];
                    z.push_back(better(z.back(), table[marked[j]][k - 1]));
                }
            }
            for (int i = list[x]; i >= 0; i = prev[i]) {
                int y = path[depth[x] + 1 - q[i].count];
                int u = above[y], v = above[x] + (marked[x] >= 0) - 1;
                if (u > v) {
                    result[i] = small(x, par[y]);
                    continue;
                }
                int high = top[u], m = high;
                if (y != high)
                    m = better(m, small(par[high], par[y]));
                if (x != top[v])
                    m = better(m, small(x));
                if (u < v) {
                    int k = bit_width(unsigned(v - u)) - 1;
                    m = better(m, table[marked[top[v]]][k]);
                    m = better(m, table[marked[top[u + (1 << k)]]][k]);
                }
                result[i] = m;
            }
        }
        return result;
    }
};
} // namespace ancmin

namespace slack {
using namespace grid;
constexpr int none = 1 << 24;
struct Hit {
    int d = none, owner = -1, pos = -1;
    Hit shift(int a, int b) const { return owner < 0 ? *this : Hit{d + a, owner, pos + b}; }
    Hit reversed(int n) const { return owner < 0 ? *this : Hit{d, owner, n - 1 - pos}; }
    void take(Hit h) {
        if (h.d < d)
            *this = h;
    }
};
struct Totals {
    long long legs = 0, queries = 0, repeats = 0, nodes = 0, marked = 0, naive = 0, maxpath = 0,
              late = 0;
};
struct Far : Trace {
    vector<Hit> old, nw, left, right, final;
    vector<int> ord;
    Hit pending;
    Totals t;
    explicit Far(int n) : Trace(n), final(n) {}
    void initialize(const mono::Order &o, const Graph &g, const vector<int> &id) {
        old.resize(g.a.size());
        ord = o.Y;
        for (int j : o.X)
            if (id[j] >= 0)
                old[id[j]] = {1, j, 0};
    }
    bool start(const Step<Far> &) const { return true; }
    void close() {
        old.swap(nw);
        nw.clear();
    }
    struct Ask {
        int start, delta, len, id;
    };
    void prepare(const Step<Far> &s) {
        evaluate(s, s.f, left, false);
        evaluate(s, s.b, right, true);
    }
    template <class P>
    void evaluate(const Step<P> &s, const JoinStream<P> &p, vector<Hit> &answer, bool reverse) {
        auto &g = s.g.a;
        auto &a = p.a;
        int n = s.n;
        t.nodes += n;
        t.legs += p.b.size();
        vector<int> par(n, -1), delta(n), pre, key(n), root(n), dist(n), stack;
        for (int k = 0; k < n; k++) {
            if (!a[k].depth)
                stack.push_back(k);
            else
                par[k] = a[k].to;
            int d = g[k].w;
            for (int j = a[k].first; j >= 0; j = a[j].sibling)
                d -= a[j].w;
            assert(d >= 0);
            for (int j = a[k].first; j >= 0; j = a[j].sibling) {
                delta[j] = d;
                d += a[j].w;
            }
        }
        while (!stack.empty()) {
            int j = stack.back();
            stack.pop_back();
            pre.push_back(j);
            if (par[j] < 0)
                root[j] = j;
            else {
                root[j] = root[par[j]];
                dist[j] = dist[par[j]] + delta[j];
            }
            key[j] = old[j].owner < 0 ? none : old[j].d - dist[j];
            for (int k = a[j].first; k >= 0; k = a[k].sibling)
                if (par[k] >= 0)
                    stack.push_back(k);
        }
        vector<ancmin::Query> q;
        vector<Ask> info;
        answer.assign(p.b.size(), {});
        for (int i = 0; i < int(p.b.size()); i++) {
            auto &l = p.b[i];
            int j = l.born;
            int d = 0, z = 0;
            int k = l.steps + int(!reverse);
            if (k && reverse && g[j].v >= 0) {
                d = delta[j];
                j = a[j].to;
                k--;
            }
            if (!k)
                continue;
            t.naive += k;
            t.maxpath = max(t.maxpath, (long long)k);
            int u = min(k, 1 + a[j].depth);
            q.push_back({j, u});
            info.push_back({j, d, z, i});
            if (u < k) {
                int r = root[j], h = a[r].to;
                assert(h >= 0 && root[h] == r);
                d += dist[j] + delta[r];
                z += a[j].sum + g[r].label;
                int y = min(k - u, 1 + a[h].depth);
                q.push_back({h, y});
                info.push_back({h, d, z, i});
                t.repeats += y < k - u;
            }
        }
        ancmin::Batch batch(par, pre, key);
        auto hit = batch.run(q);
        t.queries += q.size();
        t.marked += batch.table.size();
        for (int i = 0; i < int(q.size()); i++) {
            auto [j, d, z, id] = info[i];
            int x = hit[i];
            auto h = old[x];
            if (reverse)
                h = h.reversed(g[x].label);
            answer[id].take(h.shift(d + dist[j] - dist[x], z + a[j].sum - a[x].sum));
        }
    }
    void capture(const Step<Far> &s, int i, int j, int x, int y, int w, int z) {
        auto &l = s.f.b[i], &r = s.b.b[j];
        int a = s.f.opens(l.born) - l.x - x - w, b = s.b.opens(r.born) - r.x - y - w;
        assert(a >= 0 && b >= 0);
        pending = left[i].shift(a, 0);
        auto h = right[j].shift(b, 0).reversed(z);
        if (h.d < pending.d)
            t.late++;
        pending.take(h);
        assert(pending.owner < 0 || (pending.pos >= 0 && pending.pos < z && pending.d > 0));
    }
    int label(const Step<Far> &s, int u, int i, int v, int j, int w, int z) {
        nw.push_back(pending);
        return z;
    }
    void match(int i, int j, int w, int z) {
        Trace::match(i, j, w, z);
        assert((pending.owner < 0) == (z == 1));
        for (int k = 0; k < w; k++)
            final[ord[i + k]] = pending.shift(w - 1 - k, 0);
    }
    int donor(const Chart &c, int j) const {
        auto h = final[j];
        assert(h.owner >= 0 && h.pos >= 1 && h.pos < c.b[j]);
        return c.at[h.owner] - h.pos + 1;
    }
    void audit(const mono::Order &o, const Chart &c) const {
        vector<int> rank(c.n), name(c.n), h(c.n);
        for (int i : o.X) {
            auto e = o.a[i];
            for (int k = 0; k < e.w; k++) {
                h[e.x + k] = e.y + k;
                name[e.x + k] = i;
            }
        }
        int x = o.a[c.mark].x;
        for (int i = 0; i < c.n; i++) {
            rank[i] = x;
            x = h[x];
        }
        for (int j : c.P) {
            int w = c.b[j] - 1;
            if (w == 0)
                continue;
            auto f = final[j];
            int d = donor(c, j), start = c.at[j] + 1;
            assert(d >= 0 && d + w <= c.n);
            int r = c.n;
            for (int k = 0; k < w; k++) {
                int i = rank[start + k], b = rank[d + k];
                auto z = o.a[name[i]];
                r = min(r, z.x + z.w - 1 - i);
                assert(name[i] == name[b] && b - i == f.d);
                if (k + 1 == f.pos)
                    assert(f.owner == name[i] && b == z.x + z.w - 1);
            }
            assert(r == f.d);
        }
    }
};
} // namespace slack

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

namespace trim {
using namespace slack;
struct Gap {
    int id, x, d, w;    // destination [x,x+w), source [d,d+w)
    int lo = 0, hi = 0; // incident destinations in rank order
    int a = 0, b = 0;   // prefix and suffix paid as literals
    int len() const { return max(0, w - a - b); }
    void charge(int l, int r) {
        assert((l <= x || r >= x + w) && x < r && x + w > l);
        if (l <= x)
            a = max(a, min(w, r - x));
        else
            b = max(b, x + w - l);
    }
};
struct Measures {
    long long total = 0, loops = 0, arcs = 0, cyclic = 0, work = 0, parts = 0, price = 0,
              forced = 0, removed = 0, shortened = 0, copies = 0, all = 0, bytes = 0,
              pieces = 0, guards = 0, back = 0, drop = 0, units = 0, runs = 0, cmd = 0;
    int peak = 0, depth = 0, most = 0;
};
struct Plan {
    vector<Gap> v;
    vector<int> order;
    int n, T;
    Measures s;
    Plan(int n, int T) : n(n), T(T) {}
    explicit Plan(const Chart &c, const Far &f, int K) : n(c.n), T(K) {
        vector<int> ix(c.r);
        for (int i : c.P) {
            ix[i] = v.size();
            if (c.b[i] > T) {
                int d = f.donor(c, i), x = c.at[i] + 1, w = c.b[i] - 1;
                assert(min(d, x) >= 0 && max(d, x) + w <= n && d != x);
                v.push_back({i, x, d, w});
                s.total += w;
            }
        }
        ranges([&](int i) { return ix[f.final[v[i].id].owner]; });
    }
    template <class Locate> void ranges(Locate locate) {
        for (int i = 0; i < int(v.size()); i++) {
            auto &a = v[i];
            int p = locate(i);
            int l = p, r = p;
            while (l && v[l - 1].x + v[l - 1].w > a.d)
                l--;
            while (r < int(v.size()) && v[r].x < a.d + a.w)
                r++;
            assert(l <= r);
            a.lo = l;
            a.hi = r;
            s.arcs += r - l;
            s.loops += l <= i && i < r;
        }
    }
    void walk(bool backward = false) {
        vector<Byte> state(v.size());
        vector<int> cursor(v.size()), st;
        auto enter = [&](int j) {
            st.push_back(j);
            state[j] = 1;
            cursor[j] = backward ? v[j].hi : v[j].lo;
            s.depth = max(s.depth, int(st.size()));
        };
        for (int i = 0; i < int(v.size()); i++)
            if (!state[i]) {
                enter(i);
                while (!st.empty()) {
                    int u = st.back();
                    auto &x = v[u];
                    if (backward ? cursor[u] <= x.lo : cursor[u] >= x.hi) {
                        order.push_back(u);
                        state[u] = 2;
                        st.pop_back();
                        continue;
                    }
                    int j = backward ? --cursor[u] : cursor[u]++;
                    if (j == u)
                        continue;
                    if (!state[j])
                        enter(j);
                    else if (state[j] == 1) {
                        v[j].charge(x.d, x.d + x.w);
                        s.back++;
                    }
                }
            }
        close();
    }
    void close() {
        int d = 0;
        for (auto &x : v) {
            int w = x.len();
            if (w < x.w) {
                s.price += x.w - w;
                s.parts++;
                s.most = max(s.most, x.w - w);
                s.forced += !w;
            }
            if (w < T) {
                s.drop += w;
                s.removed++;
                x.a = x.w;
                x.b = 0;
                continue;
            }
            if (x.x + x.a > d)
                s.runs += (x.x + x.a - d + 4094) / 4095;
            d = x.x + x.a + w;
            s.copies++;
            s.bytes += w;
            s.shortened += w < x.w;
            int p = abs(x.d - x.x);
            while (p < w) {
                s.units++;
                p *= 2;
            }
            s.units++;
        }
        if (d < n)
            s.runs += (n - d + 4094) / 4095;
        s.cmd = n - s.bytes + 4 * s.runs + 8 * s.units + 32;
    }
    // Independent SCC count, ignoring self overlaps
    void components() {
        int m = v.size();
        vector<vector<int>> in(m);
        for (int i = 0; i < m; i++)
            for (int j = v[i].lo; j < v[i].hi; j++)
                in[j].push_back(i);
        vector<Byte> seen(m);
        vector<int> st;
        for (auto it = order.rbegin(); it != order.rend(); ++it)
            if (!seen[*it]) {
                int n = 0, w = 0;
                seen[*it] = 1;
                st.push_back(*it);
                while (!st.empty()) {
                    int j = st.back();
                    st.pop_back();
                    n++;
                    w += v[j].w;
                    for (int u : in[j])
                        if (!seen[u]) {
                            seen[u] = 1;
                            st.push_back(u);
                        }
                }
                if (n > 1) {
                    s.parts += 0;
                    s.cyclic += n;
                    s.work += w;
                    s.pieces++;
                    s.peak = max(s.peak, n);
                }
            }
    }
};
} // namespace trim

namespace carve {
using namespace trim;
struct Access {
    const mono::Order &o;
    long long queries = 0, comparisons = 0;
    explicit Access(const mono::Order &o) : o(o) {}
    // Locate one translated rank. This reference accelerates no predecessors.
    template <bool inv> int step(int &x) {
        auto &order = inv ? o.Y : o.X;
        auto it = lower_bound(order.begin(), order.end(), x, [&](int j, int x) {
            auto y = o.a[j];
            comparisons++;
            return (inv ? y.y : y.x) + y.w <= x;
        });
        assert(it != order.end());
        auto y = o.a[*it];
        queries++;
        x += inv ? y.x - y.y : y.y - y.x;
        return y.label - 1;
    }
    void front(int i, int k, vector<Byte> &v) {
        auto y = o.a[i];
        int x = y.y + y.w - 1;
        for (int j = 0; j < k; j++)
            v.push_back(step<false>(x));
    }
    void tail(int i, int k, vector<Byte> &v) {
        auto y = o.a[i];
        int x = y.x + y.w - 1, u = v.size();
        v.resize(u + k);
        while (k)
            v[u + --k] = step<true>(x);
    }
};
struct Commands {
    literal::Plan p;
    explicit Commands(const Plan &a)
        : p(a.n, a.T >= 32   ? 32
                 : a.T >= 16 ? 16
                 : a.T >= 8  ? 8
                 : a.T >= 4  ? 4
                             : 1) {
        p.copies.reserve(a.s.units);
        p.runs.reserve(a.s.runs);
        p.stream.reserve(a.n - a.s.bytes + 32);
    }
    void put(int d, int s, int k) {
        assert(min(d, s) >= 0 && k > 0 && max(d, s) + k <= p.n && abs(d - s) >= k);
        if (k < p.k)
            p.k = 1;
        p.copies.push_back(spans::Job{p.n - d - k, p.n - s - k, k, 0}.pack());
    }
    void copy(int d, int s, int k) {
        int b = abs(d - s);
        assert(b > 0);
        if (b >= k) {
            put(d, s, k);
            return;
        }
        if (s < d) {
            put(d, s, b);
            while (b < k) {
                int i = min(k - b, b);
                put(d + b, d, i);
                b += i;
            }
        } else {
            put(d + k - b, d + k, b);
            while (b < k) {
                int i = min(k - b, b);
                put(d + k - b - i, d + k - i, i);
                b += i;
            }
        }
    }
    void flush(int a, int b) {
        for (int k = a; k < b;) {
            unsigned l = min(b - k, 4095);
            p.runs.push_back(unsigned(p.n - k - l) | (l << 20));
            k += l;
        }
    }
    template <class Provider> void build(const Chart &t, const Plan &z, Provider &look) {
        int from = 0, j = 0;
        for (int i : t.P) {
            p.stream.push_back(t.letter[i]);
            int w = t.b[i] - 1;
            if (!w)
                continue;
            if (w < z.T) {
                look.front(i, w, p.stream);
                continue;
            }
            auto x = z.v[j++];
            assert(x.id == i);
            if (!x.len()) {
                look.front(i, w, p.stream);
                continue;
            }
            if (x.a)
                look.front(i, x.a, p.stream);
            flush(from, x.x + x.a);
            from = x.x + x.w - x.b;
            if (x.b)
                look.tail(t.C[i], x.b, p.stream);
        }
        flush(from, p.n);
        reverse(p.runs.begin(), p.runs.end());
        reverse(p.stream.begin(), p.stream.end());
        p.stream.resize(p.stream.size() + 32);
        for (int i : z.order) {
            auto x = z.v[i];
            if (x.len())
                copy(x.x + x.a, x.d + x.a, x.len());
        }
        assert(p.bytes() == size_t(z.s.cmd) && p.amount() == size_t(p.n - z.s.bytes) &&
               p.runs.size() == size_t(z.s.runs) && p.copies.size() == size_t(z.s.units));
    }
};
} // namespace carve

namespace rolling {
using namespace grid;
// low end for forward words, high end for reverse state order.
// For an overlength state use any word as a stand-in. Such a state cannot
// participate in a request short enough to take its bits from the buffer.
template <class U> struct Windows {
    static constexpr int W = sizeof(U) * 8;
    vector<U> pool;
    int cycles = 0, repeated = 0;
    static U tail(U x, int k) { return k == W ? U(0) : x >> k; }
    static U head(U x, int k) { return k == W ? U(0) : x << k; }
    static U expand(U x, int d, bool rev) {
        if (!d)
            return U(0);
        if (d >= W)
            return x;
        const int r = W % d;
        const U series = ((~U(0) / ((U(1) << d) - 1)) >> r);
        if (!rev)
            return U(x * (U(1) + (series << d)));
        U block = x >> (W - d);
        return U(((block << r) * series) | (r ? block >> (d - r) : U(0)));
    }
    template <class P>
    Windows(const Graph &g, const vector<U> &word, const JoinStream<P> &p, bool rev)
        : pool(word.size()) {
        const auto &a = p.a;
        int n = a.size();
        assert(n == int(pool.size()));
        vector<Byte> state(n);
        vector<int> path;
        auto add = [&](int j, U rest) {
            int b = min(W, 8 * g.a[j].label);
            return rev ? U(head(word[j], W - b) | tail(rest, b)) : U(word[j] | head(rest, b));
        };
        for (int i = 0; i < n; i++)
            if (!state[i]) {
                int j = i;
                while (j >= 0 && !state[j]) {
                    state[j] = 1;
                    path.push_back(j);
                    j = a[j].to;
                }
                U x = 0;
                if (j >= 0 && state[j] == 1) {
                    cycles++;
                    int w = 0;
                    for (int h = int(path.size()) - 1;; h--) {
                        int k = path[h];
                        w = min(W, w + min(W, 8 * g.a[k].label));
                        x = add(k, x);
                        if (k == j)
                            break;
                    }
                    if (w < W)
                        repeated++;
                    x = expand(x, w, rev);
                } else if (j >= 0)
                    x = pool[j];
                U start = x;
                bool loop = j >= 0 && state[j] == 1;
                while (!path.empty()) {
                    int k = path.back();
                    path.pop_back();
                    state[k] = 2;
                    x = pool[k] = add(k, x);
                    if (loop && k == j)
                        assert(x == start);
                }
            }
    }
    U read(int j, int bytes, bool rev) const {
        if (bytes <= 0 || bytes > int(sizeof(U)))
            return U(0);
        int s = W - 8 * bytes;
        return rev ? pool[j] >> s : pool[j] & (~U(0) >> s);
    }
};
} // namespace rolling

namespace gather {
using namespace carve;
// A short-arc implementation. Scan each leg once, before the zipper.
// The batched minima in slack.hpp are the comparison on long paths.
template <int T> struct Value : Far {
    static_assert(T == 8 || T == 16);
    using U = conditional_t<T == 8, uint64_t, __uint128_t>;
    struct Word {
        U text = 0;
        int n = 0;
    };
    vector<U> oldw, nextw, shorts;
    vector<Word> F, B;
    long long groups = 0, wide = 0, longgroups = 0, entries = 0;
    U made = 0;
    // 0 scans, 1 forces the deterministic path method, 2 selects per direction.
    int mode = 0;
    long long cyclic = 0, tiny = 0, exactPass = 0, ordinaryPass = 0;
    explicit Value(int r) : Far(r), shorts(r) {}
    void initialize(const mono::Order &o, const Graph &g, const vector<int> &id) {
        Far::initialize(o, g, id);
        oldw.resize(g.a.size());
        for (int j : o.X)
            if (id[j] >= 0)
                oldw[id[j]] = U(o.a[j].label - 1);
    }
    bool start(const Step<Value> &) const { return true; }
    void prepare(const Step<Value> &s) {
        run(s, s.f, false, left, F);
        run(s, s.b, true, right, B);
    }
    void run(const Step<Value> &s, const JoinStream<Value> &p, bool rev, vector<Hit> &ans,
             vector<Word> &words) {
        if (mode) {
            long long work = 0;
            for (auto l : p.b)
                work += l.steps;
            if (mode == 1 || work > 4LL * (s.n + p.b.size())) {
                exactPass++;
                evaluate(s, p, ans, rev);
                rolling::Windows<U> h(s.g, oldw, p, rev);
                cyclic += h.cycles;
                tiny += h.repeated;
                words.assign(p.b.size(), {});
                for (int k = 0; k < s.n; k++)
                    for (int i = p.a[k].head; i >= 0; i = p.b[i].bymeet) {
                        auto l = p.b[i];
                        int j = l.born, len = l.len;
                        if (!rev)
                            len += s.g.a[k].label;
                        else if (l.steps && s.g.a[j].v >= 0) {
                            len -= s.g.a[j].label;
                            j = p.a[j].to;
                        }
                        assert(len >= 0);
                        words[i] = {h.read(j, len, rev), len};
                    }
                return;
            }
        }
        ordinaryPass++;
        auto &a = p.a;
        auto &g = s.g.a;
        int n = a.size();
        vector<int> delta(n);
        for (int k = 0; k < n; k++) {
            auto e = g[k];
            int d = rev ? (e.v < 0 ? 0 : s.f.a[k].w) : (e.u < 0 ? 0 : s.b.a[k].w);
            for (int j = a[k].first; j >= 0; j = a[j].sibling) {
                delta[j] = d;
                d += a[j].w;
            }
            assert(a[k].first < 0 || d == g[k].w);
        }
        ans.assign(p.b.size(), {});
        words.assign(p.b.size(), {});
        for (int i = 0; i < int(p.b.size()); i++) {
            auto l = p.b[i];
            int j = l.born, d = 0, count = l.steps + int(!rev);
            if (count && rev && g[j].v >= 0) {
                d = delta[j];
                j = a[j].to;
                count--;
            }
            Hit h;
            Word val;
            t.naive += count;
            t.maxpath = max(t.maxpath, (long long)count);
            for (int k = 0; k < count; k++) {
                auto len = g[j].label;
                if (old[j].owner >= 0) {
                    auto r = rev ? old[j].reversed(len) : old[j];
                    h.take(r.shift(d, val.n));
                }
                if (val.n + len <= T && len) {
                    if (!rev)
                        val.text |= oldw[j] << (val.n * 8);
                    else
                        val.text = (len < T ? val.text << (len * 8) : U(0)) | oldw[j];
                }
                val.n += len;
                d += delta[j];
                j = a[j].to;
            }
            ans[i] = h;
            words[i] = val;
        }
    }
    void capture(const Step<Value> &s, int i, int j, int x, int y, int w, int z) {
        auto &l = s.f.b[i], &r = s.b.b[j];
        int a = s.f.opens(l.born) - l.x - x - w, b = s.b.opens(r.born) - r.x - y - w;
        pending = left[i].shift(a, 0);
        pending.take(right[j].shift(b, 0).reversed(z));
        made = 0;
        assert(F[i].n + B[j].n == z);
        if (z <= T)
            made = F[i].text | (B[j].n ? B[j].text << (F[i].n * 8) : U(0));
    }
    int label(const Step<Value> &s, int u, int i, int v, int j, int w, int z) {
        nw.push_back(pending);
        nextw.push_back(made);
        return z;
    }
    void match(int i, int j, int w, int z) {
        Far::match(i, j, w, z);
        groups++;
        wide += z > 1;
        longgroups += z > T;
        if (z > 1 && z <= T)
            for (int k = 0; k < w; k++)
                shorts[ord[i + k]] = made >> 8;
    }
    void close() {
        Far::close();
        oldw.swap(nextw);
        nextw.clear();
    }
    void check(const Chart &t, const vector<Byte> &pre) const {
        for (int j : t.P)
            if (t.b[j] <= T && t.b[j] > 1) {
                auto u = shorts[j];
                for (int k = 1; k < t.b[j]; k++) {
                    assert(Byte(u) == pre[t.n - 1 - t.at[j] - k]);
                    u >>= 8;
                }
            }
    }
};
template <int T> struct Provider : Access {
    const Chart &t;
    const Value<T> &a;
    Provider(const mono::Order &o, const Chart &t, const Value<T> &a) : Access(o), t(t), a(a) {}
    void front(int i, int k, vector<Byte> &v) {
        if (t.b[i] <= T) {
            int pos = v.size();
            v.resize(pos + k);
            memcpy(v.data() + pos, &a.shorts[i], k);
        } else
            Access::front(i, k, v);
    }
};
} // namespace gather

namespace stems {
using namespace gather;
struct Factor {
    int r, q, first;
    vector<int> root, end, entry, where, offset;
    vector<Byte> letters;
    vector<int> id;
    Graph g;
    Factor(const mono::Order &o, int p) : r(o.a.size()), where(r, -1), offset(r), id(r, -1) {
        vector<int> to(r, -1);
        vector<Byte> head(r, 1);
        int x = 0, y = 0;
        while (x < r && y < r) {
            int i = o.X[x], j = o.Y[y];
            auto l = o.a[i], h = o.a[j];
            int a = l.x + l.w, b = h.y + h.w;
            if (a == b && i != p) {
                head[i] = 0;
                to[j] = i;
            }
            x += a <= b;
            y += b <= a;
        }
        g.V = 1;
        for (int i : o.X)
            if (o.a[i].w > 1)
                id[i] = g.add(0, 0, o.a[i].w - 1, 1);
        for (int i : o.X)
            if (head[i]) {
                int u = root.size();
                if (i == p)
                    first = u;
                root.push_back(i);
                int j = i, d = 0;
                while (true) {
                    assert(j >= 0 && where[j] < 0);
                    where[j] = u;
                    offset[j] = d++;
                    letters.push_back(Byte(o.a[j].label - 1));
                    if (to[j] < 0)
                        break;
                    j = to[j];
                }
                end.push_back(j);
            }
        q = root.size();
        assert(q > 0 && int(letters.size()) == r);
        auto place = [&](const vector<int> &order, vector<int> &out, bool outwards) {
            int u = 0, k = 0;
            auto flush = [&]() {
                if (k > u)
                    out.push_back(outwards ? g.add(0, ~u, k - u, 0) : g.add(~u, 0, k - u, 1));
                u = k;
            };
            for (int i : order) {
                if (id[i] >= 0) {
                    flush();
                    out.push_back(id[i]);
                }
                if (outwards && head[i]) {
                    assert(root[k] == i);
                    k++;
                }
                if (!outwards && to[i] < 0) {
                    entry.push_back(where[i]);
                    k++;
                }
            }
            flush();
            assert(k == q);
        };
        place(o.X, g.X, true);
        place(o.Y, g.Y, false);
        assert(g.verify() == o.n - r + q);
    }
};
template <int T> struct Pattern {
    using U = typename Value<T>::U;
    static constexpr uint64_t mask = (1 << 20) - 1;
    int first, n, q, wide;
    vector<Byte> letters;
    vector<uint64_t> meta;
    vector<U> value;
    vector<int> roots;
    Stats s;
    long long steps = 0, reports = 0;
    int start(int i) const { return meta[i] >> 40; }
    int size(int i) const {
        return (i + 1 == q ? int(letters.size()) : start(i + 1)) - start(i);
    }
    int gap(int i) const { return (meta[i] >> 20) & mask; }
    int next(int i) const { return meta[i] & mask; }
    int owner(int i) const { return int(value[i] & mask); }
    int delta(int i) const { return int((value[i] >> 20) & ((1 << 21) - 1)) - (1 << 20); }
    int tail(int i) const { return int(value[i] >> 41); }
    size_t weight() const {
        return letters.size() + meta.size() * 8 + value.size() * sizeof(U) + roots.size() * 4;
    }
    Pattern(const mono::Order &o, int p, int mode = 0) : n(o.n), wide(0) {
        Factor a(o, p);
        first = a.first;
        q = a.q;
        letters = move(a.letters);
        roots = move(a.root);
        Value<T> t(q);
        t.mode = mode;
        t.initialize(o, a.g, a.id);
        t.ord = a.entry;
        s = route(move(a.g), t);
        steps = t.t.naive;
        reports = t.groups;
        meta.resize(q);
        value.resize(q);
        for (int i = 0; i < q; i++) {
            int j = a.entry[i], dest = t.dest[i], w = t.len[i] - 1, x = a.end[j];
            assert(dest >= 0 && dest < q && w >= 0);
            meta[j] = uint64_t(dest) | (uint64_t(w) << 20);
            if (w < T)
                value[j] = t.shorts[j];
            else {
                wide++;
                auto h = t.final[j];
                int origin = a.where[h.owner], rel = a.offset[h.owner] - h.pos + 1;
                assert(origin >= 0 && abs(rel) < (1 << 20));
                value[j] = U(origin) | (U(rel + (1 << 20)) << 20) | (U(x) << 41);
            }
        }
        for (int j = 0, b = 0; j < q; j++) {
            meta[j] |= uint64_t(b) << 40;
            b += a.offset[a.end[j]] + 1;
        }
    }
    vector<int> place(Plan &z) const {
        int j = first, d = 0;
        vector<int> pos(q), ix(q), order;
        order.reserve(q);
        z.v.reserve(wide);
        do {
            pos[j] = d;
            ix[j] = z.v.size();
            order.push_back(j);
            d += size(j);
            int w = gap(j);
            if (w >= T) {
                z.v.push_back({j, d, -1, w});
                z.s.total += w;
            }
            d += w;
            j = next(j);
            assert(int(order.size()) <= q);
        } while (j != first);
        assert(int(order.size()) == q && d == n);
        for (auto &x : z.v) {
            x.d = pos[owner(x.id)] + delta(x.id);
            assert(x.d >= 0 && x.d + x.w <= n && x.d != x.x);
        }
        z.ranges([&](int i) { return ix[owner(z.v[i].id)]; });
        return order;
    }
    literal::Plan compile(Access &h, Measures *stats = nullptr) const {
        Plan z(n, T);
        auto chain = place(z);
        z.walk();
        if (stats)
            *stats = z.s;
        Commands a(z);
        auto &p = a.p;
        auto &w = p.stream;
        int k = 0, from = 0;
        for (int j : chain) {
            int b = start(j), len = size(j);
            w.insert(w.end(), letters.data() + b, letters.data() + b + len);
            int u = gap(j);
            if (!u)
                continue;
            if (u < T) {
                int v = w.size();
                w.resize(v + u);
                memcpy(w.data() + v, &value[j], u);
                continue;
            }
            auto x = z.v[k++];
            assert(x.id == j);
            if (!x.len()) {
                h.front(tail(j), u, w);
                continue;
            }
            if (x.a)
                h.front(tail(j), x.a, w);
            a.flush(from, x.x + x.a);
            from = x.x + x.w - x.b;
            if (x.b)
                h.tail(roots[next(j)], x.b, w);
        }
        a.flush(from, n);
        reverse(w.begin(), w.end());
        w.resize(w.size() + 32);
        reverse(p.runs.begin(), p.runs.end());
        for (int i : z.order) {
            auto x = z.v[i];
            if (x.len())
                a.copy(x.x + x.a, x.d + x.a, x.len());
        }
        assert(p.bytes() == size_t(z.s.cmd) && p.amount() == size_t(n - z.s.bytes));
        return move(a.p);
    }
};
} // namespace stems

namespace closed {
using namespace stems;
struct Record {
    // 20+20+20+20+21 bits. Two 64-bit words.
    uint64_t data, ref;
    static constexpr uint64_t mask = (1 << 20) - 1;
    static uint64_t fields(int beg, int next, int length) {
        assert(min({beg, next, length}) >= 0 && max({beg, next, length}) <= int(mask));
        return uint64_t(beg) | (uint64_t(next) << 20) | (uint64_t(length) << 40);
    }
    int begin() const { return data & mask; }
    int next() const { return (data >> 20) & mask; }
    int len() const { return data >> 40; }
    int owner() const { return ref & mask; }
    int offset() const { return int(ref >> 20) - (1 << 20); }
    void give(int id, int off) {
        assert(id >= 0 && id <= int(mask) && abs(off) < (1 << 20));
        ref = uint64_t(id) | (uint64_t(off + (1 << 20)) << 20);
    }
};
struct Extra {
    long long walks = 0, steps = 0, shorts = 0, skips = 0, visits = 0, cut = 0;
    int depth = 0, longest = 0;
};
struct Reel {
    int n = 0, k = 0, first = -1;
    vector<Record> a;
    vector<Byte> raw;
    int size(int i) const {
        int h = i + 1 == int(a.size()) ? int(raw.size()) : a[i + 1].begin();
        return h - a[i].begin();
    }
    size_t weight() const { return sizeof(Record) * a.size() + raw.size(); }
    template <int T> explicit Reel(const stems::Pattern<T> &s) : n(s.n), k(T) {
        struct Name {
            int id = -1, rel = 0;
        };
        vector<Name> stamp(s.q);
        vector<Byte> initial(s.q);
        initial[s.first] = 1;
        for (int i = 0; i < s.q; i++)
            if (s.gap(i) >= T)
                initial[s.next(i)] = 1;
        a.reserve(s.wide + 1);
        for (int i = 0; i < s.q; i++)
            if (initial[i]) {
                int j = i, p = a.size(), b = raw.size();
                if (i == s.first)
                    first = p;
                for (;;) {
                    assert(stamp[j].id == -1);
                    stamp[j] = {p, int(raw.size()) - b};
                    int l = s.start(j);
                    raw.insert(raw.end(), s.letters.data() + l,
                               s.letters.data() + l + s.size(j));
                    if (s.gap(j) >= T)
                        break;
                    if (int w = s.gap(j)) {
                        int u = raw.size();
                        raw.resize(u + w);
                        memcpy(raw.data() + u, &s.value[j], w);
                    }
                    if (s.next(j) == s.first)
                        break;
                    j = s.next(j);
                }
                a.push_back({uint64_t(j), 0});
            }
        int pos = 0;
        // Compute starts of the already packed records in one more pass over stems.
        vector<int> span(a.size());
        for (int j = 0; j < s.q; j++)
            span[stamp[j].id] += s.size(j) + (s.gap(j) < T ? s.gap(j) : 0);
        for (int i = 0; i < int(a.size()); i++) {
            int j = int(a[i].data), u = s.gap(j);
            a[i].data = Record::fields(pos, stamp[s.next(j)].id, u >= T ? u : 0);
            if (u >= T) {
                auto p = stamp[s.owner(j)];
                a[i].give(p.id, p.rel + s.delta(j));
            }
            pos += span[i];
        }
        assert(pos == int(raw.size()) && first >= 0);
    }
    struct Fill {
        const Reel &r;
        Plan z;
        int tail = -1;
        Extra e;
        explicit Fill(const Reel &r) : r(r), z(r.n, r.k) {
            vector<int> pos(r.a.size(), -1);
            int d = 0, j = r.first;
            z.v.reserve(r.a.size());
            do {
                assert(pos[j] < 0);
                auto x = r.a[j];
                pos[j] = z.v.size();
                d += r.size(j);
                if (x.len()) {
                    z.v.push_back({j, d, 0, x.len()});
                    z.s.total += x.len();
                    d += x.len();
                } else {
                    assert(x.next() == r.first);
                    tail = j;
                }
                j = x.next();
            } while (j != r.first);
            assert(d == r.n);
            for (auto &x : z.v) {
                auto h = r.a[x.id];
                int y = pos[h.owner()];
                x.d = (y ? z.v[y - 1].x + z.v[y - 1].w : 0) + h.offset();
                assert(x.d >= 0 && x.d + x.w <= r.n && x.d != x.x);
            }
            z.ranges([&](int i) { return pos[r.a[z.v[i].id].owner()]; });
            z.walk();
        }
        // Walk until an original literal is found, keeping the longest
        // common interval of this itinerary. No dense answer object.
        void ask(int i, int offset, int length, vector<Byte> &dst) {
            while (length) {
                int j = i, y = z.v[i].x + offset, w = length, depth = 0;
                e.walks++;
                for (;;) {
                    e.steps++;
                    depth++;
                    assert(depth <= r.n);
                    auto &x = z.v[j];
                    int d = x.d - x.x;
                    assert(x.x <= y && y + w <= x.x + x.w && d);
                    if (d > 0 && y + d < x.x + x.w) {
                        int jump = (x.x + x.w - 1 - y) / d;
                        y += jump * d;
                        w = min(w, x.x + x.w - y);
                        e.skips += jump;
                    } else if (d < 0 && y + d >= x.x) {
                        int jump = (y - x.x) / (-d);
                        y += jump * d;
                        w = min(w, x.x - d - y);
                        e.skips += jump;
                    }
                    y += d;
                    int lo = x.lo, hi = x.hi;
                    while (lo < hi) {
                        e.visits++;
                        int v = (lo + hi) / 2;
                        if (z.v[v].x + z.v[v].w <= y)
                            lo = v + 1;
                        else
                            hi = v;
                    }
                    if (lo >= x.hi || y < z.v[lo].x) {
                        int m = lo == int(z.v.size()) ? tail : z.v[lo].id;
                        int p = lo ? z.v[lo - 1].x + z.v[lo - 1].w : 0;
                        assert(m >= 0 && p <= y);
                        int start = y - p;
                        w = min(w, r.size(m) - start);
                        assert(w > 0);
                        auto a = r.raw.data() + r.a[m].begin() + start;
                        dst.insert(dst.end(), a, a + w);
                        break;
                    }
                    j = lo;
                    w = min(w, z.v[j].x + z.v[j].w - y);
                    assert(w > 0);
                }
                e.depth = max(e.depth, depth);
                e.longest = max(e.longest, w);
                offset += w;
                length -= w;
                e.cut += w;
            }
        }
        literal::Plan compile() {
            Commands a(z);
            auto &p = a.p;
            int from = 0;
            auto letters = [&](int id) {
                auto h = r.raw.data() + r.a[id].begin();
                p.stream.insert(p.stream.end(), h, h + r.size(id));
            };
            for (int i = 0; i < int(z.v.size()); i++) {
                auto &x = z.v[i];
                letters(x.id);
                if (x.a)
                    ask(i, 0, x.a, p.stream);
                if (!x.len())
                    continue;
                a.flush(from, x.x + x.a);
                from = x.x + x.w - x.b;
                if (x.b)
                    ask(i, x.w - x.b, x.b, p.stream);
            }
            if (tail >= 0)
                letters(tail);
            a.flush(from, r.n);
            reverse(p.runs.begin(), p.runs.end());
            reverse(p.stream.begin(), p.stream.end());
            p.stream.resize(p.stream.size() + 32);
            for (int i : z.order) {
                auto x = z.v[i];
                if (x.len())
                    a.copy(x.x + x.a, x.d + x.a, x.len());
            }
            assert(e.cut == z.s.price + z.s.drop && p.bytes() == size_t(z.s.cmd));
            return move(a.p);
        }
    };
};
} // namespace closed

namespace live {
using namespace closed;
struct Cell {
    int x, w, d, key;
    int end() const { return x + w; }
};
struct Frame {
    int id, cursor, a, b;
};
struct Stats {
    int anchors = 0, edges = 0, cycles = 0, critical = 0, asked = 0, maxdepth = 0, steps = 0,
        runs = 0, pieces = 0, orders = 0, live = 0, probes = 0;
};
struct Supply {
    int n, k, first;
    vector<Record> a;
    vector<Byte> v; // reversed literal stream in physical storage order with left guard
    explicit Supply(Reel r) : n(r.n), k(r.k), first(r.first), a(move(r.a)), v(32) {
        v.insert(v.end(), r.raw.rbegin(), r.raw.rend());
    }
    size_t bytes() const { return sizeof(Record) * a.size() + v.size(); }
};
template <bool debug> struct Write {
    int n;
    Byte *out;
    vector<Byte> seen;
    explicit Write(int n, Byte *out) : n(n), out(out) {
        if constexpr (debug)
            seen.resize(n);
    }
    void claim(int x, int w) {
        if constexpr (debug) {
            assert(w > 0 && x >= 0 && x + w <= n);
            for (int i = x; i < x + w; i++) {
                assert(!seen[i]);
                seen[i] = 1;
            }
        }
    }
    void text(int x, int w, const Byte *last) {
        claim(x, w);
        // Appending in f order is prepending in answer order.
        if (w <= 32 && n - x >= 32)
            memcpy(out + n - x - 32, last - 32, 32);
        else
            memcpy(out + n - x - w, last - w, w);
    }
    void put(int d, int s, int w) {
        if constexpr (debug) {
            assert(min(d, s) >= 0 && max(d, s) + w <= n && w > 0 && abs(d - s) >= w);
            for (int i = s; i < s + w; i++)
                assert(seen[i]);
        }
        claim(d, w);
        literal::Plan::swim<1>(out + n - d - w, out + n - s - w, w);
    }
    void move(int d, int s, int w) {
        int h = abs(d - s);
        assert(h);
        if (h >= w)
            return put(d, s, w);
        if (s < d) {
            put(d, s, h);
            while (h < w) {
                int l = min(h, w - h);
                put(d + h, d, l);
                h += l;
            }
        } else {
            put(d + w - h, d + w, h);
            while (h < w) {
                int l = min(h, w - h);
                put(d + w - h - l, d + w - l, l);
                h += l;
            }
        }
    }
    void audit() const {
        if constexpr (debug)
            assert(find(seen.begin(), seen.end(), Byte(0)) == seen.end());
    }
};
template <bool debug = false, bool bounded = false> struct Resolve {
    Write<debug> w;
    vector<Cell> a;
    vector<Frame> st;
    vector<int> state;
    Stats m;
    long long budget = 0;
    int pending = -1, left = 0, done = 0;
    explicit Resolve(int n, Byte *out) : w(n, out) {}
    void place(const Supply &h) {
        struct Pos {
            int d, index;
        };
        vector<Pos> pos(h.a.size());
        int d = 0, j = h.first;
        int n = h.a.size(), b = h.v.size() - 32;
        a.reserve(n);
        do {
            int i = a.size();
            auto x = h.a[j];
            int start = x.begin(), end = j + 1 == n ? b : h.a[j + 1].begin();
            int l = end - start;
            assert(l > 0);
            pos[j] = {d, i};
            w.text(d, l, h.v.data() + h.v.size() - start);
            d += l;
            if (x.len()) {
                a.push_back({d, x.len(), x.offset(), x.owner()});
                d += x.len();
            } else
                assert(x.next() == h.first);
            j = x.next();
        } while (j != h.first);
        assert(d == h.n);
        for (auto &x : a) {
            auto t = pos[x.key];
            x.d += t.d;
            x.key = t.index;
            assert(x.x != x.d && x.d >= 0 && x.d + x.w <= h.n);
        }
    }
    int next(int start, int x, bool exceptional = false) {
        int lo = start;
        while (lo && a[lo - 1].end() > x)
            lo--;
        while (lo < int(a.size()) && a[lo].end() <= x)
            lo++;
        if constexpr (debug)
            m.probes += 1 + abs(lo - start);
        if constexpr (bounded)
            if (exceptional)
                budget -= 1 + abs(lo - start);
        return lo;
    }
    // A demand is one new, previously unfilled prefix or suffix of an
    // active target. No symbolic edges outlive the ordered records.
    bool ask(int i, int l, int r) {
        if constexpr (bounded) {
            pending = i;
            left = done = l;
        }
        if constexpr (debug) {
            m.asked += r - l;
            m.cycles++;
        }
        while (l < r) {
            int j = i, y = l, k = r - l, b = 0;
            while (true) {
                if constexpr (bounded)
                    if (budget <= 0)
                        return false;
                if constexpr (debug) {
                    m.steps++;
                    b++;
                    assert(b <= w.n);
                }
                auto &x = a[j];
                int d = x.d - x.x;
                assert(x.x <= y && y + k <= x.end() && d);
                if (d > 0 && y + d < x.end()) {
                    y += ((x.end() - 1 - y) / d) * d;
                    k = min(k, x.end() - y);
                } else if (d < 0 && y + d >= x.x) {
                    y += ((y - x.x) / (-d)) * d;
                    k = min(k, x.x - d - y);
                }
                y += d;
                j = next(x.key, y, true);
                if (j == int(a.size()) || y < a[j].x) {
                    if (j != int(a.size()))
                        k = min(k, a[j].x - y);
                    assert(k > 0);
                    w.put(l, y, k);
                    break;
                }
                k = min(k, a[j].end() - y);
                assert(k > 0);
            }
            if constexpr (debug) {
                m.maxdepth = max(m.maxdepth, b);
                m.runs++;
            }
            l += k;
            if constexpr (bounded)
                done = l;
        }
        if constexpr (bounded)
            pending = -1;
        return true;
    }
    bool charge(int index, const Cell &u) {
        auto &h = st[index];
        auto &x = a[h.id];
        int l = max(x.x + h.a, u.d), r = min(x.end() - h.b, u.d + u.w);
        if (l >= r)
            return true;
        if (!ask(h.id, l, r))
            return false;
        if (l == x.x + h.a)
            h.a += r - l;
        else {
            assert(r == x.end() - h.b);
            h.b += r - l;
        }
        return true;
    }
    void visit(int i) {
        auto &x = a[i];
        st.push_back({i, next(x.key, x.d), 0, 0});
        state[i] = int(st.size());
        if constexpr (debug)
            m.live = max(m.live, int(st.size()));
    }
    bool run() {
        state.resize(a.size());
        for (int t = 0; t < int(a.size()); t++)
            if (!state[t]) {
                visit(t);
                while (!st.empty()) {
                    auto &h = st.back();
                    int i = h.id;
                    auto &x = a[i];
                    if (h.cursor < int(a.size()) && a[h.cursor].x < x.d + x.w) {
                        int j = h.cursor++;
                        if constexpr (debug)
                            m.edges++;
                        if (j == i)
                            continue;
                        int y = state[j];
                        if (y == 0)
                            visit(j);
                        else if (y > 0 && !charge(y - 1, x))
                            return false;
                    } else {
                        int k = x.w - h.a - h.b;
                        if (k)
                            w.move(x.x + h.a, x.d + h.a, k);
                        if constexpr (debug)
                            m.pieces += k > 0;
                        state[i] = -1;
                        st.pop_back();
                    }
                }
            }
        w.audit();
        return true;
    }
};
} // namespace live

namespace resume {
using namespace live;
struct Report {
    int commands = 0, left = 0, sections = 0, jobs = 0, partial = 0;
    long long wires = 0, spent = 0;
    bool fast = false;
};
template <bool debug> Report apply(Resolve<debug, true> &z, long long limit) {
    Report s;
    z.budget = limit;
    s.fast = z.run();
    s.spent = limit - z.budget;
    if (s.fast)
        return s;
    vector<orbit::Box> v;
    orbit::Want want;
    for (int i = 0; i < int(z.a.size()); i++) {
        int k = z.state[i];
        if (k < 0)
            continue;
        auto x = z.a[i];
        int l = x.x, r = x.end();
        if (k > 0) {
            auto f = z.st[k - 1];
            assert(f.id == i);
            l += f.a;
            r -= f.b;
        }
        auto add = [&](int b, int e) {
            if (e > b) {
                s.left += e - b;
                v.push_back({b, x.d + b - x.x, e - b});
                want.emplace_back(b, e);
            }
        };
        if (i != z.pending || z.left == z.done)
            add(l, r);
        else {
            assert(l <= z.left && z.done < r);
            s.partial = z.done - z.left;
            add(l, z.left);
            add(z.done, r);
        }
    }
    assert(s.left);
    s.commands = v.size();
    orbit::Tour t(z.w.n, v);
    s.sections = t.a.size();
    if constexpr (debug)
        assert(t.resolves());
    dye::Paint h(2 * z.w.n);
    dye::Layout l;
    h.layout = &l;
    t.generate(h, true);
    orbit::Cover take(h, l, want);
    s.jobs = take.a.size();
    s.wires = h.stat.wires;
    for (auto a : take.a) {
        if (a.kind < 2)
            z.w.put(a.dst, a.src, a.len);
        else {
            assert(a.kind == spans::Job::DOWN);
            z.w.move(a.dst - a.len, a.dst - a.len + a.src, a.len);
        }
    }
    z.w.audit();
    return s;
}
} // namespace resume

namespace test_orbit {
using namespace closed;
struct Compare {
    vector<orbit::Box> c;
    dye::Paint h;
    dye::Layout l;
    optional<orbit::Cover> one;
    int intervals = 0;
    explicit Compare(const Reel &r, bool certify = true) : h(2 * r.n) {
        vector<int> at(r.a.size());
        int j = r.first, k = 0;
        do {
            auto x = r.a[j];
            at[j] = k;
            k += r.size(j) + x.len();
            auto p = r.raw.data() + x.begin();
            h.src.insert(h.src.end(), p, p + r.size(j));
            j = x.next();
        } while (j != r.first);
        assert(k == r.n);
        for (int i = 0; i < int(r.a.size()); i++)
            if (r.a[i].len()) {
                auto x = r.a[i];
                c.push_back({at[i] + r.size(i), at[x.owner()] + x.offset(), x.len()});
            }
        orbit::Tour t(r.n, c);
        intervals = t.a.size();
        if (certify && !t.resolves())
            abort();
        h.layout = &l;
        t.generate(h);
        one.emplace(h, l);
    }
    vector<Byte> execute() const {
        vector<Byte> out(h.n);
        orbit::spell<true>(h, out.data());
        int n = h.n / 2;
        assert(equal(out.begin(), out.begin() + n, out.begin() + n));
        out.resize(n);
        assert(one->execute<true>(h) == out);
        return vector<Byte>(out.rbegin(), out.rend());
    }
};
} // namespace test_orbit

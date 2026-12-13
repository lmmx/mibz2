#pragma once
#include "../contour/contour.hpp"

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
};
} // namespace mono

namespace grid {

inline vector<int> nexts(const vector<int> &order) {
    vector<int> a(order.size(), -1);
    int prev = order.back();
    for (int x : order) {
        a[prev] = x;
        prev = x;
    }
    return a;
}

struct Chart {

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

namespace literal {
struct Plan {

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
};
} // namespace literal

namespace closed {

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

struct Reel {
    int n = 0, k = 0, first = -1;
    Reel() = default;
    vector<Record> a;
    vector<Byte> raw;
    int size(int i) const {
        int h = i + 1 == int(a.size()) ? int(raw.size()) : a[i + 1].begin();
        return h - a[i].begin();
    }
    size_t weight() const { return sizeof(Record) * a.size() + raw.size(); }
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

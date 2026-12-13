#pragma once
#include "mono.hpp"
namespace retime {
using mono::Order;
constexpr int INF = INT_MAX;
struct Range {
    int l = -1, h = -1;
};
template <int B = 64> struct Dist {
    static_assert(B > 0 && B <= 64);
    struct Group {
        uint64_t a[B + 1] = {}, live = 0;
        int idx[B]{}, count = 0;
        void append(int lo, int hi, int v) {
            assert(0 <= lo && lo < hi && hi <= B && count < B);
            auto b = 1ull << count;
            a[lo] ^= b;
            a[hi] ^= b;
            live |= b;
            idx[count++] = v;
        }
        void prepare() {
            for (int i = 1; i < B; i++)
                a[i] ^= a[i - 1];
        }
    };
    struct Node {
        int head = -1;
        bool on = false;
    };
    struct Req {
        int id, next;
    };
    int n, blocks;
    vector<vector<Group>> small;
    vector<Node> tree;
    vector<Req> records;
    vector<int> d, q;
    void attach(int i, int k, int v) {
        auto &h = tree[k * blocks + i].head;
        records.push_back({v, h});
        h = int(records.size()) - 1;
    }
    void tiny(int lo, int hi, int v) {
        int p = lo / B;
        auto &z = small[p];
        if (z.empty() || z.back().count == B)
            z.emplace_back();
        z.back().append(lo - B * p, hi - B * p, v);
    }
    void link(int lo, int hi, int v) {
        assert(0 <= lo && lo < hi && hi <= n);
        int l = lo / B, r = (hi - 1) / B;
        if (l == r)
            return tiny(lo, hi, v);
        tiny(lo, (l + 1) * B, v);
        tiny(r * B, hi, v);
        if (++l >= r)
            return;
        int k = bit_width(unsigned(r - l)) - 1;
        attach(l, k, v);
        attach(r - (1 << k), k, v);
    }
    void see(int v, int z) {
        if (d[v] == INF) {
            d[v] = z;
            q.push_back(v);
        }
    }
    void wake(int i, int k, int z) {
        auto &t = tree[k * blocks + i];
        if (t.on)
            return;
        t.on = true;
        for (int a = t.head; a >= 0; a = records[a].next)
            see(records[a].id, z);
        int h = 1 << k;
        if (i >= h)
            wake(i - h, k + 1, z);
        if (i + 2 * h <= blocks)
            wake(i, k + 1, z);
    }
    explicit Dist(const vector<Range> &ranges)
        : n(ranges.size()), blocks((n + B - 1) / B), small(blocks),
          tree(bit_width(unsigned(blocks)) * blocks), d(n, INF) {
        for (int i = 0; i < n; i++) {
            auto [l, h] = ranges[i];
            if (l < 0)
                see(i, 0);
            else
                link(l, h, i);
        }
        for (auto &b : small)
            for (auto &g : b)
                g.prepare();
        for (int i = 0; i < int(q.size()); i++) {
            int x = q[i], z = d[x] + 1;
            for (auto &g : small[x / B]) {
                uint64_t m = g.a[x % B] & g.live;
                g.live ^= m;
                while (m) {
                    see(g.idx[countr_zero(m)], z);
                    m &= m - 1;
                }
            }
            wake(x / B, 0, z);
        }
    }
};
struct Edge {
    int u, v, w;
};
struct End {
    int label = -1, next = -1;
};
struct Graph {
    int r;
    vector<Edge> e;
    vector<int> mass, label;
    vector<End> lead[2];
    explicit Graph(const Order &o) : r(o.a.size()), mass(r), label(r) {
        assert(r >= 1);
        for (int i = 0; i < r; i++) {
            auto &a = o.a[o.X[i]];
            label[i] = a.label;
            mass[i] = a.w;
        }
        vector<int> id(r);
        for (int i = 0; i < r; i++)
            id[o.X[i]] = i;
        for (auto &z : lead)
            z.resize(2 * r);
        int l = 0, h = 0;
        while (l < r && h < r) {
            int u = id[o.Y[l]], v = h;
            auto a = o.a[o.Y[l]], b = o.a[o.X[h]];
            int begin = max(a.y, b.x), end = min(a.y + a.w, b.x + b.w);
            assert(begin < end);
            e.push_back({u, v, end - begin});
            if (begin == a.y)
                lead[1][2 * u] = {a.label, v};
            if (begin == b.x)
                lead[0][2 * v] = {a.label, u};
            if (end == a.y + a.w)
                lead[1][2 * u + 1] = {a.label, v};
            if (end == b.x + b.w)
                lead[0][2 * v + 1] = {a.label, u};
            l += end == a.y + a.w;
            h += end == b.x + b.w;
        }
        assert(l == r && h == r);
    }
    vector<Range> intervals(int side) const {
        vector<Range> b(2 * r - 1);
        for (int j = 0; j < 2 * r - 1; j++) {
            auto a = lead[side][j], c = lead[side][j + 1];
            assert(a.label > 0 && c.label > 0);
            if (a.label == c.label) {
                assert(a.next >= 0 && a.next <= c.next && c.next < r);
                b[j] = {2 * a.next, 2 * c.next + 1};
            }
        }
        return b;
    }
    template <int B = 64> vector<int> limits(int side) const {
        auto d = Dist<B>(intervals(side)).d;
        for (int i = 0; i < r; i++)
            d[i] = d[2 * i];
        d.resize(r);
        return d;
    }
};
} // namespace retime

#pragma once
#include "phase.hpp"
namespace cocycle {
using namespace phase;
enum class Output { ordinal, add, xorlabel, digit, nonA, literal, inert };
struct Head {
    int to = -1, v = 0;
    bool operator==(const Head &) const = default;
};
struct Pair {
    int n = 0;
    U x = 0;
    bool operator<(const Pair &b) const { return tie(n, x) < tie(b.n, b.x); }
};
struct Action {
    int target;
    Pair p;
    int mask;
};
struct Coded {
    Output mode;
    vector<int> label, depth, code, letters;
    int root, last, h, split = 0;
    using Fan = array<Head, 2>;
    vector<Fan> edge;
    int add(int x, int y) const {
        if (mode == Output::add || mode == Output::ordinal)
            return Byte(x + y);
        return x ^ y;
    }
    int sub(int x, int y) const {
        if (mode == Output::add || mode == Output::ordinal)
            return Byte(x - y);
        return x ^ y;
    }
    int value(int j, int i) const {
        switch (mode) {
        case Output::ordinal:
            return i;
        case Output::add:
        case Output::xorlabel:
            return j;
        case Output::digit:
            return min(j, 2);
        case Output::nonA:
            return j != 0;
        case Output::literal:
            return j >= 2;
        case Output::inert:
            return 0;
        }
        abort();
    }
    explicit Coded(const V &l, Output mode, int ceiling = 20, bool end = true)
        : mode(mode), label(l.size(), -1), depth(l), code(l.size()), last(l.size() - 1),
          h(ceiling) {
        int count[21]{}, open[21] = {1};
        for (int z : l)
            count[z]++;
        int W = *max_element(l.begin(), l.end());
        for (int i = 1; i <= W; i++) {
            open[i] = 2 * open[i - 1] - count[i];
            assert(open[i] >= 0);
        }
        assert(!open[W]);
        h = min(h, W);
        // Canonical words at depth d in order.
        vector<V> lev(W + 1);
        for (int j = 0; j <= last; j++)
            lev[l[j]].push_back(j);
        for (int i = 1; i <= W; i++) {
            int q = (1 << i) - open[i] - count[i];
            for (auto j : lev[i]) {
                code[j] = q++;
                if (i <= h && !(j == last && end)) {
                    label[j] = value(j, letters.size());
                    letters.push_back(j);
                }
            }
        }
        Head tmp[260];
        map<array<int, 3>, int> unique;
        edge.push_back({});
        for (int i = h; i >= 1; i--) {
            auto load = [&](int p) -> Head {
                if (p < open[i])
                    return tmp[p];
                int v = label[lev[i][open[i] + count[i] - 1 - p]];
                return v < 0 ? Head{} : Head{0, v};
            };
            for (int u = 0; u < open[i - 1]; u++) {
                Head a = load(2 * u + 1), b = load(2 * u);
                if (a.to < 0 && b.to < 0) {
                    tmp[u] = {};
                    continue;
                }
                int first = i == 1 ? 0 : (a.to >= 0 ? a.v : b.v);
                if (a.to >= 0)
                    a.v = sub(a.v, first);
                if (b.to >= 0)
                    b.v = sub(b.v, first);
                auto [it, ins] =
                    unique.emplace(array<int, 3>{a.to, b.to, add(a.v, b.v)}, edge.size());
                // root is unique, so its first edge need not pay zero
                if (ins) {
                    edge.push_back({a, b});
                    split += a.to >= 0 && b.to >= 0;
                } else
                    assert(edge[it->second] == (Fan{a, b}));
                tmp[u] = {it->second, first};
            }
        }
        root = tmp[0].to;
        assert(root < 0 || root + 1 == (int)edge.size());
    }
    Action run(int s, int v, int d) const {
        Action a{s, {0, 0}, 0};
        for (int i = 0; i < d; i++) {
            int x = (v >> (d - i - 1)) & 1;
            auto [k, y] = edge[a.target][x];
            if (k < 0) {
                a.target = -1;
                a.p.x &= ((U(1) << (8 * a.p.n)) - 1);
                break;
            }
            int f = a.p.n * 8;
            if (mode == Output::add || mode == Output::ordinal) {
                int val = int(a.p.x >> f) + y;
                if (mode == Output::ordinal)
                    assert(val < 256);
                a.p.x = (a.p.x & ((U(1) << f) - 1)) | (U(Byte(val)) << f);
            } else
                a.p.x ^= U(y) << f;
            if (k == 0) {
                a.p.n++;
                a.mask |= 1 << i;
            }
            a.target = k ? k : root;
        }
        return a;
    }
    int step(int s, int x) const {
        if (s < 0)
            return -1;
        int k = edge[s][x].to;
        return k ? k : root;
    }
    V image(int v, int d) const {
        set<int> a;
        if (root > 0)
            a.insert(root);
        for (int q = 1; q <= root; q++) {
            int s = q;
            for (int i = d - 1; i >= 0; i--)
                s = step(s, (v >> i) & 1);
            if (s > 0)
                a.insert(s);
        }
        return V(a.begin(), a.end());
    }
    int width(int d) const {
        int m = 0;
        for (int i = 0; i < (1 << d); i++)
            m = max(m, int(image(i, d).size()));
        return m;
    }
    bool ordinary(int j) const { return label[j] >= 0; }
    void check() const {
        assert(root > 0);
        for (int j = 0; j <= last; j++) {
            int s = root, pay = 0;
            for (int i = depth[j] - 1; i >= 0; i--) {
                auto z = edge[s][code[j] >> i & 1];
                s = z.to;
                pay = add(pay, z.v);
                if (s < 0)
                    break;
                assert(!s == (!i));
            }
            assert((s < 0) == !ordinary(j));
            if (s == 0)
                assert(label[j] == pay);
        }
        if (mode == Output::ordinal) {
            for (int i = 1; i <= root; i++)
                for (auto p : edge[i])
                    assert(p.v >= 0 && p.v <= last);
        }
    }
};
} // namespace cocycle

#pragma once
// Serial audit of the data dependencies in the parallel construction.
// Trusted finite instances with fold width <= 30. Omitted children have zero visits.
#include "measure.hpp"
#include <functional>
#include <random>

namespace bands {
using namespace measure;
using V = vector<int>;
struct Node {
    int depth, n;
    array<int, 2> child{-1, -1};
    Bits split;
    Directory dir;
    explicit Node(int h, int u, Bits a) : depth(h), n(u), split(move(a)), dir(split) {}
    bool leaf() const { return split.empty(); }
    int rank(int i, int b) const {
        const int k = dir.ones(split, i);
        return b ? k : i - k;
    }
};
using Tree = vector<Node>;
// Both orders contain the description, by distinct stores at known offsets.
struct Record {
    int from, s, to, t, len;
    bool operator==(const Record &r) const = default;
};
struct Stats {
    long long rec = 0, jobs = 0, calls = 0, bound = 0, wraps = 0, translated = 0, pulled = 0,
              pushed = 0, fields = 0, head = 0, asked = 0;
    void add(const Stats &s) {
        rec += s.rec;
        jobs += s.jobs;
        calls += s.calls;
        bound += s.bound;
        wraps += s.wraps;
        translated += s.translated;
        pulled += s.pulled;
        pushed += s.pushed;
        fields += s.fields;
        head += s.head;
        asked += s.asked;
    }
};
inline void transfer(Bits &a, int i, const Bits &b, int j, int len, long long &chunks) {
    for (int u = 0; u < len; u += 64) {
        int d = min(64, len - u);
        put(a, i + u, take(b, j + u, d), d);
        chunks++;
    }
}
struct Aux {
    int local = -1;
    Bits change, marks, fields;
    Directory rank{{}};
    V select;
    void resize(int n) {
        change = blank(n);
        marks = blank(n);
        local = -1;
        fields.clear();
        select.clear();
    }
};
struct Maps {
    int b;
    vector<vector<Record>> src, dst;
    Stats st;
    Maps(const Tree &t, int w) : b(w), src(t.size()), dst(t.size()) {}
    bool active(const Node &z) const { return !z.leaf() && z.depth % b == 0; }
    static Maps initial(const Tree &t) {
        Maps ans(t, 1);
        for (int id = 0; id < int(t.size()); id++) {
            auto &a = t[id];
            if (a.leaf())
                continue;
            auto push = [&](int s, int e) {
                int k = bit(a.split, s), to = a.child[k], first = a.rank(s, k);
                assert(to >= 0 && e > s && first + e - s <= t[to].n);
                Record r{id, s, to, first, e - s};
                ans.src[id].push_back(r);
                ans.dst[to].push_back(r);
                ans.st.rec++;
            };
            int s = 0;
            U carry = 0;
            for (int j = 0; j < int(a.split.size()); j++) {
                U x = a.split[j], d = (x ^ ((x << 1) | carry)) & low(min(64, a.n - j * 64));
                if (!j)
                    d &= ~U(1);
                for (; d; d &= d - 1) {
                    int e = j * 64 + countr_zero(d);
                    push(s, e);
                    s = e;
                }
                carry = x >> 63;
            }
            push(s, a.n);
        }
        return ans;
    }

    // Cut the original tree at exactly d decision levels below this entrance.
    template <class F> static void walk(const Tree &t, int id, int end, F &visit) {
        auto &z = t[id];
        bool stop = z.leaf() || z.depth == end;
        visit(id, stop);
        if (!stop)
            for (int i : z.child)
                if (i >= 0)
                    walk(t, i, end, visit);
    }
    static void down(const Tree &t, int id, int end, int pre, vector<Aux> &a, V &y, Stats &st) {
        st.calls++;
        auto &z = t[id];
        auto &u = a[id];
        assert(0 <= pre && pre <= z.n);
        if (z.leaf() || z.depth == end) {
            y[u.local] = u.rank.ones(u.marks, pre);
        } else
            for (int k : {0, 1})
                if (z.child[k] >= 0)
                    down(t, z.child[k], end, z.rank(pre, k), a, y, st);
    }
    Maps fold(const Tree &t, int d) const {
        assert(d > b && d % b == 0 && d <= 30);
        Maps ans(t, d);
        vector<Aux> a(t.size());
        const int f = 2 * d;
        const U P = U(1) << d;
        for (int id = 0; id < int(t.size()); id++) {
            if (!ans.active(t[id]))
                continue;
            const int end = t[id].depth + d;
            V order, exits;
            auto register_node = [&](int i, bool stop) {
                if (!stop && t[i].depth % b)
                    return;
                a[i].resize(t[i].n);
                order.push_back(i);
                if (stop) {
                    a[i].local = exits.size();
                    exits.push_back(i);
                }
            };
            walk(t, id, end, register_node);
            assert(exits.size() <= P);
            auto &st = ans.st;
            for (auto it = order.rbegin(); it != order.rend(); ++it) {
                int i = *it;
                if (a[i].local >= 0)
                    continue;
                for (auto r : src[i]) {
                    transfer(a[i].change, r.s, a[r.to].change, r.t, r.len, st.pulled);
                    mark(a[i].change, r.s);
                }
            }
            a[id].marks = a[id].change;
            for (int i : order) {
                auto &v = a[i];
                if (i != id)
                    for (auto r : dst[i])
                        transfer(v.marks, r.t, a[r.from].marks, r.s, r.len, st.pushed);
                v.rank = Directory(v.marks);
                v.fields = blank(f * v.rank.c.back());
                if (v.local >= 0) {
                    each(v.marks, [&](int s) { v.select.push_back(s); });
                    ans.dst[i].resize(v.select.size());
                    for (int j = 0; j < int(v.select.size()); j++)
                        put(v.fields, f * j, U(v.local) | ((U(j) & (P - 1)) << d), f);
                }
            }
            for (auto it = order.rbegin(); it != order.rend(); ++it) {
                int i = *it;
                auto &v = a[i];
                if (v.local >= 0)
                    continue;
                for (auto r : src[i]) {
                    auto &u = a[r.to];
                    int lo = v.rank.ones(v.marks, r.s),
                        len = v.rank.ones(v.marks, r.s + r.len) - lo;
                    int at = u.rank.ones(u.marks, r.t);
                    assert(at + len == u.rank.ones(u.marks, r.t + r.len));
                    st.asked += len;
                    st.translated += (len > 0);
                    transfer(v.fields, lo * f, u.fields, at * f, len * f, st.fields);
                }
            }
            auto &root = a[id];
            V start;
            each(root.marks, [&](int pos) { start.push_back(pos); });
            st.head += exits.size();
            const int m = start.size();
            assert(m && !start[0]);
            start.push_back(t[id].n);
            V y(exits.size());
            for (int j = 0; j < m; j++) {
                if (j && (U(j) & (P - 1)) == 0) {
                    down(t, id, end, start[j], a, y, st);
                    st.jobs++;
                    st.bound += 2 * P - 1;
                }
                U key = take(root.fields, j * f, f);
                int l = key & (P - 1);
                int to = exits.at(l);
                int base = y.at(l), pos = base + ((U((key >> d) - base)) & (P - 1));
                st.wraps += U(pos) >= P;
                int first = a[to].select.at(pos);
                Record r{id, start[j], to, first, start[j + 1] - start[j]};
                assert(first + r.len <= t[to].n && !ans.dst.at(to).at(pos).len);
                ans.src[id].push_back(r);
                ans.dst[to][pos] = r;
                st.rec++;
            }
        }
        assert(ans.st.calls <= ans.st.bound && ans.st.bound <= 2 * ans.st.rec);
        return ans;
    }
    // Tree built in parent-before-child order. The caller supplies fields only
    // at the sending side. One result per occurrence, even for identical names.
    long long relay(const Tree &t, vector<Bits> &msg, int f, bool along) const {
        long long chunks = 0;
        for (int j = 0; j < int(t.size()); j++) {
            int i = along ? j : int(t.size()) - 1 - j;
            auto &list = along ? dst[i] : src[i];
            if (list.empty())
                continue;
            msg[i] = blank(t[i].n * f);
            for (auto r : list) {
                if (along)
                    transfer(msg[i], r.t * f, msg[r.from], r.s * f, r.len * f, chunks);
                else
                    transfer(msg[i], r.s * f, msg[r.to], r.t * f, r.len * f, chunks);
            }
        }
        return chunks;
    }
};
} // namespace bands

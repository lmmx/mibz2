#pragma once
#include "decisions.hpp"
namespace decisions {
struct Segment {
    int x, to, dist, q, last;
    U word; // low digit first, q>0 means use a period except at the failure
    int letter(int b, int j) const {
        assert(0 <= j && j < dist);
        if (q && j + 1 == dist && last >= 0)
            return last;
        return int(word >> (b * (q ? j % q : j))) & ((1 << b) - 1);
    }
};
struct Leaf {
    int target, dist, used;
    U word;
};
// Decode the split lists in their physical L order. This reference implements
// the requested wavelet batch explicitly with scalar stable interleaving.
// No LF transitions or rank queries are used by that batch.
struct Trees {
    const Select &s;
    vector<Leaf> leaves;
    Info &stats;
    const Index &ix;
    struct Node {
        Interval a;
        vector<pair<int, int>> next;
        int h = -1;
    };
    vector<Node> nodes;
    int grow(Interval a, int d, U w) {
        stats.maxdepth = max(stats.maxdepth, d);
        assert(d <= 2 * s.k);
        bool end = d > 0 && (s.mark.at(a.l) || s.periodic.at(a.l));
        int u = nodes.size();
        nodes.push_back({a, {}, -1});
        if (end) {
            stats.leaves++;
            int g = leaves.size();
            nodes[u].h = g;
            leaves.push_back({a.l, d, 0, w});
        } else {
            stats.nodes++;
            stats.list += a.n;
            int before = leaves.size();
            ix.children(a, [&](int c, Interval z) {
                int i = grow(z, d + 1, w | (U(c) << (ix.b * d)));
                nodes[u].next.emplace_back(c, i);
            });
            int h = leaves.size() - before;
            assert(h > 0);
            if (nodes[u].next.size() > 1) {
                stats.branch++;
                stats.decisions += a.n;
                stats.bitplanes += bit_width(unsigned(h - 1)) * ((a.n + 63) / 64);
                stats.leafwork += int64_t(bit_width(unsigned(h - 1))) * a.n;
            } else
                stats.single++;
        }
        return u;
    }
    V read(int t) const {
        const Node &u = nodes[t];
        if (u.h >= 0)
            return V(u.a.n, u.h);
        if (u.next.size() == 1)
            return read(u.next[0].second);
        vector<V> sub;
        sub.reserve(u.next.size());
        V ptr(u.next.size());
        array<int, 256> id;
        for (auto [c, j] : u.next) {
            id[c] = sub.size();
            sub.push_back(read(j));
        }
        V v(u.a.n);
        for (int i = 0; i < u.a.n; i++) {
            int k = id[ix.at(u.a.l + i)];
            v[i] = sub[k][ptr[k]++];
        }
        for (int j = 0; j < int(sub.size()); j++)
            assert(ptr[j] == int(sub[j].size()));
        return v;
    }
    Trees(const Select &a, vector<Segment> &out) : s(a), stats(a.stats), ix(a.ix) {
        for (auto z : s.roots) {
            leaves.clear();
            nodes.clear();
            int root = grow(z, 0, 0);
            auto v = read(root);
            for (int i = 0; i < z.n; i++) {
                auto &h = leaves[v[i]];
                out.push_back({z.l + i, h.target + h.used++, h.dist, 0, 0, h.word});
            }
        }
        assert(stats.periodic + stats.list == ix.n);
    }
};
struct Transfer {
    int n, b, p;
    vector<Segment> a;
    Bits cuts;
    V prefix;
    Segment initial{-1, -1, 0, 0, 0, 0};
    Info stats;
    explicit Transfer(const Index &ix, int p, int k) : n(ix.n), b(ix.b), p(p), cuts(n) {
        Select s(ix, k, stats);
        Trees ordinary(s, a);
        phases(s, p);
        for (auto v : a) {
            assert(!cuts.at(v.x) && v.dist > 0);
            cuts.set(v.x);
            stats.maxgap = max(stats.maxgap, v.dist);
        }
        int mass = 0, count = 0;
        for (int j = 0; j < cuts.word_count(); j++) {
            prefix.push_back(count);
            count += popcount(cuts.w[j]);
        }
        vector<Segment> sorted(count);
        assert(count == int(a.size()));
        for (auto v : a) {
            assert(cuts.at(v.to));
            sorted[number(v.x)] = v;
            mass += v.dist;
        }
        a.swap(sorted);
        assert(mass + stats.silent == n);
        if (initial.x < 0 && !cuts.at(p)) {
            assert(!s.periodic.at(p));
            int j = p, t = 0;
            U m = 0;
            while (!cuts.at(j)) {
                assert(t < 2 * k && !s.periodic.at(j));
                m |= U(ix.at(j)) << (t++ * b);
                j = ix.f(j);
            }
            initial = {p, j, t, 0, 0, m};
        }
    }
    int number(int i) const {
        assert(cuts.at(i));
        return prefix[i / 64] + popcount(cuts.w[i / 64] & circulation::mask(i % 64));
    }
    void phases(const Select &s, int p) {
        vector<Byte> seen(s.type.size());
        for (int i = 0; i < int(s.type.size()); i++) {
            auto row = s.type[i];
            int q = row.q;
            if (!q || seen[i])
                continue;
            Key x = row.row.key;
            int mark = -1;
            for (int j = 0; j < q; j++) {
                auto g = s.names.find(x);
                if (g != s.names.end()) {
                    auto e = s.type[g->second].row.rows;
                    if (e.l <= p && p < e.end()) {
                        mark = p - e.l;
                        break;
                    }
                }
                x = s.before(x, q);
            }
            Key u = x;
            vector<Interval> r;
            vector<Phase> h;
            V c;
            for (int j = 0; j < q; j++) {
                auto g = s.names.find(u);
                Interval a{0, 0};
                if (g != s.names.end()) {
                    auto v = g->second;
                    assert(!seen[v] && s.type[v].q == q);
                    seen[v] = 1;
                    a = s.type[v].row.rows;
                }
                r.push_back(a);
                c.push_back(s.digit(u, q - 1));
                h.emplace_back(a.n);
                h.back().death = s.ix.misses(a, c.back());
                u = s.before(u, q);
            }
            assert(x == u);
            stats.families++;
            for (int j = 0; j < q; j++) {
                int k = (j + 1) % q;
                auto z = s.ix.extend(r[j], c[j]);
                if (z.n) {
                    h[k].left = z.l - r[k].l;
                    assert(r[k].l <= z.l && z.end() <= r[k].end());
                }
                assert(z.n == r[j].n - h[j].death.count());
            }
            Census z(h, mark);
            stats.add(z.work);
            stats.silent += z.work.cycles * q;
            stats.births += z.paths.size();
            V dummy;
            vector<U> words(q);
            for (int j = 0; j < q; j++)
                for (int d = 0; d < q; d++)
                    words[j] |= U(c[(j + d) % q]) << (d * b);
            auto segment = [&](circulation::Slot f, circulation::Slot g, int d) {
                int x = r[f.phase].l + f.pos;
                U w = words[f.phase];
                if (g.phase < 0)
                    return Segment{x, x, d, q, -1, w};
                int u = r[g.phase].l + g.pos;
                return Segment{x, s.ix.f(u), d, q, s.ix.at(u), w};
            };
            for (auto v : z.paths) {
                auto e = segment(v.from, v.to, v.steps);
                stats.period_steps += e.dist;
                a.push_back(e);
            }
            if (mark >= 0) {
                assert(initial.x < 0);
                initial = segment({0, mark}, z.target, z.remaining);
            }
        }
        assert(stats.births == stats.firsts);
    }
    vector<Byte> emit() const {
        vector<Byte> ans;
        ans.reserve(n);
        int x = p;
        auto step = [&](Segment z) {
            assert(z.x == x && z.dist > 0);
            for (int j = 0; j < z.dist && int(ans.size()) < n; j++)
                ans.push_back(z.letter(b, j));
            x = z.to;
        };
        if (initial.x >= 0) {
            if (initial.q && initial.last < 0) {
                step(initial);
                for (int i = 0; int(ans.size()) < n; i++) {
                    Byte t = ans[i];
                    ans.push_back(t);
                }
            } else
                step(initial);
        }
        if (int(ans.size()) < n) {
            int j = ans.size(), reach = x;
            do {
                step(a[number(x)]);
            } while (x != reach && int(ans.size()) < n);
            for (int i = j; int(ans.size()) < n; i++) {
                Byte t = ans[i];
                ans.push_back(t);
            }
        }
        reverse(ans.begin(), ans.end());
        return ans;
    }
};
} // namespace decisions

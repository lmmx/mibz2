#pragma once
#include "../choices/decision_orbit.hpp"
#include "stops.hpp"
#include "checkpoints.hpp"
namespace interrupted {
using namespace decisions;
using stops::Tape;
using Bytes = vector<Byte>;
struct Cost {
    stops::Counts schedule;
    long long ordinary = 0, loop = 0, open = 0, segments = 0, pieces = 0, requests = 0,
              digits = 0;
};
struct Point {
    int group, offset, row;
    auto operator<=>(const Point &) const = default;
};
struct Path {
    int to;
    Bytes word;
};
// Build one short sparse tree per original root, lifting arbitrary
// alphabet choices by binary branching. Instead of assigning absent
// leaves and padding, read the actual stop and continuation lists.
struct Forest {
    const Select &s;
    const Index &ix;
    const Bits &ask;
    Cost &w;
    vector<Segment> &seg;
    vector<Point> &cut;
    struct Node {
        int x = -1, y = -1, leaf = -1, n = 0;
        Tape stop, pass;
        V which;
    };
    struct Group {
        int id;
        Tape u;
    };
    struct Packet {
        int c;
        Group g;
    };
    vector<Node> a;
    vector<Leaf> dest;
    V marks, depth;
    Group group(span<Packet> q, Bytes rows, const Tape &flag, V which) {
        int n = rows.size();
        assert(flag.n == n && q.size() > 0);
        if (q.size() == 1 && which.empty())
            return move(q[0].g);
        Node u;
        u.which = move(which);
        Tape split;
        Group x{}, y{};
        if (q.size() == 1) {
            split.run(0, n);
            x = move(q[0].g);
            y.id = -1;
        } else {
            int cut = q[q.size() / 2].c;
            Bytes l, r;
            for (int c : rows) {
                bool high = c >= cut;
                split.push(high, 1);
                (high ? r : l).push_back(c);
            }
            Tape f, g;
            f.run(0, l.size());
            g.run(0, r.size());
            x = group(q.first(q.size() / 2), move(l), f, {});
            y = group(q.subspan(q.size() / 2), move(r), g, {});
        }
        u.x = x.id;
        u.y = y.id;
        auto c = stops::compiler.lift(split, flag, x.u, y.u, u.stop, u.pass, w.schedule);
        u.n = c.n;
        int id = a.size();
        a.push_back(move(u));
        return {id, move(c)};
    }
    Group grow(Interval range, int d, U word) {
        assert(d <= 2 * s.k);
        if (d > 0 && (s.mark.at(range.l) || s.periodic.at(range.l))) {
            int id = a.size();
            a.emplace_back();
            a.back().n = range.n;
            a.back().leaf = dest.size();
            dest.push_back({range.l, d, 0, word});
            Tape u;
            u.run(0, range.n);
            return {id, move(u)};
        }
        Tape flag;
        V which;
        for (int j = 0; j < range.n; j += 64) {
            int count = min(64, range.n - j);
            U bits = ask.get(range.l + j) & circulation::mask(count);
            flag.push(bits, count);
            for (U e = bits; e; e &= e - 1) {
                which.push_back(int(marks.size()));
                marks.push_back(range.l + j + countr_zero(e));
                depth.push_back(d);
            }
        }
        vector<Packet> children;
        ix.children(range, [&](int c, Interval z) {
            children.push_back({c, grow(z, d + 1, word | (U(c) << (d * ix.b)))});
        });
        if (children.size() == 1 && which.empty())
            return move(children[0].g);
        sort(children.begin(), children.end(), [](auto &a, auto &b) { return a.c < b.c; });
        Bytes v(range.n);
        if (children.size() > 1)
            for (int j = 0; j < range.n; j++)
                v[j] = ix.at(range.l + j);
        return group(children, move(v), flag, move(which));
    }
    V read(int k) const {
        if (k < 0)
            return {};
        auto &u = a[k];
        if (u.leaf >= 0)
            return V(u.n, u.leaf);
        V sub[2] = {read(u.x), read(u.y)}, v;
        int f = 0, g = 0, p[2]{};
        for (int i = 0; i < u.n; i++) {
            if (u.stop.bit(i))
                v.push_back(~u.which.at(f++));
            else {
                int c = u.pass.bit(g++);
                v.push_back(sub[c].at(p[c]++));
            }
        }
        assert(f == int(u.which.size()) && g == u.pass.n && p[0] == int(sub[0].size()) &&
               p[1] == int(sub[1].size()));
        return v;
    }
    Forest(const Select &s, const Bits &ask, Cost &w, vector<Segment> &seg, vector<Point> &cut)
        : s(s), ix(s.ix), ask(ask), w(w), seg(seg), cut(cut) {
        for (auto r : s.roots) {
            a.clear();
            marks.clear();
            depth.clear();
            dest.clear();
            auto root = grow(r, 0, 0);
            auto v = read(root.id);
            int y = r.l;
            assert(int(v.size()) == r.n + int(marks.size()));
            for (int t : v) {
                if (t < 0) {
                    cut.push_back({int(seg.size()), depth[~t], marks[~t]});
                    w.ordinary++;
                } else {
                    auto &h = dest.at(t);
                    seg.push_back({y++, h.target + h.used++, h.dist, 0, 0, h.word});
                }
            }
            assert(y == r.end());
        }
    }
};
struct Solver {
    vector<Path> out;
    vector<Segment> seg;
    vector<Point> cut;
    const Index &ix;
    const Bits &ask;
    checkpoints::Mask rows;
    Cost &w;
    Solver(const Index &ix, const Bits &ask, int k, Cost &w)
        : ix(ix), ask(ask), rows(ix.n), w(w) {
        assert(ix.n == ask.n);
        Info stats;
        Select s(ix, k, stats);
        Forest f(s, ask, w, seg, cut);
        phases(s);
        w.segments += seg.size();
        assemble();
    }
    const Path &path(int i) const { return out.at(rows.rank(i)); }
    void phases(const Select &s) {
        vector<Byte> seen(s.type.size());
        for (int id = 0; id < int(s.type.size()); id++) {
            int q = s.type[id].q;
            if (!q || seen[id])
                continue;
            Key key = s.type[id].row.key, z = key;
            vector<Phase> h;
            vector<Interval> r;
            vector<Bits> watch;
            V c;
            for (int j = 0; j < q; j++) {
                Interval a{0, 0};
                auto g = s.names.find(z);
                if (g != s.names.end()) {
                    auto i = g->second;
                    assert(!seen[i] && s.type[i].q == q);
                    seen[i] = 1;
                    a = s.type[i].row.rows;
                }
                r.push_back(a);
                c.push_back(s.digit(z, q - 1));
                h.emplace_back(a.n);
                h.back().death = ix.misses(a, c.back());
                watch.emplace_back(a.n);
                for (int i = 0; i < a.n; i += 64)
                    watch.back().w[i / 64] =
                        ask.get(a.l + i) & circulation::mask(min(64, a.n - i));
                z = s.before(z, q);
            }
            assert(z == key);
            vector<U> words(q);
            for (int j = 0; j < q; j++) {
                int k = (j + 1) % q;
                auto y = ix.extend(r[j], c[j]);
                if (y.n)
                    h[k].left = y.l - r[k].l;
                for (int i = 0; i < q; i++)
                    words[j] |= U(c[(j + i) % q]) << (i * ix.b);
            }
            checkpoints::Batch b(h, watch);
            auto absolute = [&](circulation::Slot x) { return r[x.phase].l + x.pos; };
            int from = seg.size();
            for (auto u : b.paths) {
                int x = absolute(u.from), y = absolute(u.to);
                seg.push_back({x, ix.f(y), u.steps, q, ix.at(y), words[u.from.phase]});
            }
            map<int, int> closed;
            for (auto t : b.hits) {
                int i;
                if (t.path >= 0) {
                    i = from + t.path;
                    w.open++;
                } else {
                    auto [e, newone] = closed.emplace(t.path, int(seg.size()));
                    i = e->second;
                    if (newone) {
                        int x = r[0].l + (~t.path);
                        seg.push_back({x, x, q, q, -1, words[0]});
                    }
                    w.loop++;
                }
                cut.push_back({i, t.offset, absolute(t.row)});
            }
        }
    }
    void assemble() {
        assert(int(cut.size()) == ask.count());
        w.requests += cut.size();
        sort(cut.begin(), cut.end());
        struct Piece {
            int group, x, y, lo, hi;
        };
        vector<Piece> lists;
        checkpoints::Mask all(ix.n);
        auto one = [&](int i, int x, int y, int lo, int hi) {
            assert(lo < hi && !all.b.at(x));
            all.b.set(x);
            lists.push_back({i, x, y, lo, hi});
        };
        int z = 0;
        for (int i = 0; i < int(seg.size()); i++) {
            auto &v = seg[i];
            int x = v.x, lo = 0;
            while (z < int(cut.size()) && cut[z].group == i) {
                auto e = cut[z++];
                if (e.offset == 0)
                    assert(e.row == x && lo == 0);
                else
                    one(i, x, e.row, lo, e.offset);
                assert(ask.at(e.row) && !rows.b.at(e.row));
                rows.b.set(e.row);
                lo = e.offset;
                x = e.row;
            }
            one(i, x, v.to, lo, v.dist);
        }
        assert(z == int(cut.size()));
        out.resize(rows.seal());
        V index(all.seal());
        assert(index.size() == lists.size());
        for (int j = 0; j < int(lists.size()); j++)
            index[all.rank(lists[j].x)] = j;
        w.pieces += lists.size();
        rows.b.ones([&](int p) {
            auto &a = out[rows.rank(p)];
            int x = p;
            do {
                auto u = lists[index[all.rank(x)]];
                assert(u.x == x);
                auto &t = seg[u.group];
                for (int j = u.lo; j < u.hi; j++)
                    a.word.push_back(t.letter(ix.b, j));
                x = u.y;
            } while (!rows.b.at(x));
            w.digits += a.word.size();
            a.to = x;
        });
    }
};
} // namespace interrupted

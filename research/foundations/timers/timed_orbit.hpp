#pragma once
// Finite sparse-tree version. Uses actual alphabet choices directly in
// the column. Requests cut pieces at their own ranks. Clock levels count
// only retained vertices. Word offsets count all original vertices.
#include "timers.hpp"
#include "../interruptions/interrupted.hpp"
namespace timed {
using namespace interrupted;
using timers::assign;
using timers::before;
using timers::cell;
using timers::due;
using timers::least;
using timers::none;
using timers::reduce;
using timers::Top;

struct Report {
    timers::Stats timer;
    Info roots;
    Cost batch;
    long long terminals = 0, drop = 0, unasked = 0, active = 0, fixed = 0, trivial = 0;
    int height = 0;
};
struct Pulse {
    const Select &s;
    const Index &ix;
    const Bits &ask;
    Report &report;
    timers::Stats &st;
    Info &info;
    vector<Segment> &seg;
    vector<Point> &cut;
    V prefix;
    static constexpr int B = 8;
    int cap;
    int rank(int x) const {
        return prefix[x / 64] + popcount(ask.w[x / 64] & circulation::mask(x % 64));
    }
    struct Node {
        Interval a;
        int pos, offset;
        vector<pair<int, int>> next;
        U block;
        Top top;
    };
    vector<Node> nodes;
    // Nonnegative indices address internal records.
    // Negative ~j points at terminal j.
    struct Out {
        Leaf leaf;
        V path;
    };
    V chain;
    vector<Out> output;
    int address(int leaf, int d) const {
        assert(leaf < 0);
        return output[~leaf].path.at(d);
    }
    Top head(int k) const { return k < 0 ? Top{none, k} : nodes[k].top; }
    pair<int, int> fetch(int id, int old) {
        auto &u = nodes[id];
        if (u.pos == u.a.n) {
            st.empty++;
            return {old, 1};
        }
        int p = u.a.l + u.pos, size = min(cap, u.a.n - u.pos);
        int next = u.next.front().second;
        if (u.next.size() > 1) {
            U diff = 0;
            int c = 0;
            for (int j = 0; j < ix.b; j++) {
                U x = measure::take(ix.col.plane[j], p, size);
                c |= int(x & 1) << j;
                diff |= x ^ -U(x & 1);
            }
            size = min(size, countr_zero(diff));
            auto it =
                find_if(u.next.begin(), u.next.end(), [&](auto y) { return y.first == c; });
            assert(it != u.next.end());
            next = it->second;
        }
        st.runs += !u.pos || next != old;
        size = min(size, countr_zero(ask.get(p)) + 1);
        assert(size > 0);
        st.pieces++;
        u.pos += size;
        return {next, size};
    }
    int grow(Interval a, int d, U w) {
        assert(d <= 2 * s.k);
        info.maxdepth = max(info.maxdepth, d);
        if (d && (s.mark.at(a.l) || s.periodic.at(a.l))) {
            int j = output.size();
            chain.push_back(~j);
            output.push_back({{a.l, d, 0, w}, chain});
            chain.pop_back();
            info.leaves++;
            report.terminals += a.n;
            report.height = max(report.height, int(chain.size()));
            return ~j;
        }
        info.nodes++;
        info.list += a.n;
        int c = ix.at(a.l);
        auto b = ix.extend(a, c);
        bool single = b.n == a.n;
        auto more = [&](int x, Interval r) { return grow(r, d + 1, w | (U(x) << (d * ix.b))); };
        if (single) {
            info.single++;
            if (rank(a.l) == rank(a.end())) {
                report.drop++;
                report.unasked += a.n;
                return more(c, b);
            }
            report.fixed++;
        } else {
            info.branch++;
            info.decisions += a.n;
        }
        report.active++;
        st.depth += a.n;
        int id = nodes.size(), level = chain.size(), block = level / B;
        assert(level < 64);
        nodes.push_back({a, 0, d, {}, none, {}});
        chain.push_back(id);
        auto descend = [&](int x, Interval r) {
            int k = more(x, r);
            nodes[id].next.emplace_back(x, k);
        };
        if (single)
            descend(c, b);
        else
            ix.children(a, descend);
        chain.pop_back();
        auto [j, t] = fetch(id, -1);
        auto &u = nodes[id];
        u.top = head(j);
        U suffix = (j >= 0 && (level + 1) / B == block) ? nodes[j].block : none;
        u.block = assign(suffix, level % B, t);
        u.top.value = assign(u.top.value, block, least(u.block));
        return id;
    }
    U open(int i, U minima, int b) const {
        U x = nodes.at(i).block;
        int d = least(x) - cell(minima, b);
        assert(0 <= d && d <= cap);
        return reduce(x, d);
    }
    void repair(Top &r, int b) {
        int key = address(r.leaf, b * B);
        U now = open(key, r.value, b);
        int j = due(now);
        assert(j >= 0 && j < B);
        int d = b * B + j, id = address(r.leaf, d), old = address(r.leaf, d + 1);
        auto &u = nodes[id];
        int x = u.a.l + u.pos - 1;
        if (ask.at(x)) {
            report.batch.ordinary++;
            cut.push_back({int(seg.size()) - 1, u.offset, x});
        }
        auto [next, t] = fetch(id, old);
        st.events++;
        if (next == old) {
            st.same++;
            now = assign(now, j, t);
            nodes[key].block = now;
            r.value = assign(r.value, b, least(now));
            return;
        }
        st.switches++;
        Top a = head(next);
        assert(least(a.value) > 0 && address(a.leaf, d + 1) == next);
        U give = now | before(j + 1);
        U take = none;
        if (old >= 0) {
            if (j + 1 < B) {
                nodes[old].block = give;
                st.cut++;
            }
            nodes[old].top = {assign(r.value | before(b), b, least(give)), r.leaf};
        }
        if (next >= 0 && j + 1 < B)
            take = open(next, a.value, b);
        U mask = before(j);
        U keep = assign((now & mask) | (take & ~mask), j, t);
        nodes[key].block = keep;
        U up = before(b);
        r = {assign((r.value & up) | (a.value & ~up), b, least(keep)), a.leaf};
    }
    void read(Interval a) {
        nodes.clear();
        output.clear();
        auto r = head(grow(a, 0, 0));
        if (r.value == none)
            report.trivial++;
        st.words += a.n;
        for (int i = a.l; i < a.end();) {
            int d = r.value == none ? a.n : least(r.value);
            auto &v = output[~r.leaf].leaf;
            assert(d >= 1 && i + d <= a.end());
            st.bursts++;
            for (int j = 0; j < d; j++)
                seg.push_back({i++, v.target + v.used++, v.dist, 0, 0, v.word});
            if (r.value == none)
                break;
            r.value = reduce(r.value, d);
            int n = 0;
            for (;;) {
                int b = due(r.value);
                if (b < 0)
                    break;
                repair(r, b);
                n++;
            }
            assert(n >= 1);
            st.peak = max<long long>(st.peak, n);
            st.extra += n - 1;
        }
        for (auto &u : nodes)
            assert(u.pos == u.a.n);
    }
    Pulse(const Select &s, const Bits &ask, Report &a, vector<Segment> &seg, vector<Point> &cut,
          int cap)
        : s(s), ix(s.ix), ask(ask), report(a), st(a.timer), info(s.stats), seg(seg), cut(cut),
          cap(cap) {
        assert(1 <= cap && cap <= 64);
        int sum = 0;
        for (U w : ask.w) {
            prefix.push_back(sum);
            sum += popcount(w);
        }
        for (auto r : s.roots)
            read(r);
        assert(info.periodic + info.list == ix.n);
        assert(st.pieces <= st.runs + st.depth / cap + report.batch.ordinary);
        assert(st.pieces == st.events && st.empty == report.active);
    }
};

// Reuse the independent periodic sweep and the scalar check of assembly
// from interrupted.hpp. Only the ordinary forest evaluation is changed.
struct Solve {
    vector<Path> out;
    vector<Segment> seg;
    vector<Point> cut;
    const Index &ix;
    const Bits &ask;
    checkpoints::Mask rows;
    Cost &w;

    Solve(const Index &ix, const Bits &ask, int k, Report &report, int cap = 64)
        : ix(ix), ask(ask), rows(ix.n), w(report.batch) {
        assert(ix.n == ask.n);
        Select s(ix, k, report.roots);
        Pulse f(s, ask, report, seg, cut, cap);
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
} // namespace timed

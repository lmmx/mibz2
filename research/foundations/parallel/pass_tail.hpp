#pragma once
// Discharging the tail of one shrinking FIFO. Trusted inputs for the proof.
// Each input reference position is marked or not. A mark is observed
// before consuming that position. The end is the last death.
#include "measure.hpp"
#include <deque>
#include <random>
namespace pass_tail {
using namespace measure;
using V = vector<int>;
struct Stats {
    long long maps = 0, pieces = 0, leaves = 0, pop = 0, epochs = 0, rows = 0, grid = 0,
              patterns = 0, tiles = 0, asks = 0, seen = 0, skipped = 0, prefix = 0;
    void add(const Stats &a) {
        maps += a.maps;
        pieces += a.pieces;
        leaves += a.leaves;
        pop += a.pop;
        epochs += a.epochs;
        rows += a.rows;
        grid += a.grid;
        patterns += a.patterns;
        tiles += a.tiles;
        asks += a.asks;
        seen += a.seen;
        skipped += a.skipped;
        prefix += a.prefix;
    }
};
struct Piece {
    int s, len, t, price;
};
using Map = vector<Piece>;
inline Map step(int height, int skip, int death) {
    int z = skip / height, r = skip % height;
    Map a;
    if (r)
        a.push_back({0, r, height - 1 - r, z + 1});
    a.push_back({r, 1, ~death, z});
    if (r + 1 < height)
        a.push_back({r + 1, height - 1 - r, 0, z});
    return a;
}
inline Map compose(const Map &left, const Map &right) {
    Map out, live;
    for (auto a : left)
        (a.t < 0 ? out : live).push_back(a);
    sort(live.begin(), live.end(), [](auto a, auto b) { return a.t < b.t; });
    int j = 0, at = 0;
    for (auto a : live) {
        assert(a.t == at);
        while (at < a.t + a.len) {
            auto b = right.at(j);
            assert(b.s <= at && at < b.s + b.len);
            int stop = min(a.t + a.len, b.s + b.len);
            int target = b.t < 0 ? b.t : b.t + (at - b.s);
            out.push_back({a.s + (at - a.t), stop - at, target, a.price + b.price});
            j += (stop == b.s + b.len);
            at = stop;
        }
    }
    assert(j == int(right.size()) && out.size() <= left.size() + right.size());
    sort(out.begin(), out.end(), [](auto a, auto b) { return a.s < b.s; });
    return out;
}
struct Query {
    int row, pass;
    bool operator==(const Query &) const = default;
};
struct Result {
    vector<Query> ends;
    vector<vector<Query>> hits;
    Stats st;
    explicit Result(int h) : ends(h, {-1, -1}), hits(h) {}
    void finish(int i, int u, int p) {
        assert(ends.at(i).row < 0);
        ends[i] = {u, p};
    }
    void ask(int i, int u, int p) {
        auto &h = hits.at(i);
        assert(h.empty() || (h.back().row < u && h.back().pass < p));
        h.push_back({u, p});
    }
};
struct Pass {
    int index, first, alive;
};
struct Tail {
    const V &death;
    const Bits &mask;
    const V &labels;
    int base, prior, off, v;
    Result &out;
    Stats &st;
    Map product(int begin, int end) {
        Map r;
        if (end == begin + 1) {
            int first = begin ? death[off + begin - 1] + 1 : base;
            int skip = death.at(off + begin) - first;
            assert(skip >= 0);
            r = step(v - begin, skip, begin);
            st.leaves++;
        } else {
            int mid = (begin + end) / 2;
            auto a = product(begin, mid), b = product(mid, end);
            r = compose(a, b);
        }
        st.maps++;
        st.pieces += r.size();
        assert(r.size() <= 3u * (end - begin));
        return r;
    }
    // Use terminal pass numbers to build only the pass rows with questions.
    vector<Pass> find_passes(const V &e, const V &asked, int next) {
        vector<Pass> row;
        int start = base, remain = v, t = 0;
        for (int j = 0; j < v;) {
            int k = j;
            while (k < v && e[k] == e[j])
                k++;
            int boundary = start + (e[j] + 1 - t) * remain;
            assert(start <= death[off + j] && death[off + k - 1] < boundary);
            while (next < int(asked.size()) && asked[next] < boundary) {
                int u = asked[next++];
                assert(start <= u);
                int p = (u - start) / remain;
                if (row.empty() || row.back().index != t + p)
                    row.push_back({t + p, start + p * remain, remain});
            }
            start = boundary;
            t = e[j] + 1;
            remain -= k - j;
            j = k;
        }
        assert(!remain && start == death.back() + 1 && next == int(asked.size()));
        return row;
    }
    // One word of the base. At most w label deaths, independent of #passes.
    void history(const V &id, const V &price, const vector<Pass> &rows, int begin, int end,
                 int word, int width, vector<U> &live) {
        int len = min(64, int(id.size()) - 64 * word);
        vector<pair<int, int>> event;
        for (int i = 0; i < len; i++) {
            int p = price.at(id[64 * word + i]);
            int when = upper_bound(rows.begin() + begin, rows.begin() + end, p,
                                   [](int x, Pass r) { return x < r.index; }) -
                       rows.begin();
            event.emplace_back(when, i);
        }
        sort(event.begin(), event.end());
        U z = low(len);
        int prev = begin;
        event.emplace_back(end, 0);
        for (auto [k, b] : event) {
            for (int t = prev; t < k; t++)
                live[(t - begin) * width + word] = z;
            st.patterns += prev < k;
            prev = k;
            z &= ~(U(1) << b);
        }
    }
    void epoch(const V &price, const vector<Pass> &rows, int begin, int end) {
        V id;
        for (int i = 0; i < v; i++)
            if (price[i] >= rows[begin].index)
                id.push_back(i);
        int H = id.size(), width = (H + 63) / 64, steps = end - begin;
        assert(H == rows[begin].alive && H <= 2 * rows[end - 1].alive);
        st.epochs++;
        st.rows += steps;
        st.pop += H;
        st.grid += steps * width;
        vector<U> live(steps * width), seen(steps * width);
        V before(steps * width);
        for (int w = 0; w < width; w++)
            history(id, price, rows, begin, end, w, width, live);
        for (int t = 0; t < steps; t++) {
            auto [p, s, b] = rows[t + begin];
            int a = s;
            for (int w = 0; w < width; w++) {
                int j = t * width + w;
                int count = popcount(live[j]);
                seen[j] = deposit(take(mask, a, count), live[j]);
                before[j] = a;
                a += count;
            }
            assert(a == s + b);
        }
        // Collect in disjoint columns in each <=64 x <=64 tile.
        for (int t = 0; t < steps; t += 64)
            for (int w = 0; w < width; w++) {
                st.tiles++;
                int n = min(64, H - 64 * w);
                vector<vector<Query>> cols(n);
                for (int r = t; r < min(steps, t + 64); r++) {
                    int j = r * width + w;
                    for (U z = seen[j]; z; z &= z - 1) {
                        int c = countr_zero(z);
                        int pos = before[j] + popcount(live[j] & low(c));
                        assert(bit(mask, pos));
                        cols.at(c).push_back({pos, prior + rows[begin + r].index});
                    }
                }
                for (int c = 0; c < n; c++) {
                    int i = labels[id[64 * w + c]];
                    for (auto h : cols[c]) {
                        out.ask(i, h.row, h.pass);
                        st.seen++;
                    }
                }
            }
    }
    void run(const V &asked, int next) {
        if (!v)
            return;
        auto r = product(0, v);
        assert(int(r.size()) == v);
        V e(v, -1), price(v);
        for (int i = 0; i < v; i++) {
            auto a = r[i];
            int k = ~a.t;
            assert(a.s == i && a.len == 1 && k >= 0 && e.at(k) < 0);
            e[k] = price[i] = a.price;
            out.finish(labels[i], death[off + k], prior + a.price);
        }
        assert(is_sorted(e.begin(), e.end()));
        auto x = find_passes(e, asked, next);
        for (int j = 0; j < int(x.size());) {
            int b = bit_width(unsigned(x[j].alive)), k = j + 1;
            while (k < int(x.size()) && int(bit_width(unsigned(x[k].alive))) == b)
                k++;
            epoch(price, x, j, k);
            j = k;
        }
        assert(st.seen == int(asked.size()) - next);
    }
};

inline Result solve(int u, const Bits &gone, const Bits &mask, int limit) {
    V death, asked;
    each(gone, [&](int j) { death.push_back(j); });
    each(mask, [&](int j) { asked.push_back(j); });
    int h = death.size(), off = 0, next = 0, base = 0, p = 0;
    assert(!u ? !h : death.back() + 1 == u);
    Result z(h);
    z.st.asks = asked.size();
    V label(h);
    iota(label.begin(), label.end(), 0);
    auto live = blank(h);
    set_range(live, 0, h);
    V order;
    while (off < h && z.st.prefix < limit) {
        int v = h - off;
        int event = death[off];
        if (next < int(asked.size()))
            event = min(event, asked[next]);
        int steps = (event - base) / v;
        assert(steps >= 0);
        base += steps * v;
        p += steps;
        z.st.skipped += steps;
        z.st.prefix++;
        int a = base;
        for (int j = 0; j < int(live.size()); j++) {
            U y = live[j];
            int cnt = popcount(y);
            U see = deposit(take(mask, a, cnt), y), end = deposit(take(gone, a, cnt), y);
            for (U x = see | end; x; x &= x - 1) {
                int c = countr_zero(x);
                int pos = a + popcount(y & low(c)), i = label[j * 64 + c];
                if ((see >> c) & 1) {
                    assert(pos == asked.at(next));
                    next++;
                    z.ask(i, pos, p);
                }
                if ((end >> c) & 1) {
                    assert(pos == death.at(off));
                    off++;
                    z.finish(i, pos, p);
                }
            }
            live[j] ^= end;
            a += cnt;
        }
        base += v;
        p++;
        assert(a == base && a <= u);
        if (int(label.size()) > 2 * (h - off)) {
            V keep;
            each(live, [&](int i) { keep.push_back(label[i]); });
            label.swap(keep);
            assert(int(label.size()) == h - off);
            live = blank(h - off);
            set_range(live, 0, h - off);
        }
    }
    each(live, [&](int i) { order.push_back(label[i]); });
    assert(int(order.size()) == h - off && int64_t(limit) * (h - off) <= u);
    Tail{death, mask, order, base, p, off, h - off, z, z.st}.run(asked, next);
    for (auto e : z.ends)
        assert(e.row >= 0);
    return z;
}
} // namespace pass_tail

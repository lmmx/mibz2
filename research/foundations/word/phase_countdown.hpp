#pragma once
#include "action_word.hpp"
#include "phase_islands.hpp"
#include "onefork.hpp"
namespace countdown_reader {
using namespace phase;
using action::Label;
struct Metrics {
    I tiles = 0, words = 0, loaded = 0, tables = 0, levels = 0, overlap = 0, sweeps = 0,
      raw = 0, atoms = 0, digits = 0, groups = 0, moves = 0, frames = 0, clip = 0;
    I long_seen = 0, restarted = 0, balanced = 0, delta = 0, exp = 0, full = 0, inherited = 0;
    array<I, 6> types{};
};
struct Alphabet {
    const Table &t;
    array<int, 21> threshold{};
    V depths;
    Alphabet(const Table &t) : t(t) {
        assert(t.complete());
        for (int j : t.lengths)
            threshold[j]++;
        for (int j = 1; j <= t.width; j++) {
            if (threshold[j])
                depths.push_back(j);
            threshold[j] += threshold[j - 1] * 2;
        }
        assert(threshold[t.width] == 1 << t.width);
    }
};
struct Tile {
    const Alphabet &a;
    const Input &x;
    int p;
    array<U, 20> plane;
    array<U, 21> length;
    Tile(const Alphabet &a, const Input &x, int p, Metrics &y) : a(a), x(x), p(p) {
        U later = islands::slice(x, p + 56);
        U first = (islands::slice(x, p) & islands::mask(56)) | (later << 56);
        plane[0] = first;
        for (int j = 1; j < a.t.width; j++)
            plane[j] = (first >> j) | ((later >> 8) << (64 - j));
        U passed = 0;
        for (int d : a.depths) {
            U q = 0;
            if (d == a.t.width)
                q = ~U(0);
            else {
                int c = a.threshold[d];
                for (int j = d - 1; j >= 0; j--, c >>= 1)
                    q = c & 1 ? q | ~plane[j] : q & ~plane[j];
                y.levels += d;
            }
            length[d] = q ^ passed;
            passed = q;
        }
        y.tiles++;
    }
    U type(int k) const {
        int c = a.t.codes[k], d = a.t.lengths[k];
        U m = ~U(0);
        for (int j = d - 1; j >= 0; j--, c >>= 1)
            m &= c & 1 ? plane[j] : ~plane[j];
        return m;
    }
    int distance(int j) const {
        for (int d : a.depths)
            if ((length[d] >> j) & 1)
                return d;
        abort();
    }
    U prune(int h, Metrics &y) const {
        U m = ~U(0);
        for (int k = 0; k < h; k++) {
            U z = 1;
            for (int j : a.depths)
                z |= (m & length[j]) << j;
            y.sweeps += a.depths.size();
            assert(!(z & ~m));
            if (z == m)
                break;
            m = z;
        }
        return m;
    }
    struct Edges {
        U bad;
        Label<6> jumps;
    };
    Edges project(U m, Metrics &y) const {
        U live = m, x = 0, u = 0, v = 0, bad = 0;
        size_t ptr = 0;
        for (int j = 1; j < a.t.width; j++) {
            if (a.depths[ptr] == j)
                live &= ~length[a.depths[ptr++]];
            U z = live & (m >> j);
            // Count the strictly interior survivors. Saturate after five.
            bad |= v & z;
            v |= x & u & z;
            u ^= x & z;
            x ^= z;
            y.delta++;
        }
        Label<6> d{};
        d[0] = ~m;
        d[1] = m & ~(x | u | v);
        d[2] = (x & ~u) & ~v;
        d[3] = (~x & u) & ~v;
        d[4] = (u & x) & ~v;
        d[5] = v & ~bad;
        return {bad, d};
    }
    static U part(Label<6> j, U positions, Metrics &y) {
        // Future and already resolved positions are holes.
        j[0] |= ~positions;
        for (int k = 1; k <= 5; k++)
            j[k] &= positions;
        U z;
        if (j[5]) {
            z = action::countdown<5>(j)[0][0];
            y.types[5]++;
        } else if (j[4]) {
            z = action::countdown<4>({j[0], j[1], j[2], j[3], j[4]})[0][0];
            y.types[4]++;
        } else if (j[3]) {
            z = action::countdown<3>({j[0], j[1], j[2], j[3]})[0][0];
            y.types[3]++;
        } else if (j[2]) {
            z = action::countdown<2>({j[0], j[1], j[2]})[0][0];
            y.types[2]++;
        } else {
            z = ~U(0);
            y.types[1]++;
        }
        return ((z << 1) | 1) & ~j[0];
    }
    U resolve(U m, Edges e, Metrics &y) const {
        U h = e.bad;
        y.long_seen += popcount(h);
        y.balanced += !h;
        y.atoms += popcount(m);
        // At an exception include that start as a possible final result.
        // Its hypothetical following step is immaterial inside this part.
        e.jumps[1] |= h;
        U result = 0;
        int s = 0;
        for (;;) {
            U positions = ~islands::mask(s);
            h &= positions;
            if (h)
                positions &= ((h & -h) - 1) | (h & -h);
            U q = part(e.jumps, positions, y);
            assert(q && ((q >> s) & 1));
            result |= q;
            if (!h)
                break;
            int j = bit_width(q) - 1;
            s = j + distance(j);
            assert(s > countr_zero(h));
            if (s >= 64)
                break;
            y.restarted++;
        }
        return result;
    }
    U clip(U path, int budget, Metrics &y) const {
        U stop = path & type(int(a.t.lengths.size() - 1));
        if (stop)
            path &= ((stop & -stop) - 1) | (stop & -stop);
        if (popcount(path) > budget) {
            path = action::deposit(islands::mask(budget), path);
            y.clip++;
        }
        return path;
    }
    void check(U m, Edges e, U selected) const {
        int r = 0;
        U w = 0;
        for (int i = 0; i < 64; i++) {
            int d = len(a.t.load(x, p + i));
            assert(d == distance(i));
            if (r == i) {
                w |= U(1) << i;
                r += d;
            }
            if ((m >> i) & 1) {
                int j = popcount((m >> i) & islands::mask(d));
                assert(((j <= 5 ? e.jumps[j] : e.bad) >> i) & 1);
            } else
                assert((e.jumps[0] >> i) & 1);
        }
        assert(w == selected);
    }
};
struct Reader {
    const Header &h;
    const Block &b;
    Metrics &y;
    int p, i = 0, rows = 0, j = 0, inc = 1, width = 0, steps;
    Y list;
    Reader(const Header &h, const Block &b, int s, Metrics &y)
        : h(h), b(b), y(y), p(h.start), steps(s), list(h.seq) {}
    void digits(U v, U high) {
        if (!v)
            return;
        int k = popcount(v);
        assert(k <= 19);
        int value = int(onefork::gather(high, v));
        int amount = inc * ((1 << k) - 1 + value);
        width += amount;
        y.inherited += inc > 1;
        inc <<= k;
        y.digits += k;
        y.groups++;
        y.exp += amount;
        for (int z = 0; z < k; z++)
            assert(h.symbol[i + z] == ((value >> z) & 1));
        assert(h.work[i + k] - h.work[i] == amount);
        i += k;
    }
    void flush() {
        if (!width)
            return;
        auto r = b.runs.at(j++);
        assert(r.a == list[0] && r.w == width);
        rows += width;
    }
    void run(bool audit) {
        vector<optional<Alphabet>> ready(h.t.size());
        while (true) {
            int t = h.sel.at(i / 50);
            if (!ready[t]) {
                ready[t].emplace(h.t[t]);
                y.tables++;
            }
            auto &a = *ready[t];
            int last = i / 50 + 1;
            while (last < int(h.sel.size()) && h.sel[last] == t)
                last++;
            int limit = last * 50;
            y.frames++;
            while (i < limit) {
                assert(p == h.position[i]);
                Tile q(a, h.data, p, y);
                U m = q.prune(steps, y);
                auto edges = q.project(m, y);
                U all = q.resolve(m, edges, y);
                if (audit)
                    q.check(m, edges, all);
                U path = q.clip(all, limit - i, y);
                int exit = bit_width(path) - 1;
                int next = p + exit + q.distance(exit);
                int count = popcount(path), mark = i;
                U high = q.type(1);
                U d = path & (q.type(0) | high), ordinary = path & ~d;
                y.words += count;
                y.raw += next - p;
                y.full += popcount(all);
                y.moves += popcount(ordinary);
                while (ordinary) {
                    int pos = countr_zero(ordinary);
                    U local = d & (ordinary - 1);
                    digits(local, high);
                    d ^= local;
                    int x = code(a.t.load(h.data, p + pos));
                    assert(x >= 2 && h.position.at(i) == p + pos && h.symbol.at(i) == x);
                    flush();
                    i++;
                    if (x == h.eob) {
                        assert(i == h.size() && i == mark + count && next == h.end);
                        assert(j == int(b.runs.size()) && rows == h.n && !d);
                        return;
                    }
                    rotate(list.begin(), list.begin() + x - 1, list.begin() + x);
                    width = inc = 1;
                    ordinary &= ordinary - 1;
                }
                digits(d, high);
                assert(i == mark + count && next == h.position.at(i));
                p = next;
            }
        }
    }
};
} // namespace countdown_reader

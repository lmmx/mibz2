#pragma once
#include "../choices/roulette.hpp"
#if defined(__SSE4_1__)
#include <immintrin.h>
#endif
namespace timers {
using namespace roulette;
constexpr U none = ~U(0), ones = none / 255, high = ones * 128;
inline U before(int i) {
    return i == 8 ? none : (U(1) << (i * 8)) - 1;
}
inline int cell(U x, int i) {
    return Byte(x >> (8 * i));
}
inline U assign(U x, int i, int v) {
    assert(i >= 0 && i < 8 && 0 <= v && v <= 255);
    return (x & ~(U(255) << (8 * i))) | (U(v) << (8 * i));
}
inline U reduce(U x, int d) {
    assert(d >= 0 && d <= 127);
    return x - ((~x >> 7) & ones) * d;
}
inline int least(U x) {
#if defined(__SSE4_1__)
    auto z = _mm_cvtepu8_epi16(_mm_cvtsi64_si128(x));
    return _mm_cvtsi128_si32(_mm_minpos_epu16(z)) & 255;
#else
    int v = 255;
    for (int j = 0; j < 8; j++)
        v = min(v, cell(x, j));
    return v;
#endif
}
inline int due(U x) {
    U y = (x & ~high) + (high - ones);
    U z = ~(y | x) & high;
    return z ? (63 - countl_zero(z)) / 8 : -1;
}
struct Stats {
    long long depth = 0, words = 0, pieces = 0, runs = 0, events = 0, cut = 0, switches = 0,
              empty = 0, inspected = 0, extra = 0, same = 0, bursts = 0, peak = 0;
    void add(const Stats &s) {
        depth += s.depth;
        words += s.words;
        pieces += s.pieces;
        runs += s.runs;
        events += s.events;
        cut += s.cut;
        switches += s.switches;
        empty += s.empty;
        inspected += s.inspected;
        extra += s.extra;
        same += s.same;
        bursts += s.bursts;
        peak = max(peak, s.peak);
    }
};
struct Pick {
    int bit, left;
};
struct Packed {
    const Tree &t;
    V cursor;
    Stats &st;
    int cap;
    Packed(const Tree &t, Stats &s, int k) : t(t), cursor(1 << t.h), st(s), cap(k) {
        if (k <= 0 || k > 64)
            throw invalid_argument("cap must fit a word");
    }
    Pick next(int i, int old) {
        int u = cursor[i], n = t.cnt[i];
        assert(0 <= u && u <= n);
        if (u == n) {
            st.empty++;
            return {old, 1};
        }
        int len = min(n - u, cap);
        U x = t.a[i].first(u, len);
        int bit = x & 1;
        int d = min(len, countr_zero(x ^ -U(bit)));
        assert(d > 0);
        st.runs += !u || bit != old;
        st.pieces++;
        cursor[i] = u + d;
        return {bit, d};
    }
};
struct Runs {
    // Input control per run in node order. True storage should be counted
    // as input if already given, not as free conversion from Packed.
    struct List {
        V widths;
        int first = 0;
    };
    vector<List> a;
    int h, r;
    explicit Runs(const Tree &t) : a(1 << t.h), h(t.h), r(t.r) {
        for (int i = 1; i < (1 << h); i++) {
            auto &l = t.a[i];
            auto &v = a[i];
            for (int j = 0; j < l.n;) {
                int b = l.bit(j);
                if (!j)
                    v.first = b;
                int k = j;
                while (k < l.n && l.bit(k) == b)
                    ++k;
                v.widths.push_back(k - j);
                j = k;
            }
        }
    }
};
struct Lengths {
    const Runs &t;
    V ptr, rest;
    Stats &st;
    int cap;
    Lengths(const Runs &t, Stats &s, int k)
        : t(t), ptr(1 << t.h), rest(1 << t.h), st(s), cap(k) {
        if (k <= 0 || k > 127)
            throw invalid_argument("cap must fit timer");
    }
    Pick next(int i, int old) {
        int &u = ptr[i];
        int &z = rest[i];
        if (!z) {
            auto &l = t.a[i];
            if (u == int(l.widths.size())) {
                st.empty++;
                return {old, 1};
            }
            old = l.first ^ (u & 1);
            z = l.widths[u++];
            st.runs++;
        }
        int d = min(cap, z);
        z -= d;
        st.pieces++;
        return {old, d};
    }
};
struct Top {
    U value = none;
    int leaf = 0;
};
template <int B = 4, bool Audit = false> struct Machine {
    static_assert(B >= 1 && B <= 8);
    int h, n;
    vector<Top> head;
    vector<U> block;
    Stats s;
    V taken;
    explicit Machine(int h) : h(h), n(1 << h), head(2 * n), block(n, none) {
        if (h > 8 * B || h < 0 || h > 20)
            throw invalid_argument("timer tree height");
        if (Audit)
            taken.resize(n);
    }
    int vertex(int leaf, int d) const {
        assert(0 <= d && d <= h && leaf >= n && leaf < 2 * n);
        return leaf >> (h - d);
    }
    // Start a valid path at every vertex bottom-up. Only the heads
    // remain after the build. Each vertex is visited once.
    template <class Source> void init(Source &q) {
        for (int i = n; i < 2 * n; i++)
            head[i].leaf = i;
        for (int i = n - 1; i > 0; i--) {
            int d = bit_width(unsigned(i)) - 1, b = d / B;
            auto p = q.next(i, 0);
            int j = 2 * i + p.bit;
            head[i] = head[j];
            U lower = (d + 1 < h && (d + 1) / B == b) ? block[j] : none;
            block[i] = assign(lower, d % B, p.left);
            head[i].value = assign(head[i].value, b, least(block[i]));
        }
    }
    U open(int key, U minima, int b) const {
        U old = block[key];
        int x = least(old), y = cell(minima, b);
        assert(y <= x && x <= 127);
        return reduce(old, x - y);
    }
    template <class Source> void repair(Source &q, int b) {
        Top &r = head[1];
        int key = vertex(r.leaf, b * B);
        U now = open(key, r.value, b);
        int j = due(now);
        assert(j >= 0 && j < B);
        int d = b * B + j, i = vertex(r.leaf, d), old = vertex(r.leaf, d + 1);
        auto fresh = q.next(i, old & 1);
        s.events++;
        if (fresh.bit == (old & 1)) {
            s.same++;
            now = assign(now, j, fresh.left);
            block[key] = now;
            r.value = assign(r.value, b, least(now));
            return;
        }
        s.switches++;
        int next = old ^ 1;
        auto a = head[next];
        assert(least(a.value) > 0 && vertex(a.leaf, d + 1) == next);
        bool shares = d + 1 < h && j + 1 < B;
        U give = now | before(j + 1);
        U take = none;
        if (shares) {
            take = open(next, a.value, b);
            block[old] = give;
            s.cut++;
        }
        // Give away the strict suffix below d, acquire the other one.
        head[old] = {assign(r.value | before(b), b, least(give)), r.leaf};
        U mask = before(j);
        U keep = assign((now & mask) | (take & ~mask), j, fresh.left);
        block[key] = keep;
        U up = before(b);
        r = {assign((r.value & up) | (a.value & ~up), b, least(keep)), a.leaf};
    }
    void audit(const Packed &src) {
        if constexpr (Audit) {
            V seen(2 * n), todo{1};
            for (int at = 0; at < int(todo.size()); at++) {
                int k = todo[at], start = bit_width(unsigned(k)) - 1;
                auto t = head[k];
                assert(vertex(t.leaf, start) == k);
                U expected = none;
                for (int d = start; d < h;) {
                    int b = d / B, l = vertex(t.leaf, d);
                    U z = open(l, t.value, b);
                    expected = assign(expected, b, least(z));
                    for (int j = 0; j < B; j++)
                        if (j < d % B || B * b + j >= h)
                            assert(cell(z, j) == 255);
                    for (; d < h && d / B == b; d++) {
                        int v = vertex(t.leaf, d), c = vertex(t.leaf, d + 1);
                        assert(!seen[v]++);
                        int s = taken[v], end = src.cursor[v];
                        if (s < src.t.cnt[v]) {
                            assert(end > s && end - s == cell(z, d % B));
                            assert(src.t.a[v].bit(s) == (c & 1));
                        } else
                            assert(s == src.t.cnt[v] && cell(z, d % B) == 1);
                        todo.push_back(c ^ 1);
                    }
                }
                assert(expected == t.value && least(expected) > 0);
                assert(!seen[t.leaf]++);
                s.inspected++;
            }
            for (int i = 1; i < 2 * n; i++)
                assert(seen[i] == 1);
        }
    }
    template <class Source, class Sink> void play(Source &q, Sink output) {
        init(q);
        if constexpr (Audit)
            audit(q);
        int left = q.t.r;
        while (left) {
            int id = head[1].leaf;
            int d = h ? least(head[1].value) : left;
            assert(d > 0 && d <= left && (!h || d <= 127));
            output(id - n, d);
            left -= d;
            s.bursts++;
            s.words += d;
            if (!left)
                break;
            if constexpr (Audit)
                for (int j = 0; j < h; j++)
                    taken[vertex(id, j)] += d;
            head[1].value = reduce(head[1].value, d);
            int repairs = 0;
            for (;;) {
                int b = due(head[1].value);
                if (b < 0)
                    break;
                repair(q, b);
                repairs++;
            }
            assert(repairs > 0);
            s.peak = max<long long>(s.peak, repairs);
            s.extra += repairs - 1;
            if constexpr (Audit)
                audit(q);
        }
        s.depth += int64_t(h) * q.t.r;
        assert(s.pieces <= s.runs + s.depth / q.cap);
    }
};
} // namespace timers

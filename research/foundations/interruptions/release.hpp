#pragma once
#include "interrupted.hpp"
namespace release {
using namespace interrupted;
using C = uint32_t;
constexpr C poly = 0x04c11db7;
inline C xtime(C a) {
    return (a << 1) ^ ((0u - (a >> 31)) & poly);
}
inline C prod(C a, C b) {
    C z = 0;
    while (b) {
        if (b & 1)
            z ^= a;
        b >>= 1;
        a = xtime(a);
    }
    return z;
}
inline const auto step = []() {
    array<C, 256> a{};
    for (C i = 0; i < 256; i++) {
        C x = i << 24;
        for (int j = 0; j < 8; j++)
            x = xtime(x);
        a[i] = x;
    }
    return a;
}();
inline C push(C s, Byte c) {
    return (s << 8) ^ step[(s >> 24) ^ c];
}
inline C crc(const Bytes &v) {
    C x = ~0u;
    for (Byte c : v)
        x = push(x, c);
    return ~x;
}
// Fixed four-byte exponent index. Powers x^(8n) modulo the BZip2 generator.
inline const auto weights = []() {
    array<array<C, 256>, 4> W;
    C b = 256;
    for (auto &a : W) {
        C t = 1;
        for (auto &v : a) {
            v = t;
            t = prod(t, b);
        }
        b = t;
    }
    return W;
}();
inline C weight(C n) {
    C w = 1;
    int j = 0;
    while (n) {
        w = prod(w, weights[j++][n & 255]);
        n >>= 8;
    }
    return w;
}
struct Slice {
    int base = 0, n = 0;
    C scale = 1, x = 0;
    C apply(C s) const { return prod(s, scale) ^ x; }
};
inline const auto repeat = []() {
    array<array<C, 256>, 256> a{};
    for (int c = 0; c < 256; c++)
        for (int j = 1; j < 256; j++)
            a[c][j] = push(a[c][j - 1], Byte(c));
    return a;
}();
struct State {
    int d = 0, c = 0;
    auto operator<=>(const State &) const = default;
    void put(int u, Bytes &a) {
        if (d == 4) {
            a.insert(a.end(), u, Byte(c));
            *this = {};
        } else {
            a.push_back(u);
            d = (c == u ? d : 0) + 1;
            c = u;
        }
    }
};
struct Prefix {
    State end;
    Slice range;
};
struct Record {
    int raw, to, c;
    array<Prefix, 5> choices;
    bool merged;
    Slice tail;
    State end;
};
struct Span {
    int base, n;
    uint64_t val; // base >= 0 for pool. -1 for repeated byte, -2 for inline word
};
struct Answer {
    static constexpr int B = 8;
    vector<Span> spans;
    int raw = 0, n = 0, shorts = 0, longest = 0;
    C acc = ~0u;
    State state;
    uint64_t buf = 0;
    int used = 0;
    bool valid() const { return state.d != 4; }
    C checksum() const { return ~acc; }
    void flush() {
        if (!used)
            return;
        spans.push_back({-2, used, buf});
        used = 0;
        buf = 0;
    }
    void append(const Bytes &pool, Slice a, uint64_t value = 0) {
        if (!a.n)
            return;
        n += a.n;
        acc = a.apply(acc);
        if (a.n < B) {
            for (int j = 0; j < a.n; j++) {
                buf |= (a.base < 0 ? value : uint64_t(pool[a.base + j])) << (used++ * 8);
                shorts++;
                if (used == B)
                    flush();
            }
        } else {
            flush();
            spans.push_back({a.base, a.n, value});
        }
    }
    void read(const Bytes &pool, const Record &r) {
        raw += r.raw;
        int k = 0;
        if (state.d == 4) {
            k = 4;
            int c = state.c;
            append(pool, {-1, r.c, weights[0][r.c], repeat[c][r.c]}, c);
        } else {
            if (state.c == r.c)
                k = state.d;
            append(pool, {-1, 1, 256, step[r.c]}, r.c);
        }
        auto &v = r.choices[k];
        append(pool, v.range);
        state = v.end;
        if (r.merged) {
            append(pool, r.tail);
            state = r.end;
        }
    }
    Bytes text(const Bytes &pool) {
        assert(!used);
        Bytes a;
        a.reserve(n);
        int i = 0, l = 0;
        while (int(a.size()) < n) {
            int count = min(B, n - int(a.size())), lookups = 0;
            while (count) {
                auto v = spans.at(i);
                int d = min(v.n - l, count);
                lookups++;
                if (v.base >= 0)
                    a.insert(a.end(), pool.begin() + v.base + l, pool.begin() + v.base + l + d);
                else if (v.base == -1)
                    a.insert(a.end(), d, Byte(v.val));
                else
                    for (int j = l; j < l + d; j++)
                        a.push_back(Byte(v.val >> (j * 8)));
                count -= d;
                l += d;
                if (l == v.n) {
                    l = 0;
                    i++;
                }
            }
            longest = max(longest, lookups);
        }
        assert(i == int(spans.size()) && !l && longest <= 3);
        return a;
    }
};
struct Pieces {
    vector<Record> a;
    Bytes pool;
    int n, head;
    long long prefix = 0, raw_prefix = 0, tail = 0;
    Slice save(const Bytes &v) {
        int start = pool.size();
        pool.insert(pool.end(), v.begin(), v.end());
        C h = 0;
        for (Byte c : v)
            h = push(h, c);
        return {start, int(v.size()), weight(v.size()), h};
    }
    explicit Pieces(const Solver &s, int p) : n(s.ix.n), head(s.rows.rank(p)) {
        a.reserve(s.out.size());
        for (auto &z : s.out) {
            Record r{};
            r.to = s.rows.rank(z.to);
            r.raw = z.word.size();
            r.c = z.word.back();
            // Possible states just after the first raw byte in chronological order.
            State t[5]{{1, r.c}, {2, r.c}, {3, r.c}, {4, r.c}, {}};
            Bytes parts[5];
            int j = r.raw - 1;
            while (j > 0) {
                int c = z.word[--j];
                for (int i = 0; i < 5; i++)
                    t[i].put(c, parts[i]);
                if (t[0] == t[1] && t[0] == t[2] && t[0] == t[3] && t[0] == t[4]) {
                    r.merged = true;
                    break;
                }
            }
            for (int i = 0; i < 5; i++) {
                r.choices[i] = {t[i], save(parts[i])};
                prefix += parts[i].size();
            }
            raw_prefix += r.raw - j;
            if (r.merged) {
                Bytes suffix;
                while (j > 0)
                    t[0].put(z.word[--j], suffix);
                r.tail = save(suffix);
                tail += suffix.size();
                r.end = t[0];
            }
            a.push_back(r);
        }
    }
    Answer choose(const V &permutation) const {
        V rev;
        assert(permutation.size() == a.size());
        int x = head;
        do {
            int j = permutation[x];
            rev.push_back(j);
            x = a[j].to;
            assert(rev.size() <= a.size());
        } while (x != head);
        Answer z;
        for (auto i = rev.rbegin(); i != rev.rend(); i++)
            z.read(pool, a[*i]);
        z.flush();
        return z;
    }
};
// Alter the order in one unknown interval while fixing the histogram.
struct Pending {
    Bytes base;
    int lo, hi, p;
    Bits mask;
    array<int, 256> first{};
    Pending(const Bytes &l, int lo, int hi, int p)
        : base(l), lo(lo), hi(hi), p(p), mask(l.size()) {
        assert(0 <= lo && lo <= hi && hi <= int(l.size()));
        sort(base.begin() + lo, base.begin() + hi);
        mask.fill(lo, hi);
        mask.set(p);
        int m = p < lo;
        for (int i = hi - 1; i >= lo; --i)
            first[base[i]] = m + i - lo;
    }
    V confirm(span<const Byte> late) const {
        assert(int(late.size()) == hi - lo);
        int k = hi - lo + int(p < lo || p >= hi), m = p < lo;
        V v(k);
        iota(v.begin(), v.end(), 0);
        auto next = first;
        for (int i = 0; i < hi - lo; i++) {
            int j = next[late[i]]++;
            assert(j >= m && j < m + hi - lo && base[j - m + lo] == late[i]);
            v[m + i] = j;
        }
        return v;
    }
};
} // namespace release

#pragma once
// Trusted mathematical inputs. Least significant rank at bit 0.
#include <algorithm>
#include <array>
#include <bit>
#include <cassert>
#include <cstdint>
#include <iostream>
#include <map>
#include <numeric>
#include <stdexcept>
#include <utility>
#include <vector>
#if defined(__BMI2__)
#include <immintrin.h>
#endif
namespace measure {
using namespace std;
using U = uint64_t;
using Bits = vector<U>;
using Byte = uint8_t;

inline U low(int x) {
    assert(x >= 0 && x <= 64);
    return x == 64 ? ~U(0) : (U(1) << x) - 1;
}
inline Bits blank(int n) {
    return Bits((n + 63) / 64);
}
inline U take(const Bits &a, int i, int len) {
    if (!len)
        return 0;
    int w = i >> 6, h = i & 63;
    U z = a[w] >> h;
    if (h + len > 64)
        z |= a[w + 1] << (64 - h);
    return z & low(len);
}
inline void put(Bits &a, int i, U z, int len) {
    assert((z & ~low(len)) == 0);
    if (!len)
        return;
    int w = i >> 6, h = i & 63;
    a[w] |= z << h;
    if (h + len > 64)
        a[w + 1] |= z >> (64 - h);
}
inline bool bit(const Bits &a, int x) {
    return (a[x >> 6] >> (x & 63)) & 1;
}
inline void mark(Bits &a, int x) {
    a[x >> 6] |= U(1) << (x & 63);
}
inline void set_range(Bits &a, int x, int y) {
    for (int i = x; i < y; i += 64) {
        int r = min(y - i, 64);
        put(a, i, low(r), r);
    }
}
template <class Fn> void each(const Bits &a, Fn fn) {
    for (int i = 0; i < int(a.size()); i++)
        for (U z = a[i]; z; z &= z - 1)
            fn(64 * i + countr_zero(z));
}
inline U extract(U z, U mask) {
#if defined(__BMI2__)
    return _pext_u64(z, mask);
#else
    U v = 0;
    int j = 0;
    while (mask) {
        v |= ((z >> countr_zero(mask)) & 1) << j++;
        mask &= mask - 1;
    }
    return v;
#endif
}
inline U deposit(U z, U mask) {
#if defined(__BMI2__)
    return _pdep_u64(z, mask);
#else
    U v = 0;
    while (mask) {
        v |= (z & 1) << countr_zero(mask);
        mask &= mask - 1;
        z >>= 1;
    }
    return v;
#endif
}
struct Directory {
    vector<int> c;
    explicit Directory(const Bits &m) : c(m.size() + 1) {
        for (int i = 0; i < int(m.size()); i++)
            c[i + 1] = c[i] + popcount(m[i]);
    }
    int ones(const Bits &m, int i) const {
        int j = i >> 6;
        return c[j] + ((i & 63) ? popcount(m[j] & low(i & 63)) : 0);
    }
};
struct Level {
    Bits mask;
    Directory dir;
    int n, z;
    Level(Bits a, int n) : mask(move(a)), dir(mask), n(n), z(n - dir.c.back()) {}
    Bits send(const Bits &v, bool along_f) const {
        auto r = blank(n);
        int i = 0, j = z;
        for (int w = 0; w < int(mask.size()); w++) {
            U a = mask[w], b = ~a & low(min(n - w * 64, 64));
            int x = popcount(b), y = popcount(a);
            if (along_f) {
                put(r, i, extract(v[w], b), x);
                put(r, j, extract(v[w], a), y);
            } else
                r[w] = deposit(take(v, i, x), b) | deposit(take(v, j, y), a);
            i += x;
            j += y;
        }
        assert(i == z && j == n);
        return r;
    }
    int follow(int i, bool one) const {
        int j = dir.ones(mask, i);
        return one ? z + j : i - j;
    }
};
struct Column {
    int n, b;
    vector<Bits> plane;
    vector<Level> level;
    array<int, 257> c{};
    vector<int> alphabet;
    mutable long long pushes = 0;
    explicit Column(const vector<Byte> &l)
        : n(l.size()), b(max(1, int(bit_width(*max_element(l.begin(), l.end()))))),
          plane(b, blank(n)) {
        assert(n > 0);
        for (int i = 0; i < n; i++) {
            c[l[i] + 1]++;
            for (int j = 0; j < b; j++)
                if ((l[i] >> j) & 1)
                    mark(plane[j], i);
        }
        for (int a = 0; a < 256; a++)
            if (c[a + 1])
                alphabet.push_back(a);
        partial_sum(c.begin(), c.end(), c.begin());
        auto t = plane;
        for (int i = 0; i < b; i++) {
            level.emplace_back(move(t[i]), n);
            for (int j = i + 1; j < b; j++)
                t[j] = level[i].send(t[j], true);
        }
    }
    int prefix(int a, int i) const {
        int h = 0;
        for (int j = 0; j < b; j++) {
            h = level[j].follow(h, (a >> j) & 1);
            i = level[j].follow(i, (a >> j) & 1);
        }
        return c[a] + i - h;
    }
    Bits send(Bits v, bool along_f, int rounds = 1) const {
        for (int r = 0; r < rounds; r++) {
            pushes++;
            for (int j = 0; j < b; j++)
                v = level[along_f ? j : b - 1 - j].send(v, along_f);
        }
        return v;
    }
};
struct Route {
    vector<int> x, y, d;
    vector<U> key;
    int p, start, n, b, D;
    vector<Byte> emit() const {
        vector<Byte> out;
        int i = start;
        do {
            int j = y[i];
            for (int h = d[j] - 1; h >= 0; h--)
                out.push_back((key[j] >> (h * b)) & low(b));
            i = j;
        } while (i != start);
        assert(!out.empty() && int(out.size()) <= n);
        auto sz = out.size();
        for (int j = sz; j < n; j++)
            out.push_back(out[j - sz]);
        return out;
    }
};

inline Route acquire(const Column &l, const Bits &marks, int p, int D) {
    int n = l.n, b = l.b;
    if (b * D > 64)
        throw invalid_argument("implementation uses one 64-bit key");
    assert(bit(marks, p));
    Directory directory(marks);
    auto rank = [&](int j) { return directory.ones(marks, j); };
    int m = rank(n);
    Route r;
    r.p = p;
    r.start = rank(p);
    r.n = n;
    r.b = b;
    r.D = D;
    r.x.reserve(m);
    each(marks, [&](int j) { r.x.push_back(j); });
    r.y.assign(m, -1);
    r.d.assign(m, 0);
    r.key.assign(m, 0);
    vector<vector<int>> ys(D + 1);
    for (bool along_f : {false, true}) {
        auto v = marks, hit = blank(n);
        int found = 0;
        for (int d = 1; d <= D; d++) {
            v = l.send(move(v), along_f);
            for (int z = 0; z < int(v.size()); z++) {
                hit[z] = v[z] & marks[z];
                v[z] ^= hit[z];
            }
            each(hit, [&](int j) {
                if (along_f)
                    ys[d].push_back(rank(j));
                else
                    r.d[rank(j)] = d;
                found++;
            });
            if (found == m)
                break;
        }
        if (found != m)
            throw logic_error("uncovered excursion");
    }
    // Measured planes in chronological order along f. Transpose in 8x8 tiles.
    vector<Bits> bits(D * b, blank(m));
    for (int j = 0; j < b; j++) {
        auto a = l.plane[j];
        for (int d = 0; d < D; d++) {
            if (d)
                a = l.send(move(a), false);
            int i = 0;
            for (int w = 0; w < int(a.size()); w++) {
                int h = popcount(marks[w]);
                put(bits[d * b + j], i, extract(a[w], marks[w]), h);
                i += h;
            }
            assert(i == m);
        }
    }
    for (int i = 0; i < m; i += 8)
        for (int j = 0; j < D * b; j += 8) {
            U t = 0;
            for (int q = 0; q < 8 && q + j < D * b; q++)
                t |= ((bits[j + q][i >> 6] >> (i & 63)) & 255) << (8 * q);
            // Swap index-bit pairs in one 8x8 bit tile.
            auto flip = [&](int s, U mask) {
                U u = (t ^ (t >> s)) & mask;
                t ^= u ^ (u << s);
            };
            flip(7, 0x00aa00aa00aa00aaULL);
            flip(14, 0x0000cccc0000ccccULL);
            flip(28, 0x00000000f0f0f0f0ULL);
            for (int q = 0; q < 8 && q + i < m; q++)
                r.key[i + q] |= ((t >> (8 * q)) & 255) << j;
        }
    vector<int> ids(m), v(m);
    iota(ids.begin(), ids.end(), 0);
    for (int j = 0; j < m; j++)
        r.key[j] &= low(b * r.d[j]);
    auto sort_digit = [&](auto digit) {
        array<int, 257> c{};
        for (int i : ids)
            c[digit(i) + 1]++;
        partial_sum(c.begin(), c.end(), c.begin());
        for (int i : ids)
            v[c[digit(i)]++] = i;
        swap(ids, v);
    };
    for (int j = 0; j < b * D; j += 8)
        sort_digit([&](int i) { return (r.key[i] >> j) & 255; });
    sort_digit([&](int i) { return r.d[i]; });
    int i = 0;
    for (int d = 1; d <= D; d++)
        for (int j : ys[d]) {
            assert(r.d[ids[i]] == d);
            r.y[j] = ids[i++];
        }
    assert(i == m);
    return r;
}
} // namespace measure

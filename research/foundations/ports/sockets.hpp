#pragma once
#include <algorithm>
#include <array>
#include <bit>
#include <cassert>
#include <cstdint>
#include <cstring>
#include <immintrin.h>
#include <vector>

// Recognition and decoding of the fixed 14-letter experimental family.
// This is not a replacement for a general parser. One trusted block size.
namespace sockets {
using u = std::uint32_t;
using w = std::uint64_t;
using b = std::uint8_t;
using Bytes = std::vector<b>;
using Tape = std::vector<w>;
constexpr u S = 10;
constexpr u mask(u bits) {
    return (1u << bits) - 1;
}
constexpr w bits(u x) {
    return x == 64 ? ~w(0) : (w(1) << x) - 1;
}
constexpr u rev(u x, u k) {
    x = ((x & 0x55555555) << 1) | ((x >> 1) & 0x55555555);
    x = ((x & 0x33333333) << 2) | ((x >> 2) & 0x33333333);
    x = ((x & 0x0f0f0f0f) << 4) | ((x >> 4) & 0x0f0f0f0f);
    return k ? __builtin_bswap32(x) >> (32 - k) : 0;
}
constexpr u entry(u x) {
    x <<= 24;
    for (u j = 0; j < 8; j++)
        x = (x << 1) ^ ((x >> 31) * 0x04C11DB7);
    return x;
}
inline constexpr auto polynomial = []() {
    std::array<u, 256> a{};
    for (u i = 0; i < 256; i++)
        a[i] = entry(i);
    return a;
}();
#ifdef SOCKET_MATCH
extern "C" u matched_check(const b *, std::size_t);
inline u crc(const Bytes &v) {
    return matched_check(v.data(), v.size());
}
#else
inline u crc(const Bytes &v) {
    u r = ~0u;
    for (b x : v)
        r = (r << 8) ^ polynomial[(r >> 24) ^ x];
    return ~r;
}
#endif
struct Header {
    const Bytes &raw;
    u pos = 0, expected = 0;
    bool ok = true;
    u take(u k) {
        assert(k <= 32 && pos + k <= raw.size() * 8);
        u x = 0;
        while (k--) {
            x = 2 * x + ((raw[pos / 8] >> (7 - pos % 8)) & 1);
            pos++;
        }
        return x;
    }
    void check(u k, u x) { ok &= take(k) == x; }
    bool parse(u n, u primary) {
        u groups = (n + 50) / 50,
          length = 32 + 48 + 32 + 1 + 24 + 32 + 3 + 15 + groups + 42 + 4 * (n + 1) + 48 + 32;
        if (raw.size() != (length + 7) / 8)
            return false;
        check(32, 0x425a6839);
        check(24, 0x314159);
        check(24, 0x265359);
        expected = take(32);
        check(1, 0);
        check(24, primary);
        check(16, 0x8000);
        check(16, 0xfffc);
        check(3, 2);
        check(15, groups);
        while (groups >= 32) {
            check(32, 0);
            groups -= 32;
        }
        check(groups, 0);
        check(21, 4u << 16);
        check(21, 4u << 16);
        u start = pos;
        pos += 4 * n;
        check(4, 15);
        check(24, 0x177245);
        check(24, 0x385090);
        check(32, expected);
        assert(length == pos);
        check(raw.size() * 8 - pos, 0);
        pos = start;
        return ok;
    }
    // The footer guarantees at least nine following bytes.
    w load() const {
        w a = 0;
        const b *p = raw.data() + (pos >> 3);
        assert((pos >> 3) + 9 <= raw.size());
        std::memcpy(&a, p, 8);
        a = __builtin_bswap64(a);
        u k = pos & 7;
        return __builtin_bswap64((a << k) | (u(p[8]) >> (8 - k)));
    }
    b next() {
        auto x = b(load());
        pos += 8;
        return x;
    }
};

// A stack of whole types. Weights two for the two mixed pairs, one for
// each of the ten distinct terminating letters. All actions on this
// stack are prescribed by the shape alone. No call observes a control.
struct Types {
    std::array<u, 12> seq{};
    Types() {
        for (u i = 0; i < 12; i++)
            seq[i] = i;
    }
    u move(u type) {
        u i = 0, m = 0;
        while (seq[i] != type) {
            m += 1 + (seq[i] < 2);
            i++;
        }
        while (i) {
            seq[i] = seq[i - 1];
            i--;
        }
        seq[0] = type;
        return m;
    }
};

struct Family {
    u h, p, a, M, B, A, n, L;
    std::vector<Tape> t;
    Types types;
    u prev[2]{1, 1};
    u c = 0;
    u pairkeys = 0, leaftests = 0, takes = 0, turns = 0;
    Family(u h, u p)
        : h(h), p(p), a(h - p), M(1u << h), B(1u << p), A(1u << a), n(S * M * (h + 1)),
          L(S * (h + 1)), t(S * h, Tape(M / 128)) {
        assert(7 <= h && h <= 12 && 6 <= p && p < h);
    }
    Tape &tape(u s, u r) { return t[s * h + r]; }
    const Tape &tape(u s, u r) const { return t[s * h + r]; }
    static u get(const Tape &x, u i) { return (x[i / 64] >> (i % 64)) & 1; }
    static u get8(const Tape &x, u i) { return (x[i / 8] >> (8 * (i % 8))) & 255; }
    static void put(Tape &x, u i, w v, u count) {
        assert(count >= 1 && count <= 8 && i % 64 + count <= 64);
        x[i / 64] |= (v & bits(count)) << (i % 64);
    }
    static u code(u rank) { return rank ? rank + 1 : 0; }
    bool list(Header &in, u d, u prefix) {
        if (d == h) {
            leaftests++;
            for (u i = 0; i < 10; i += 2) {
                u x = code(types.move((i + 1) % 10 + 2));
                u y = code(types.move((i + 2) % 10 + 2));
                if (in.next() != 16 * x + y)
                    return false;
            }
            return true;
        }
        pairkeys++;
        u w0 = (M >> d) / 2, begin = prefix * w0, kind = d & 1;
        u m = types.move(kind);
        u z = prev[kind];
        // Record orientation t in one bit per pair. Previous parity
        // before this type equals z XOR 1. Only the first pair of a
        // whole prefix has a potentially nonzero base rank m.
        u word = in.next();
        u k = word >> 4;
        if ((word & 15) != m + 2 || (k != code(m) && k != m + 2))
            return false;
        z ^= k == code(m);
        put(tape(0, d), begin, z, 1);
        for (u s = 0; s < S; s++) {
            auto &out = tape(s, d);
            for (u j = (s == 0); j < w0;) {
                u count = std::min(w0 - j, 8u - ((begin + j) & 7));
                w packed = in.load();
                constexpr w choice = 0x2020202020202020ull, fixed = 0x0202020202020202ull;
                if (((packed & ~choice) ^ fixed) & bits(8 * count))
                    return false;
                u v = u(_pext_u64(~packed, choice));
                v ^= v << 1;
                v ^= v << 2;
                v ^= v << 4;
                v ^= 0 - z;
                put(out, begin + j, v, count);
                z = v >> (count - 1) & 1;
                takes++;
                in.pos += 8 * count;
                j += count;
            }
        }
        prev[kind] = z;
        return true;
    }
    // Sorted trie of tag histories. A separator at the current node
    // is larger than either of the permitted bit labels below it.
    bool visit(Header &in, u d, u prefix, u last) {
        if (d < h) {
            for (u kind = 0; kind < 2; kind++)
                if (last != kind) {
                    for (u digit : {0, 1})
                        if (!visit(in, d + 1, 2 * prefix + digit, kind))
                            return false;
                }
        }
        if (last == 1)
            return true;
        return list(in, d, prefix);
    }

    static w pattern(u i, u bit) {
        constexpr w p[6] = {0xaaaaaaaaaaaaaaaaULL, 0xccccccccccccccccULL,
                            0xf0f0f0f0f0f0f0f0ULL, 0xff00ff00ff00ff00ULL,
                            0xffff0000ffff0000ULL, 0xffffffff00000000ULL};
        return bit < 6 ? p[bit] : w(0) - ((i >> (bit - 6)) & 1);
    }

    static w transpose(w x) {
        w y = (x ^ (x >> 7)) & 0x00AA00AA00AA00AAull;
        x ^= y ^ (y << 7);
        y = (x ^ (x >> 14)) & 0x0000CCCC0000CCCCull;
        x ^= y ^ (y << 14);
        y = (x ^ (x >> 28)) & 0x00000000F0F0F0F0ull;
        return x ^ y ^ (y << 28);
    }
    bool mirror(const Tape &original, const Tape &copy) const {
        // Transpose each 8x8 square, reversing the three index fields.
        u rest = h - 7, N = 1u << rest;
        for (u j = 0; j < N; j++) {
            w packed = 0;
            for (u r = 0; r < 8; r++)
                packed |= w(get8(original, N * rev(r, 3) + j)) << (8 * r);
            auto y = transpose(packed);
            for (u r = 0; r < 8; r++)
                if (get8(copy, N * rev(r, 3) + rev(j, rest)) != b(y >> (8 * r)))
                    return false;
        }
        return true;
    }
    bool verify() {
        c = 0;
        for (u d = 0; d < h; d++) {
            u r = h - 1 - d, bit = (r + h - d) % h;
            u bound = (M / 2) >> d;
            u z = get(tape(2, d), 0);
            if (d < a)
                c |= z << d;
            for (u i = 0; i < M / 128; i++) {
                w j1 = r == d ? 0 : pattern(i, bit - 1);
                w j2 = r > d ? j1 : 0;
                w inc = i * 64 >= bound ? 0 : bits(std::min(64u, bound - 64 * i));
                if (tape(0, d)[i] != j1 || tape(3, d)[i] != j1 || tape(1, d)[i] != j2 ||
                    tape(4, d)[i] != j2 || tape(6, d)[i] != inc || tape(7, d)[i] ||
                    tape(8, d)[i] || tape(9, d)[i])
                    return false;
                if (d < a && (tape(2, d)[i] != w(0) - z || tape(5, h - 1 - d)[i] != w(0) - z))
                    return false;
            }
            if (d >= a && !mirror(tape(2, d), tape(5, h - 1 - d)))
                return false;
        }
        return true;
    }

    // Only 8 and 16 bit lanes here. In the work bound use b itself.
    template <class F> static std::vector<F> image(Family &g) {
        const u n = g.M, w0 = sizeof(F) * 8, q = 32 / w0;
        std::vector<F> curr(n), next(n);
        for (u j = 0; j < n; j++)
            curr[j] = F(j >> g.a);
        constexpr w one = sizeof(F) == 1 ? 0x0001000100010001ull : 0x0000000100000001ull;
        constexpr w keep = one * ((1ull << w0) - 1);
        for (u d = g.h; d-- > g.a;) {
            auto &ctrl = g.tape(2, d);
            for (u j = 0; j < n / 2; j += q) {
                u zero = 0, pos = 0;
                std::memcpy(&zero, curr.data() + j, 4);
                std::memcpy(&pos, curr.data() + j + n / 2, 4);
                w z = _pdep_u64(zero, keep), p = _pdep_u64(pos, keep);
                w sw = _pdep_u64(ctrl[j / 64] >> (j % 64), one) * ((w(1) << w0) - 1);
                w delta = (z ^ p) & sw;
                w out = (z ^ delta) | ((p ^ delta) << w0);
                std::memcpy(next.data() + 2 * j, &out, 8);
                g.turns++;
            }
            curr.swap(next);
        }
        // Put fields in output order within each block.
        for (u j = 0; j < n; j++)
            next[j] = curr[(j & ~(g.B - 1)) + rev(j & (g.B - 1), g.p)];
        return next;
    }
    enum class Method { Batch, Fixed };
    struct Price {
        u turns = 0, packets = 0, variable = 0, switched = 0, sites = 0, leaves = 0, reads = 0;
    };
    Price price{};
    // Both use identical number of output words. Only this passage
    // from one array to another can depend on the inputs in the batch.
    template <class F> std::vector<F> deliver(std::vector<F> in, Method mode) {
        u block = B * sizeof(F) / 8;
        price.packets = A * block;
        std::vector<F> tmp(M);
        if (mode == Method::Batch) {
            for (u j = 0; j < A; j++)
                std::memcpy(tmp.data() + j * B, in.data() + (j ^ c) * B, B * sizeof(F));
            price.variable = price.packets;
            in.swap(tmp);
        } else {
            for (u s = 0; s < a; s++) {
                u bit = 1u << s;
                w select = w(0) - ((c >> s) & 1);
                for (u j = 0; j < A; j++)
                    if (!(j & bit)) {
                        for (u r = 0; r < B; r += 8 / sizeof(F)) {
                            auto k = j * B + r, l = k + bit * B;
                            w x, y;
                            std::memcpy(&x, in.data() + k, 8);
                            std::memcpy(&y, in.data() + l, 8);
                            w d = (x ^ y) & select;
                            x ^= d;
                            y ^= d;
                            std::memcpy(tmp.data() + k, &x, 8);
                            std::memcpy(tmp.data() + l, &y, 8);
                        }
                    }
                price.switched += price.packets;
                in.swap(tmp);
            }
        }
        return in;
    }
    u j1(u x) const { return rev(x, h) ^ (x & mask(h / 2)); }
    template <class F> Bytes render(Method mode) {
        auto line = deliver(image<F>(*this), mode);
        Bytes out(n);
        w each = _pdep_u64(mask(8), 0x0101010101010101ull);
        constexpr w tags = 0x0200020002000200ull;
        for (u x = 0; x < M; x++) {
            u t = rev(x >> p, a), g = t ^ c;
            u y = (u(line[t * B + (x & (B - 1))]) << a) | g;
            u inc = (x + 1) & (M - 1);
            u names[S] = {j1(x), rev(x, h), y, j1(y), rev(y, h), x, inc, inc, inc, inc};
            for (u s = 0; s < S; s++) {
                u start = n - (x * L + (s + 1) * (h + 1));
                out[start] = b(4 + (s + 1) % S);
                w left = __builtin_bswap64(_pdep_u64(names[s], each) | tags);
                std::memcpy(out.data() + start + 1 + (h > 8 ? h - 8 : 0),
                            reinterpret_cast<const b *>(&left) + (h < 8 ? 8 - h : 0),
                            std::min(8u, h));
                if (h > 8) {
                    w more = __builtin_bswap64(_pdep_u64(names[s] >> 8, each) | tags);
                    std::memcpy(out.data() + start + 1,
                                reinterpret_cast<const b *>(&more) + (16 - h), h - 8);
                }
            }
        }
        return out;
    }
    bool decode(const Bytes &raw, Method mode, Bytes &out) {
        Header in{raw};
        if (!in.parse(n, n - S * M))
            return false;
        u start = in.pos;
        if (!visit(in, 0, 0, 2) || in.pos != start + 4 * n || !verify())
            return false;
        assert(pairkeys == M - 1 && leaftests == M);
        auto tmp = p <= 8 ? render<b>(mode) : render<std::uint16_t>(mode);
        if (crc(tmp) != in.expected)
            return false;
        price.turns = turns;
        price.sites = pairkeys;
        price.leaves = leaftests;
        price.reads = takes;
        out.swap(tmp);
        return true;
    }
};
} // namespace sockets

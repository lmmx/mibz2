#pragma once
// Experimental parsing of trusted lbzip blocks for studies of two-tape alignment.
#include "data.hpp"
namespace phase {
using U = uint64_t;
using V = vector<int>;
using Y = vector<Byte>;
using Entry = uint16_t;
using I = long long;
inline int code(int x) {
    return x >> 5;
}
inline int len(int x) {
    return x & 31;
}
struct Input {
    Y v;
    int n, p = 0;
    explicit Input(const char *path) {
        ifstream f(path, ios::binary);
        if (!f)
            throw logic_error("input");
        f.seekg(0, ios::end);
        int m = f.tellg();
        assert(m > 0 && m < 1 << 27);
        v.resize(m + 16);
        n = m * 8;
        f.seekg(0);
        f.read(reinterpret_cast<char *>(v.data()), m);
        assert(f);
    }
    U peek(int i, int w) const {
        assert(i >= 0 && i < n + 64 && w > 0 && w <= 56);
        U x;
        memcpy(&x, v.data() + (i >> 3), 8);
        return (__builtin_bswap64(x) << (i & 7)) >> (64 - w);
    }
    U get(int w) {
        auto x = peek(p, w);
        p += w;
        assert(p <= n);
        return x;
    }
};
struct Table {
    V lengths, codes;
    int width = 0, count = 0;
    vector<Entry> lut;
    explicit Table(Input &a, int alpha, bool used) : lengths(alpha), codes(alpha) {
        int b = a.get(5);
        for (int &l : lengths) {
            while (a.get(1))
                b += a.get(1) ? -1 : 1;
            assert(b > 0 && b <= 20);
            width = max(width, l = b);
        }
        if (used)
            lut.resize(1 << width);
        for (int d = 1; d <= width; d++)
            for (int i = 0; i < alpha; i++)
                if (lengths[i] == d) {
                    int u = 1 << (width - d);
                    assert(!(count % u) && count + u <= 1 << width);
                    codes[i] = count / u;
                    if (used)
                        fill_n(lut.begin() + count, u, (i << 5) | d);
                    count += u;
                }
    }
    int load(const Input &input, int i) const {
        assert(!lut.empty());
        return lut[input.peek(i, width)];
    }
    bool complete() const { return count == (1 << width); }
    double mass(int s) const { return ldexp(1.0, -lengths[s]); }
};
struct Header {
    int index, stream, level, magic, start, end, p, eob, n;
    uint32_t crc;
    Y seq, sel;
    vector<Table> t;
    V position, work;
    vector<Entry> symbol;
    const Input &data;
    explicit Header(Input &a, int id, int stream, int level)
        : index(id), stream(stream), level(level), magic(a.p - 48), data(a) {
        crc = a.get(32);
        int old = a.get(1);
        assert(!old);
        p = a.get(24);
        U used = a.get(16);
        for (int i = 0; i < 16; i++)
            if ((used >> (15 - i)) & 1) {
                U part = a.get(16);
                for (int j = 0; j < 16; j++)
                    if ((part >> (15 - j)) & 1)
                        seq.push_back(i * 16 + j);
            }
        eob = seq.size() + 1;
        int ng = a.get(3), s = a.get(15);
        assert(ng >= 2 && ng <= 6 && s >= 1);
        V list(ng);
        iota(list.begin(), list.end(), 0);
        vector<bool> needed(ng);
        for (int i = 0; i < s; i++) {
            int j = 0;
            while (a.get(1))
                j++;
            needed.at(list.at(j)) = true;
            rotate(list.begin(), list.begin() + j, list.begin() + j + 1);
            sel.push_back(list[0]);
        }
        for (int i = 0; i < ng; i++)
            t.emplace_back(a, eob + 1, needed[i]);
        start = a.p;
        int factor = 1, m = 0;
        for (int i = 0;; i++) {
            int q = t[sel.at(i / 50)].load(a, a.p);
            int v = code(q);
            assert(len(q) > 0);
            position.push_back(a.p);
            work.push_back(m);
            symbol.push_back(v);
            a.p += len(q);
            if (v == eob)
                break;
            if (v < 2) {
                m += (v + 1) * factor;
                factor *= 2;
            } else {
                m++;
                factor = 1;
            }
            assert(m <= level * 100000);
        }
        end = a.p;
        position.push_back(end);
        work.push_back(m);
        n = m;
        assert(n > 0 && p < n && end <= data.n);
    }
    int size() const { return symbol.size(); }
    int limit() const { return level * 100000; }
    void check(const Block &b) const {
        assert(b.id == index && b.p == p && b.n == n && b.crc == crc && b.entropy == symbol);
        assert(equal(seq.begin(), seq.end(), b.alphabet.begin()));
    }
};
template <class Fn> void visit(const char *path, istream &input, Fn fn) {
    Input a(path);
    int id = 0, s = 0;
    Block b;
    while (a.p < a.n) {
        U word = a.get(32);
        assert((word >> 8) == 0x425a68);
        int level = int(word & 255) - '0';
        assert(level >= 1 && level <= 9);
        uint32_t crc = 0;
        for (;;) {
            U m = a.get(48);
            if (m == 0x177245385090ULL) {
                U y = a.get(32);
                assert(crc == y);
                a.p = ((a.p + 7) / 8) * 8;
                break;
            }
            assert(m == 0x314159265359ULL);
            Header h(a, id++, s, level);
            if (!b.read(input))
                throw logic_error("missing observation");
            h.check(b);
            crc = rotl(crc, 1) ^ h.crc;
            if constexpr (is_invocable_v<Fn, const Header &, const Block &>)
                fn(h, b);
            else
                fn(h);
        }
        s++;
    }
    assert(a.p == a.n && !b.read(input));
}
} // namespace phase

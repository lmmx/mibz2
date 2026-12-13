#pragma once
// Independent bzip2 one-block stream replays of selection masks with equal-length codes.
// No emitted compressed or uncompressed data. Uses the public libbz2 ABI.
#include "phase.hpp"
using namespace phase;
extern "C" int BZ2_bzBuffToBuffDecompress(char *, unsigned *, char *, unsigned, int, int);
V nums(string s) {
    replace(s.begin(), s.end(), ',', ' ');
    istringstream in(s);
    return {istream_iterator<int>(in), istream_iterator<int>()};
}
struct Case {
    int id = -1, safe = 0;
    V w, p, actions;
    string control;
    vector<string> sel;
    bool read(istream &in) {
        string a, b, c;
        if (!(in >> id >> safe >> a >> b >> control >> c))
            return false;
        w = nums(a);
        p = nums(b);
        actions = nums(c);
        assert(w.size() == p.size() && p.size() == 2 * actions.size() + 1 &&
               control.size() == actions.size() && p[0] == 0);
        return true;
    }
};
struct Stream {
    Y base, buf, un;
    int bits = 0;
    vector<V> flip;
    void push(U x, int n) {
        for (int i = n - 1; i >= 0; --i) {
            if (!(bits & 7))
                base.push_back(0);
            base.back() |= ((x >> i) & 1) << (7 - (bits & 7));
            bits++;
        }
    }
    explicit Stream(const Header &h, const Case &c) {
        push(0x425a6830u + h.level, 32);
        int u = h.magic;
        while (u < h.end) {
            int k = min(50, h.end - u);
            push(h.data.peek(u, k), k);
            u += k;
        }
        push(0x177245385090, 48);
        push(h.crc, 32);
        for (int i : c.actions) {
            int x = h.symbol[i], y = h.symbol[i + 1], z = h.symbol[i + 2], v = h.symbol[i + 3];
            assert(x >= 2 && y >= 3 && z >= 3 && (v == 2 || v == 3));
            assert(c.control[flip.size()] == char('0' + int(x >= y)));
            V t;
            auto alter = [&](int j, int a) {
                auto &tab = h.t[h.sel[j / 50]];
                int old = h.symbol[j];
                assert(a > 1 && a < h.eob);
                int len = tab.lengths.at(a);
                assert(len == tab.lengths.at(old) && h.position[j + 1] - h.position[j] == len);
                U delta = tab.codes.at(a) ^ tab.codes.at(old);
                for (int r = 0; r < len; r++)
                    if ((delta >> (len - 1 - r)) & 1)
                        t.push_back(32 + h.position[j] - h.magic + r);
            };
            alter(i, y - (x >= y));
            alter(i + 1, x + (x < y));
            alter(i + 3, 5 - v);
            assert(t.size());
            flip.push_back(move(t));
        }
        un.resize(1 + accumulate(c.w.begin(), c.w.end(), 0));
    }
    void test(const Case &c, const V &go, const V &pos, const Y &ref, const string &mask) {
        assert(mask.size() == (flip.size() + 3) / 4);
        buf = base;
        auto bit = [&](int k) {
            char h = mask[k / 4];
            int d = h <= '9' ? h - '0' : h - 'a' + 10;
            assert(d >= 0 && d <= 15);
            return (d >> (k % 4)) & 1;
        };
        for (int i = 0; i < int(flip.size()); i++)
            if (bit(i))
                for (int j : flip[i])
                    buf[j / 8] ^= 128 >> (j % 8);
        for (int i = flip.size(); i < int(4 * mask.size()); i++)
            assert(!bit(i));
        unsigned n = un.size();
        int e = BZ2_bzBuffToBuffDecompress((char *)un.data(), &n, (char *)buf.data(),
                                           buf.size(), 0, 0);
        assert(e == 0 && n == ref.size());
        int s = 0, j = 0;
        for (int k = 0; k < int(go.size()); k++) {
            assert((s == 0) == (k == 0));
            int w = c.w[s];
            assert(w > 0 && j + w <= int(n) && pos[s] + w <= int(n));
            assert(!memcmp(&un[j], &ref[pos[s]], w));
            j += w;
            s = go[s];
            if (s && bit((s - 1) / 2))
                s = 1 + ((s - 1) ^ 1);
        }
        assert(!s && j == int(n));
        assert((!memcmp(ref.data(), un.data(), n)) ==
               all_of(mask.begin(), mask.end(), [](char c) { return c == '0'; }));
    }
};

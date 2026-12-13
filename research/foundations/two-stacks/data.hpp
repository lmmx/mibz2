#pragma once
// Trusted research data from ../connection-halving/entropy.rs. No production parser or
// malformed-input claim.
#include <bits/stdc++.h>
using namespace std;
using Byte = uint8_t;
struct Run {
    int a, w;
};
struct Block {
    int id = -1, p, n;
    uint32_t crc;
    array<Byte, 256> alphabet;
    vector<uint16_t> entropy;
    vector<Run> runs;
    bool read(istream &in) {
        uint32_t h[4];
        in.read((char *)h, 16);
        if (!in.gcount())
            return false;
        assert(in && h[2] >= 2 && h[2] <= 257 && h[3] <= 900100);
        id++;
        p = h[1];
        crc = h[0];
        in.read((char *)alphabet.data(), 256);
        entropy.resize(h[3]);
        in.read((char *)entropy.data(), entropy.size() * 2);
        assert(in && entropy.back() == h[2]);
        n = 0;
        runs.clear();
        auto m = alphabet;
        int z = 1, w = 0;
        for (auto v : entropy) {
            assert(v <= h[2]);
            if (v < 2) {
                w += (1 + v) * z;
                z *= 2;
                continue;
            }
            if (w) {
                runs.push_back({m[0], w});
                n += w;
            }
            if (v == h[2])
                break;
            rotate(m.begin(), m.begin() + v - 1, m.begin() + v);
            w = 1;
            z = 1;
        }
        assert(p < n && n <= 900000);
        return true;
    }
    vector<Byte> last() const {
        vector<Byte> l;
        l.reserve(n);
        for (auto [a, w] : runs)
            l.insert(l.end(), w, a);
        return l;
    }
};
template <class V> vector<int> standard(const V &l) {
    array<int, 257> c = {};
    for (auto a : l)
        c[a + 1]++;
    partial_sum(c.begin(), c.end(), c.begin());
    vector<int> f(l.size());
    int i = 0;
    for (auto a : l)
        f[i++] = c[a]++;
    return f;
}
vector<Byte> oracle(const vector<Byte> &l, int p) {
    auto f = standard(l);
    vector<Byte> text(l.size());
    for (int j = int(l.size()); j;) {
        text[--j] = l[p];
        p = f[p];
    }
    return text;
}
vector<Byte> finish(const vector<Byte> &text) {
    vector<Byte> v;
    int last = -1, k = 0;
    for (int a : text) {
        if (k == 4) {
            v.insert(v.end(), a, last);
            k = 0;
            last = -1;
        } else {
            v.push_back(a);
            k = a == last ? k + 1 : 1;
            last = a;
        }
    }
    assert(k != 4);
    return v;
}

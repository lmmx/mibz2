#pragma once
#include "crossing.hpp"
namespace sweeps {
using namespace crossing;
struct Geometry {
    int B, g, n, s;
    U variants = 1;
    V middle;
    Geometry(int b, int width) : B(b), g(width), n(1 + B * B * g), s(B * g) {
        assert(g >= 2 && g <= 20);
        for (int j = 2; j <= g; j++)
            variants *= j;
        V order = seq(n);
        for (int p = n - 2; p >= 0; p--) {
            int cell = p / g, loc = 1 + (cell % B * B + cell / B) * g + p % g;
            auto it = find(order.begin(), order.end(), loc);
            int u = it - order.begin();
            assert(u > 0 && u < n);
            middle.push_back(u);
            rotate(order.begin(), it, it + 1);
        }
        middle.push_back(n - 1);
    }
    V unpack(U x) const {
        assert(x < variants);
        V t = seq(g), p;
        for (int i = g; i; i--) {
            int j = x % i;
            p.push_back(t[j]);
            t.erase(t.begin() + j);
            x /= i;
        }
        return p;
    }
    U pack(span<const int> p) const {
        U r = 0, w = 1;
        V t = seq(g);
        for (int u : p) {
            auto it = find(t.begin(), t.end(), u);
            assert(it != t.end());
            r += w * (it - t.begin());
            w *= t.size();
            t.erase(it);
        }
        assert(t.empty());
        return r;
    }
    // This function has access to only a single input row.
    V row(span<const U> values, bool restore) const {
        V a(s);
        for (int j = 0; j < B; j++) {
            auto u = unpack(values[j]);
            for (int r = 0; r < g; r++) {
                int x = j * g + r, y = j * g + u[r];
                if (restore)
                    a[y] = x;
                else
                    a[x] = y;
            }
        }
        V rem = seq(s), ranks;
        for (int k = s - 1; k >= 0; k--) {
            auto it = find(rem.begin(), rem.end(), a[k]);
            assert(it != rem.end());
            // All positions outside this row precede its unconsumed entries,
            // whether moved or not. The moved part of this row does so too.
            int rank = (n - s) + (s - 1 - k) + (it - rem.begin());
            assert(rank > 0 && rank < n);
            ranks.push_back(rank);
            rem.erase(it);
        }
        return ranks;
    }
    V compile(span<const U> v) const {
        V code;
        for (bool r : {false, true}) {
            if (r)
                for (int j = 0; j < 2; j++)
                    code.insert(code.end(), middle.begin(), middle.end());
            for (int i = B - 1; i >= 0; i--) {
                auto x = row(v.subspan(i * B, B), r);
                code.insert(code.end(), x.begin(), x.end());
            }
            code.push_back(n - 1);
        }
        return code;
    }
    vector<U> read(span<const int> x) const {
        vector<U> v;
        assert(x.size() == size_t(4 * n));
        for (int j = 0; j < B; j++)
            for (int i = 0; i < B; i++) {
                V p;
                for (int z = 0; z < g; z++) {
                    int pos = (j * B + i) * g + z;
                    int c = x[2 * n - 2 - pos] - 1;
                    assert(c / g == i * B + j);
                    p.push_back(c % g);
                }
                v.push_back(pack(p));
            }
        return v;
    }
};
} // namespace sweeps

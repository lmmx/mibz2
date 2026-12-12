#pragma once
#include "depthprice.hpp"
namespace bank {
using Mask = array<int, 8>;
constexpr Mask uniform = {1, 1, 1, 1, 1, 1, 1, 1};
struct Need {
    Mask need{};
    int q = 0;
    Mask depths{};
    void see(int n, int d) {
        int bit = 1 << d;
        need[n] += !(depths[n] & bit);
        depths[n] |= bit;
    }
    int total() const { return accumulate(need.begin(), need.end(), 0); }
};
struct Profiles {
    vector<Need> states[2];
    int hi = 0, spread = 0, best = 0, width = 0;
    explicit Profiles(const Survey &p, int b = 7) {
        int have[8]{};
        for (int d = 0; d < b; d++)
            have[d] = p.nmask(d, b);
        for (int e = 0; e < 2; e++) {
            for (int q = p.a.root; q; q--) {
                Need v;
                v.q = q;
                bool active = false;
                for (int x : p.at[q]) {
                    if (x != 1 && (x & 1) != e)
                        continue;
                    active = true;
                    int d = p.depth(x);
                    if (d >= b)
                        v.see(0, 0);
                    else
                        for (int y = have[d]; y; y &= y - 1)
                            v.see(__builtin_ctz(y), d);
                }
                if (active)
                    states[e].push_back(v);
            }
            width = max(width, int(states[e].size()));
            int s = 0, t = 0;
            for (auto &v : states[e]) {
                hi = max(hi, v.total());
                s += max(1, *max_element(v.need.begin(), v.need.end()));
                t += max(1, (v.total() + 7) / 8);
            }
            spread = max(spread, s);
            best = max(best, t);
        }
    }
};
struct Plan {
    static constexpr int INF = 128;
    int least = INF;
    // Two banks of eight slots per nibble.
    Mask A = uniform, B = {1, 3, 2, 1, 1, 0, 0, 0};
    int cost(const vector<Need> &v, vector<pair<int, int>> *path = nullptr) const {
        // x A, y B yield count capacities x*A + y*B. More than max(d) of a type always
        // dominated.
        int k = 0;
        array<int, 9> minB;
        minB.fill(INF);
        minB[0] = 0;
        pair<int, int> pick[17][9]{};
        for (auto &t : v) {
            array<int, 9> b;
            b.fill(INF);
            int prev = INF;
            for (int a = 0; a <= min(8, max(1, *max_element(t.need.begin(), t.need.end())));
                 a++) {
                int needB = a == 0;
                for (int n = 0; n < 8; n++) {
                    int r = t.need[n] - A[n] * a;
                    if (r > 0)
                        needB = max(needB, B[n] ? (r + B[n] - 1) / B[n] : INF);
                }
                if (needB >= prev)
                    continue;
                prev = needB;
                for (int x = a; x <= 8; x++)
                    if (minB[x - a] + needB < b[x]) {
                        b[x] = minB[x - a] + needB;
                        if (path)
                            pick[k][x] = {a, needB};
                    }
            }
            minB = b;
            k++;
        }
        int val = INF, at = -1;
        for (int x = 0; x <= 8; x++)
            if (minB[x] <= 8 && x + minB[x] < val) {
                val = x + minB[x];
                at = x;
            }
        if (path && at >= 0) {
            path->resize(k);
            while (k) {
                k--;
                auto g = pick[k][at];
                (*path)[k] = g;
                at -= g.first;
            }
            assert(!at);
        }
        return val;
    }
    int price(const Profiles &p) const {
        if (p.best > 16)
            return INF;
        int u = cost(p.states[0]);
        return u >= INF ? u : max(u, cost(p.states[1]));
    }
};
} // namespace bank

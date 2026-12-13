#pragma once
#include "phase.hpp"
namespace cone {
using namespace phase;
// Build from lengths alone. Zero is an ordinary completed leaf. -1 is a stop.
// label 1..m is a residual state. No allocated 2^depth tree.
using Seg = array<int, 2>;
struct Tree {
    int states = 0, width = 0;
    int split[21]{};
    int E = 0;
    Seg branch[259]{};
    int root = 0;
    int id(int x, int y) {
        if (x == -1 && y == -1)
            return -1;
        for (int j = states; j; j--)
            if (branch[j][0] == x && branch[j][1] == y)
                return j;
        branch[++states] = {x, y};
        return states;
    }
    Tree(const V &len, int h, bool eob) {
        int num[21] = {}, rem[21] = {1};
        for (int d : len) {
            assert(d > 0 && d <= 20);
            num[d]++;
            width = max(width, d);
        }
        for (int i = 1; i <= width; ++i) {
            rem[i] = 2 * rem[i - 1] - num[i];
            assert(rem[i] >= 0 && rem[i] < 259);
            split[i] = rem[i];
        }
        assert(rem[width] == 0);
        E = len.back();
        h = min(width, h);
        int buf[259];
        fill_n(buf, rem[h], -1);
        for (int i = h; i > 0; --i) {
            auto v = [&](int j) {
                return j < rem[i] ? buf[j] : ((eob && i == E && j == rem[i]) ? -1 : 0);
            };
            for (int j = 0; j < rem[i - 1]; j++) {
                int x = v(2 * j + 1), y = v(2 * j);
                buf[j] = id(x, y);
            }
        }
        root = buf[0];
        assert(root == states || root < 0);
    }
    // Include all live proper prefixes. No need for a stopped state here.
    int step(int s, int bit) const {
        if (s < 0)
            return -1;
        int p = branch[s][bit];
        return p ? p : root;
    }
    int pre(int k) const {
        int mx = 0;
        for (int u = 0; u < (1 << k); ++u) {
            bool seen[259] = {};
            int n = 0;
            for (int q = 1; q <= states; q++) {
                int z = q;
                for (int i = k - 1; i >= 0; i--)
                    z = step(z, u >> i & 1);
                if (z > 0 && !seen[z])
                    seen[z] = true, n++;
            }
            mx = max(n, mx);
        }
        return mx;
    }
};
} // namespace cone

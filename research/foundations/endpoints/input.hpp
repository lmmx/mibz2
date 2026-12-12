#pragma once
#include "direct.hpp"

using namespace stacks;
namespace trial {
using Time = uint64_t;
inline Time now() {
    timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return Time(t.tv_sec) * 1000000000 + t.tv_nsec;
}
struct Meter {
    Time construction, setup, emit, description, delivery;
};
struct Raw {
    size_t count, mark, n;
    const uint16_t *a;
};
inline Graph initial(Raw z) {
    Graph g;
    g.V = 1;
    g.a.reserve(z.count + 3);
    g.X.reserve(z.count + 3);
    g.Y.reserve(z.count + 3);
    int x = 0, c = int(z.a[0] >> 8);
    array<int, 257> freq{};
    int first = -1, primary = -1;
    auto emit = [&](int c, int w) {
        if (w) {
            g.X.push_back(g.add(0, 0, w, c + 1));
            freq[c + 1]++;
            x += w;
        }
    };
    for (size_t i = 0; i < z.count;) {
        c = z.a[i] >> 8;
        int w = 0;
        do {
            w += z.a[i] & 255;
            i++;
        } while (i < z.count && z.a[i] >> 8 == c);
        if (x <= int(z.mark) && z.mark < x + w) {
            int u = int(z.mark) - x;
            emit(c, u);
            primary = g.X.size();
            first = c;
            g.X.push_back(g.add(0, ~0, 1, 0));
            freq[c + 1]++;
            x++;
            emit(c, w - u - 1);
        } else
            emit(c, w);
    }
    if (x != int(z.n) || primary < 0)
        abort();
    g.Y.resize(g.X.size());
    partial_sum(freq.begin(), freq.end(), freq.begin());
    int q = g.add(~0, 0, 1, first + 1);
    for (int j : g.X) {
        int i = (j == primary ? q : j);
        g.Y[freq[g.a[i].label - 1]++] = i;
    }
    return g;
}
} // namespace trial

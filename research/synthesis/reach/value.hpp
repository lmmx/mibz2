// d[i] is the largest sum of weights over any finite path from i,
// including the empty path. Saturate only the positive-total cycles.
#pragma once
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <limits>
#include <vector>
namespace reach {
using Number = std::int64_t;
using std::vector;
constexpr Number inf = std::numeric_limits<Number>::max();
// The caller bounds n times the largest absolute cost well below inf.
inline vector<Number> value(const vector<int>& next, const vector<int>& weight) {
    int n = int(next.size());
    assert(n == int(weight.size()));
    vector<int> in(n), removed;
    vector<Number> d(n);
    for (int v : next) {
        assert(0 <= v && v < n);
        ++in[v];
    }
    for (int i = 0; i < n; ++i) if (!in[i]) removed.push_back(i);
    for (unsigned p = 0; p < removed.size(); ++p) {
        int j = next[removed[p]];
        if (!--in[j]) removed.push_back(j);
    }
    auto recur = [&](int i) {
        Number y = d[next[i]];
        d[i] = y == inf ? inf : std::max<Number>(0, weight[i] + y);
    };
    for (int i = 0; i < n; ++i) if (in[i]) {
        Number s = 0, best = 0;
        int j = i;
        auto base = removed.size();
        do {
            assert(in[j] == 1);
            in[j] = 0;
            removed.push_back(j);
            s += weight[j];
            best = std::max(s, best);
            j = next[j];
        } while (j != i);
        d[i] = s > 0 ? inf : best;
        while (removed.size() > base + 1) {
            recur(removed.back());
            removed.pop_back();
        }
        removed.pop_back();
    }
    while (!removed.empty()) {
        recur(removed.back());
        removed.pop_back();
    }
    return d;
}
inline vector<Number> ends(int w, const vector<int>& len) {
    int n = int(len.size());
    vector<int> next(n), cost(n);
    for (int i = 0; i < n; ++i) {
        assert(0 < len[i] && len[i] <= len[(i+1)%n]+1);
        next[i] = (i + len[i]) % n;
        cost[i] = w - len[i];
    }
    return value(next, cost);
}
// Mark b means that the k-window beginning there can be spelled,
// but its chosen continuation does not also spell the next byte.
inline vector<Number> extra(int n, int w, int k, const vector<int>& marks) {
    int m = int(marks.size());
    assert(0 < k && k < w);
    vector<int> next(m), cost(m);
    int j = 0;
    for (int i = 0; i < m; ++i) {
        assert(i == 0 || marks[i-1] < marks[i]);
        assert(0 <= marks[i] && marks[i] < n);
        while (marks[j%m] + j/m*n < marks[i] + k) ++j;
        next[i] = j%m;
        cost[i] = w - (marks[j%m]+j/m*n-marks[i]);
    }
    return value(next, cost);
}
} // namespace reach

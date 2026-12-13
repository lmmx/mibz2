#pragma once
// Helpers for the small byte-alphabet tests.
#include <bits/stdc++.h>
using namespace std;
using Byte = uint8_t;
struct Run {
    int a, w;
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
namespace mono {
struct Arc {
    int x, y, w, label;
};
struct Order {
    vector<Arc> a;
    vector<int> X, Y;
    int n = 0;
    void verify() const {
        int s = 0, t = 0;
        assert(X.size() == a.size() && Y.size() == a.size());
        for (int j : X) {
            assert(s == a.at(j).x && a[j].w > 0);
            s += a[j].w;
        }
        for (int j : Y) {
            assert(t == a.at(j).y);
            t += a[j].w;
        }
        assert(s == n && t == n);
    }
    static Order initial(const vector<Run> &input) {
        Order o;
        array<int, 257> mass{}, pieces{};
        for (auto [a, w] : input) {
            mass[a + 1] += w;
            pieces[a + 1]++;
        }
        for (int a = 1; a <= 256; a++) {
            mass[a] += mass[a - 1];
            pieces[a] += pieces[a - 1];
        }
        o.Y.resize(input.size());
        for (auto [c, w] : input) {
            int id = o.a.size();
            o.a.push_back({o.n, mass[c], w, c + 1});
            o.X.push_back(id);
            o.Y[pieces[c]++] = id;
            mass[c] += w;
            o.n += w;
        }
        return o;
    }
};
} // namespace mono

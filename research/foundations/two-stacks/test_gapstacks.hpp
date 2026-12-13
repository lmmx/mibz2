#pragma once
#include "stacks.hpp"
namespace dense {
using namespace stacks;
using Item = array<int, 3>;
long long stages = 0, rows = 0, components = 0, cyc = 0, bad = 0;
struct Chart {
    vector<Item> now, after;
    int charge = 0, count = 0;
    Chart(const Graph &g, const Round *r = nullptr) {
        int n = g.a.size(), N = 0;
        vector<int> w(n);
        for (int i = 0; i < n; i++) {
            w[i] = N;
            N += g.a[i].w;
        }
        vector<int> child(N, -1), parent(N, -1), own(N), next, prev;
        vector<char> seeds(N, 0), seen(N, 0);
        for (int i = 0; i < n; i++) {
            for (int t = w[i]; t < w[i] + g.a[i].w; t++)
                own[t] = i;
        }
        for (int i : g.X)
            for (int t = 0; t < g.a[i].w; t++)
                next.push_back(w[i] + t);
        for (int i : g.Y)
            for (int t = 0; t < g.a[i].w; t++)
                prev.push_back(w[i] + t);
        vector<char> forward(N), backward(N);
        for (int k = 0; k < int(next.size()); k++) {
            int from = prev[k], to = next[k], i = own[from], j = own[to];
            if (w[i] + g.a[i].w - from <= w[j] + g.a[j].w - to)
                forward[from] = true;
            else
                backward[to] = true;
            if (k && i == own[prev[k - 1]] && j == own[next[k - 1]]) {
                assert(prev[k - 1] + 1 == from && next[k - 1] + 1 == to);
                child[from] = to;
                parent[to] = from;
            }
        }
        for (int i = 0; i < n; i++)
            for (int t = 0; t < g.a[i].w; t++) {
                int p = w[i] + t;
                seeds[p] = forward[p] && backward[p];
                if (r)
                    assert(bool(seeds[p]) == (t + r->stop[i].seed >= g.a[i].w));
            }
        auto walk = [&](int j, bool loop) {
            int q = j, l = 0, k = 0, h = 0, end = j;
            do {
                assert(q >= 0 && !seen[q]);
                seen[q] = 1;
                bool selected = seeds[q] && seeds[q - 1];
                if (selected) {
                    assert(!h && parent[q] >= 0 && child[q] >= 0);
                    k++;
                }
                h = selected;
                l++;
                end = q;
                q = child[q];
            } while (q >= 0 && q != j);
            assert((q == j) == loop);
            if (loop) {
                now.push_back({l, -1, -1});
                if (k)
                    after.push_back({k, -1, -1});
                if (r)
                    cyc++;
            } else {
                int a = g.a[own[j]].u >= 0, b = g.a[own[end]].v >= 0;
                now.push_back({l, a, b});
                if (k)
                    after.push_back({k + 1 - a - b, a, b});
                if (k && a + b == 2 && k == 1)
                    after.pop_back();
                if (a + b) {
                    charge += (a + b) * int(bit_width(unsigned(l)));
                    count += a + b;
                    assert(!k || k + 1 - a - b <= (l - 1) / 2);
                    if (r)
                        bad++;
                }
            }
            if (r) {
                rows += l;
                components++;
            }
        };
        for (int u = 0; u < N; u++)
            if (w[own[u]] != u && parent[u] < 0)
                walk(u, false);
        for (int u = 0; u < N; u++)
            if (w[own[u]] != u && !seen[u])
                walk(u, true);
        sort(now.begin(), now.end());
        sort(after.begin(), after.end());
    }
};
inline void check(Graph g) {
    Book k;
    Stats s;
    vector<Report> answer;
    int budget = 0, used = 0;
    vector<Item> expect;
    for (int t = 0; g.V; t++) {
        Round r(g, k, s, answer);
        Chart a(g, &r);
        if (t)
            assert(a.now == expect);
        else
            budget = a.charge;
        assert(a.count == r.bad);
        used += r.bad;
        assert(used <= budget);
        expect = move(a.after);
        g = r.next();
        stages++;
    }
    assert(expect.empty());
}
} // namespace dense

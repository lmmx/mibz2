#pragma once
#include "phase.hpp"
namespace groups {
using namespace phase;
using Five = array<int, 5>;
inline constexpr Five unit{0, 1, 2, 3, 4};
inline int id(const Five &v) {
    int x = 0;
    for (int y : v)
        x = x * 5 + y;
    return x;
}
inline Five mul(Five a, const Five &b) {
    for (int &j : a)
        j = b[j];
    return a;
}
struct Group {
    vector<Five> generators;
    vector<Five> members{unit};
    bitset<3125> has;
    Group() { has.set(id(unit)); }
    void add(const Five &v) {
        if (has[id(v)])
            return;
        generators.push_back(v);
        for (size_t i = 0; i < members.size(); i++)
            for (auto &g : generators) {
                auto w = mul(members[i], g);
                if (!has[id(w)]) {
                    has.set(id(w));
                    members.push_back(w);
                }
            }
    }
    int size() const { return members.size(); }
};
struct Machine {
    int w;
    V delta;
    V prefix;
    explicit Machine(const Table &t, bool digits = false) : w(t.width), delta(2 << w) {
        assert(t.complete());
        for (int j = 0; j < int(t.codes.size()); j++) {
            int p = (1 << t.lengths[j]) + t.codes[j];
            assert(!delta[p]);
            delta[p] = (j >= 2 || digits) && j + 1 < int(t.codes.size()) ? 1 : 0;
            while ((p >>= 1)) {
                if (!delta[p])
                    prefix.push_back(p);
                delta[p] = p;
            }
        }
        assert(prefix.size() + 1 == t.codes.size());
        sort(prefix.begin(), prefix.end());
    }
    int go(int q, int bit) const { return delta.at(q * 2 + bit); }
    template <class Fn> void enumerate(Fn fn) const {
        // After w steps, all states are proper prefixes that are suffixes
        // of the bits just read. Enumerate five, given their longest.
        for (int q : prefix) {
            int m = bit_width(unsigned(q)) - 1;
            if (m < 4)
                continue;
            V v;
            for (int j = 0; j < m; j++) {
                int x = (1 << j) + (q & ((1 << j) - 1));
                if (delta[x] == x)
                    v.push_back(x);
            }
            int n = v.size();
            for (int a = 0; a + 3 < n; a++)
                for (int b = a + 1; b + 2 < n; b++)
                    for (int c = b + 1; c + 1 < n; c++)
                        for (int d = c + 1; d < n; d++)
                            fn(Five{v[a], v[b], v[c], v[d], q});
        }
    }
};
struct Arc {
    int other = -1;
    Five pi{};
};
struct Vertex {
    array<Arc, 2> go;
    vector<pair<int, int>> back;
    int component = -1;
    int step = -1;
    Five states{};
};
struct Census {
    I vertices = 0, arcs = 0, recurrent = 0, classes = 0, successful = 0, hard = 0,
      hardclasses = 0;
    int order = 0, largest = 0;
};
struct Graph {
    const Machine &m;
    vector<Vertex> g;
    vector<V> components;
    Census tally;
    explicit Graph(const Machine &m) : m(m) {
        map<Five, int> name;
        m.enumerate([&](Five v) {
            int i = g.size();
            auto ok = name.emplace(v, i);
            assert(ok.second);
            g.emplace_back();
            g[i].states = v;
        });
        int n = g.size();
        tally.vertices = n;
        for (int i = 0; i < n; i++)
            for (int b : {0, 1}) {
                Five t = g[i].states;
                for (int &q : t)
                    q = m.go(q, b);
                Five s = t;
                sort(s.begin(), s.end());
                if (!s[0] || adjacent_find(s.begin(), s.end()) != s.end())
                    continue;
                int j = name.at(s);
                for (int &u : t)
                    u = find(s.begin(), s.end(), u) - s.begin();
                g[i].go[b] = {j, t};
                g[j].back.emplace_back(i, b);
                tally.arcs++;
            }
        V order, stack;
        for (int i = 0; i < n; i++)
            if (g[i].step < 0) {
                stack.push_back(i);
                g[i].step = 0;
                while (!stack.empty()) {
                    int v = stack.back();
                    if (g[v].step < 2) {
                        int j = g[v].go[g[v].step++].other;
                        if (j >= 0 && g[j].step < 0) {
                            g[j].step = 0;
                            stack.push_back(j);
                        }
                    } else {
                        order.push_back(v);
                        stack.pop_back();
                    }
                }
            }
        reverse(order.begin(), order.end());
        for (int i : order)
            if (g[i].component == -1) {
                int c = components.size();
                V v{i};
                g[i].component = c;
                for (size_t k = 0; k < v.size(); k++)
                    for (auto [j, b] : g[v[k]].back)
                        if (g[j].component == -1) {
                            v.push_back(j);
                            g[j].component = c;
                        }
                if (v.size() > 1 || g[i].go[0].other == i || g[i].go[1].other == i) {
                    auto it = find_if(v.begin(), v.end(),
                                      [&](int j) { return g[j].states.front() == 1; });
                    assert(it != v.end());
                    iter_swap(it, v.begin());
                    components.push_back(move(v));
                } else
                    g[i].component = -2;
            }
        tally.classes = components.size();
    }
    struct Ways {
        int from = -1, eto = -1, to = -1, efrom = -1;
        Five p = unit, q = unit;
        int up = 0, down = 0;
    };
    vector<Ways> path;
    struct Loop {
        int i, b, j, len;
        Five effect;
    };
    string word(const Loop &l) const {
        string a;
        for (int x = l.i; path[x].from != x; x = path[x].from)
            a += char('0' + path[x].efrom);
        reverse(a.begin(), a.end());
        a += char('0' + l.b);
        for (int x = l.j; path[x].to != x; x = path[x].to)
            a += char('0' + path[x].eto);
        assert(a.size() == unsigned(l.len));
        return a;
    }
    template <class Fn> void compute(Fn fn) {
        path.resize(g.size());
        for (int c = 0; c < int(components.size()); c++) {
            auto &v = components[c];
            int n = v.size();
            tally.largest = max(tally.largest, n);
            tally.recurrent += n;
            int a = v.front();
            V todo{a};
            path[a].from = path[a].to = a;
            for (int k = 0; k < n; k++) {
                int i = todo.at(k);
                for (int b : {0, 1}) {
                    auto [j, p] = g[i].go[b];
                    if (j < 0 || g[j].component != c || path[j].from >= 0)
                        continue;
                    path[j].p = mul(path[i].p, p);
                    path[j].from = i;
                    path[j].efrom = b;
                    path[j].up = path[i].up + 1;
                    todo.push_back(j);
                }
            }
            todo.assign(1, a);
            for (int k = 0; k < n; k++) {
                int i = todo.at(k);
                for (auto [j, b] : g[i].back) {
                    if (g[j].component != c || path[j].to >= 0)
                        continue;
                    path[j].q = mul(g[j].go[b].pi, path[i].q);
                    path[j].to = i;
                    path[j].eto = b;
                    path[j].down = path[i].down + 1;
                    todo.push_back(j);
                }
            }
            Group h;
            vector<Loop> loops;
            for (int i : v)
                for (int b : {0, 1}) {
                    auto [j, p] = g[i].go[b];
                    if (j < 0 || g[j].component != c)
                        continue;
                    auto t = mul(mul(path[i].p, p), path[j].q);
                    h.add(t);
                    loops.push_back({i, b, j, path[i].up + path[j].down + 1, t});
                }
            tally.order = max(tally.order, h.size());
            if (h.size() > 1)
                tally.successful += n;
            if (h.size() >= 60) {
                tally.hard += n;
                tally.hardclasses++;
                fn(g[a].states, h, loops, *this);
            }
        }
    }
};
} // namespace groups

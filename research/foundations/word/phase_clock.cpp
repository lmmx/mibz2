// Ordinary-only bit schedules. Price a selector step at each word completion.
#include "phase_groups.hpp"
using namespace groups;
struct Step {
    int next = -1;
    Five action{}, cost{};
};
struct Lift {
    int vertex;
    Five action{}, cost{};
};
int perm_id(Five p) {
    static const auto labels = []() {
        array<int, 3125> label;
        label.fill(-1);
        Five q = unit;
        int k = 0;
        do {
            label[id(q)] = k++;
        } while (next_permutation(q.begin(), q.end()));
        assert(k == 120);
        return label;
    }();
    int pos = labels[id(p)];
    assert(pos >= 0);
    return pos;
}
void update(int &g, Five c, Five other = {}) {
    for (int i = 1; i < 5; ++i)
        g = gcd(g, (c[i] - other[i]) - (c[0] - other[0]));
}
struct Test {
    int reps = 0, edges = 0, all = 0, rel = 0, size = 0;
    explicit Test(const vector<array<Step, 2>> &arc, int start, int order) {
        vector<Lift> open;
        V tag(arc.size() * 120, -1);
        open.reserve(arc.size() * order);
        tag[start * 120] = 0;
        open.push_back({start, unit, {}});
        for (size_t k = 0; k < open.size(); k++) {
            const auto &u = open[k];
            if (u.vertex == start) {
                size++;
                update(all, u.cost);
            }
            for (auto &s : arc[u.vertex]) {
                if (s.next < 0)
                    continue;
                edges++;
                Lift v{s.next};
                for (int i = 0; i < 5; i++) {
                    v.action[i] = s.action[u.action[i]];
                    v.cost[i] = u.cost[i] + s.cost[u.action[i]];
                }
                int &j = tag[v.vertex * 120 + perm_id(v.action)];
                if (j < 0) {
                    j = open.size();
                    open.push_back(v);
                } else
                    update(rel, v.cost, open[j].cost);
            }
        }
        assert(size == order && open.size() == arc.size() * order);
        reps = open.size();
        all = gcd(all, rel);
    }
};
string show(const auto &a) {
    string r;
    for (int v : a) {
        if (!r.empty())
            r += ':';
        r += to_string(v);
    }
    return r;
}
struct Report {
    int blocks = 0, tables = 0, some = 0, atsome = 0, all = 0, weighted = 0;
    int vertices = 0, balanced = 0, roots = 0, yesroot = 0;
    I lift = 0, arcs = 0;
    map<pair<int, int>, array<int, 2>> freq;
    void add(int b, int t, int count, const Table &table) {
        Machine m(table);
        Graph g(m);
        int with = 0, hit = 0;
        g.compute([&](Five a, const Group &h, auto &, const Graph &g) {
            int v = -1;
            for (int i = 0; i < int(g.g.size()); ++i)
                if (g.g[i].states == a) {
                    v = i;
                    break;
                }
            assert(v >= 0);
            auto &names = g.components[g.g[v].component];
            int n = names.size();
            V key(g.g.size(), -1);
            for (int i = 0; i < n; i++)
                key[names[i]] = i;
            vector<array<Step, 2>> arc(n);
            for (int i = 0; i < n; i++)
                for (int bit : {0, 1}) {
                    auto [j, p] = g.g[names[i]].go[bit];
                    if (j < 0 || key[j] < 0)
                        continue;
                    Step s{key[j], p};
                    for (int k = 0; k < 5; k++)
                        s.cost[k] = g.g[j].states[p[k]] == 1;
                    arc[i][bit] = s;
                }
            int prev = -1;
            for (int i = 0; i < n; i++) {
                auto f = g.g[names[i]].states;
                Test r(arc, i, h.size());
                if (prev >= 0)
                    assert(prev == r.rel);
                prev = r.rel;
                bool good = r.rel == r.all;
                vertices++;
                balanced += good;
                roots += f[0] == 1;
                yesroot += f[0] == 1 && good;
                lift += r.reps;
                arcs += r.edges;
                with += f[0] == 1;
                hit += f[0] == 1 && good;
                auto &u = freq[{r.all, r.rel}];
                u[0]++;
                u[1] += f[0] == 1;
                cout << b << ',' << t << ',' << count << ',' << n << ',' << h.size() << ',' << i
                     << ',' << show(f) << ',' << r.all << ',' << r.rel << ','
                     << (i ? "" : show(table.lengths)) << "\n";
            }
        });
        if (with) {
            tables++;
            some += hit > 0;
            atsome += count * (hit > 0);
            all += hit == with;
            weighted += count;
        }
    }
    void summary() {
        cerr << "blocks " << blocks << " tables " << tables << " some " << some << " all "
             << all << " symbols " << weighted << " at_some " << atsome << '\n'
             << "vertices " << vertices << " balanced " << balanced << " roots " << roots
             << " good_roots " << yesroot << " lifted " << lift << " arcs " << arcs << '\n';
        for (auto [k, a] : freq)
            cerr << "g " << k.first << " d " << k.second << " vertices " << a[0]
                 << " with_root " << a[1] << '\n';
    }
};
int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    Report r;
    cout << "block,table,symbols,size,order,index,source,g,d,lengths\n";
    visit(argv[1], cin, [&](const Header &h) {
        V a(h.t.size());
        for (int i = 0; i < h.size(); i++)
            a[h.sel[i / 50]]++;
        for (int t = 0; t < int(a.size()); t++)
            if (!h.t[t].lut.empty())
                r.add(h.index, t, a[t], h.t[t]);
        r.blocks++;
    });
    r.summary();
}

#include "phase_groups.hpp"
using namespace groups;
struct Pair {
    int cost = INT_MAX;
    Five source{};
    string x, y;
};
bool cycle(Five x) {
    int i = 0;
    for (int d = 1; d <= 5; d++) {
        i = x[i];
        if (!i)
            return d == 5;
    }
    abort();
}
bool independent(Five a, Five b) {
    Five s = unit;
    for (int d = 0; d < 5; d++) {
        if (s == b)
            return false;
        s = mul(s, a);
    }
    return true;
}
void improve(Pair &answer, Five src, const Group &h, const vector<Graph::Loop> &loops,
             const Graph &g) {
    map<Five, string> gen;
    for (auto &l : loops) {
        auto &z = gen[l.effect];
        if (z.empty() || z.size() > unsigned(l.len))
            z = g.word(l);
    }
    array<string, 3125> word;
    map<Five, int> d;
    using State = pair<int, Five>;
    priority_queue<State, vector<State>, greater<State>> pq;
    d[unit] = 0;
    pq.emplace(0, unit);
    vector<Five> five;
    while (!pq.empty()) {
        auto [r, p] = pq.top();
        pq.pop();
        if (d[p] < r)
            continue;
        if (cycle(p))
            five.push_back(p);
        for (auto &[q, u] : gen) {
            auto v = mul(p, q);
            int t = r + u.size();
            if (d.count(v) && d.at(v) <= t)
                continue;
            d[v] = t;
            pq.emplace(t, v);
            word[id(v)] = word[id(p)] + u;
        }
    }
    assert(d.size() == unsigned(h.size()) && five.size() == 24);
    Five x = five.front();
    for (auto y : five)
        if (independent(x, y)) {
            if (d[x] + d[y] < answer.cost)
                answer = {d[x] + d[y], src, word[id(x)], word[id(y)]};
            break;
        }
}
pair<Five, Five> replay(const Machine &m, Five q, const string &w) {
    Five base = q, c{};
    for (char b : w) {
        for (int i = 0; i < 5; i++) {
            q[i] = m.go(q[i], b - '0');
            assert(q[i]);
            c[i] += q[i] == 1;
        }
    }
    for (int &z : q) {
        z = find(base.begin(), base.end(), z) - base.begin();
        assert(z < 5);
    }
    assert(cycle(q));
    return {q, c};
}
string as_string(Five x) {
    string v;
    for (int i : x) {
        if (!v.empty())
            v += ':';
        v += to_string(i);
    }
    return v;
}
int main(int argc, char **argv) {
    if (argc < 2 || argc > 3)
        return 1;
    bool digits = argc == 3;
    I tables = 0, hard = 0, words = 0, strong = 0, visits = 0, maxfull = 0;
    cout << "block,table,symbols,width,states,sets,arcs,recurrent,scc,largest,nontrivial,big_"
            "scc,big_sets,order,cost,source,x,y,xperm,yperm,xcounts,ycounts\n";
    visit(argv[1], cin, [&](const Header &h) {
        V a(h.t.size());
        for (int i = 0; i < h.size(); i++)
            a[h.sel[i / 50]]++;
        for (int t = 0; t < int(a.size()); t++)
            if (!h.t[t].lut.empty()) {
                Machine m(h.t[t], digits);
                Graph g(m);
                Pair u;
                g.compute([&](Five q, const Group &group, const vector<Graph::Loop> &v,
                              const Graph &g) { improve(u, q, group, v, g); });
                auto &v = g.tally;
                tables++;
                hard += v.hard > 0;
                words += a[t];
                strong += a[t] * (v.hard > 0);
                visits += v.vertices;
                maxfull = max(maxfull, v.vertices);
                cout << h.index << "," << t << "," << a[t] << "," << m.w << ","
                     << m.prefix.size() << "," << v.vertices << "," << v.arcs << ","
                     << v.recurrent << "," << v.classes << "," << v.largest << ","
                     << v.successful << "," << v.hardclasses << "," << v.hard << "," << v.order;
                if (v.hard) {
                    auto [p, x] = replay(m, u.source, u.x);
                    auto [q, y] = replay(m, u.source, u.y);
                    assert(u.source[0] == 1 && independent(p, q) &&
                           u.cost == int(u.x.size() + u.y.size()));
                    Group g;
                    g.add(p);
                    g.add(q);
                    assert(g.size() == 60);
                    cout << "," << u.cost << "," << as_string(u.source) << "," << u.x << ","
                         << u.y << "," << as_string(p) << "," << as_string(q) << ","
                         << as_string(x) << "," << as_string(y) << "\n";
                } else
                    cout << ",,,,,,,,\n";
            }
    });
    cerr << "allow_digits " << digits << " tables " << tables << " large_group " << hard
         << " symbols " << words << " at_large " << strong << " states " << visits << " max "
         << maxfull << endl;
}

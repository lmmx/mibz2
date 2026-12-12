#include "phase_groups.hpp"
using namespace groups;
constexpr int steps[] = {1,  2,  4,  6,  8,   10,  12,  14,  16,  20,  24,  32,   40,  48,
                         56, 64, 80, 96, 128, 160, 192, 256, 384, 512, 768, 1024, 2048};
struct Profile {
    I sum = 0;
    array<I, size(steps)> count{};
    array<I, 5> maximum{}; // length, block, table, first bit, end exclusive
    void add(int length, int b, int t, int end) {
        sum += length;
        if (length > maximum[0])
            maximum = {length, b, t, end - length, end};
        for (size_t i = 0; i < size(steps) && steps[i] <= length; i++)
            count[i]++;
    }
};
Profile eligible, live[4], possible[2], actual[2];
I blocks = 0, intervals = 0, ticks = 0, replays = 0;
struct Tracker {
    vector<Five> states;
    vector<array<int, 2>> edge;
    struct Score {
        int any, truth;
    };
    vector<Score> now, temp;
    int which;
    void add(const Table &t, bool digit) {
        which = digit;
        Machine m(t, digit);
        Graph g(m);
        V names;
        g.compute([&](Five src, auto &, auto &, const Graph &g) {
            int at = -1;
            for (int i = 0; i < int(g.g.size()); i++)
                if (g.g[i].states == src) {
                    at = i;
                    break;
                }
            assert(at >= 0);
            for (int i : g.components[g.g[at].component])
                names.push_back(i);
        });
        V id(g.g.size(), -1);
        for (int i : names) {
            id[i] = states.size();
            states.push_back(g.g[i].states);
        }
        for (int i : names) {
            array<int, 2> e;
            for (int b : {0, 1}) {
                int j = g.g[i].go[b].other;
                e[b] = (j >= 0 && g.g[i].component == g.g[j].component) ? id[j] : -1;
            }
            edge.push_back(e);
        }
    }
    void start() {
        now.assign(states.size(), {0, 0});
        temp.resize(now.size());
        for (size_t i = 0; i < states.size(); i++)
            if (states[i][0] != 1)
                now[i].truth = -1;
    }
    int advance(int bit, int state, int b, int t, int end) {
        if (now.empty())
            return 0;
        int ma = 0, mt = 0;
        for (size_t i = 0; i < now.size(); i++)
            temp[i] = {
                0, find(states[i].begin(), states[i].end(), state) != states[i].end() ? 0 : -1};
        for (size_t i = 0; i < now.size(); i++) {
            int j = edge[i][bit];
            if (j < 0)
                continue;
            auto &x = temp[j];
            ma = max(ma, x.any = max(x.any, now[i].any + 1));
            if (now[i].truth >= 0) {
                assert(x.truth >= 0);
                mt = max(mt, x.truth = max(x.truth, now[i].truth + 1));
            }
        }
        swap(now, temp);
        possible[which].add(ma, b, t, end);
        actual[which].add(mt, b, t, end);
        assert(mt <= ma);
        return ma;
    }
};
struct Ages {
    Machine m;
    V parent, last, terminal[2], h, next;
    Tracker track[2];
    explicit Ages(const Table &t) : m(t, true) {
        for (int i : {0, 1})
            track[i].add(t, i);
        auto &v = m.prefix;
        for (int i = 0; i < int(v.size()); i++) {
            int p = v[i];
            int j = lower_bound(v.begin(), v.end(), p >> 1) - v.begin();
            if (i)
                assert(j < i && v[j] == p / 2);
            parent.push_back(j);
            last.push_back(p & 1);
            for (int b : {0, 1})
                if (m.go(p, b) == 1)
                    terminal[b].push_back(i);
        }
        next.resize(v.size());
    }
    array<int, 5> top(int bit) {
        int z = -1;
        for (int j : terminal[bit])
            z = max(z, h[j]);
        next[0] = z + 1;
        for (size_t i = 1; i < h.size(); i++)
            next[i] = last[i] == bit ? h[parent[i]] + 1 : 0;
        swap(h, next);
        array<int, 5> v{};
        for (int u : h) {
            if (u <= v[4])
                continue;
            for (int &r : v)
                if (u > r)
                    swap(u, r);
        }
        return v;
    }
    // Direct comparison for a sample of suffixes, independently trying each initial state.
    void replay(const Header &h, int start, int end, const array<int, 5> &v) {
        for (int w : {2, 8, 16, 32, 64, 128})
            if (end - start >= w) {
                set<int> s;
                for (int p : m.prefix) {
                    int q = p;
                    for (int j = end - w; j < end && q; j++)
                        q = m.go(q, h.data.peek(j, 1));
                    if (q)
                        s.insert(q);
                }
                assert(min<int>(s.size(), 5) ==
                       count_if(v.begin(), v.end(), [&](int i) { return i >= w; }));
                replays++;
            }
    }
    void span(const Header &x, int t, int start, int end) {
        h.assign(m.prefix.size(), 0);
        for (auto &j : track)
            j.start();
        int state = 1;
        intervals++;
        ticks += end - start;
        for (int i = start; i < end; i++) {
            int bit = x.data.peek(i, 1);
            state = m.go(state, bit);
            assert(state);
            auto v = top(bit);
            assert(v[0] == i + 1 - start);
            if (i % 31417 == 193)
                replay(x, start, i + 1, v);
            eligible.add(v[0], x.index, t, i + 1);
            for (int j = 1; j < 5; j++)
                live[j - 1].add(v[j], x.index, t, i + 1);
            for (auto &j : track) {
                int k = j.advance(bit, state, x.index, t, i + 1);
                assert(k <= v[4]);
            }
        }
        assert(state == 1);
    }
};
void print() {
    cout << "blocks " << blocks << " stretches " << intervals << " bits " << ticks
         << " independent_replays " << replays << "\n";
    cout << "length windows at_least_2 3 4 5 ordinary ordinary_with_truth with_digits "
            "with_truth\n";
    for (int i = 0; i < int(size(steps)); i++) {
        cout << steps[i] << " " << eligible.count[i];
        for (auto &j : live)
            cout << " " << j.count[i];
        for (int j : {0, 1})
            cout << " " << possible[j].count[i] << " " << actual[j].count[i];
        cout << "\n";
    }
    cout << "totals_all_lengths count maximum block table start end\n";
    auto report = [&](const Profile &q, string name) {
        cout << name << " " << q.sum;
        for (I x : q.maximum)
            cout << " " << x;
        cout << "\n";
    };
    report(eligible, "any");
    for (int j = 0; j < 4; j++)
        report(live[j], to_string(j + 2));
    report(possible[0], "ordinary");
    report(actual[0], "ordinary_truth");
    report(possible[1], "digits");
    report(actual[1], "digits_truth");
}
int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    visit(argv[1], cin, [](const Header &h) {
        vector<optional<Ages>> t(h.t.size());
        for (int i = 0; i < h.size() - 1;) {
            int a = h.sel[i / 50], j = i + 1;
            while (j < h.size() - 1 && h.sel[j / 50] == a)
                ++j;
            if (!t[a])
                t[a].emplace(h.t[a]);
            t[a]->span(h, a, h.position[i], h.position[j]);
            i = j;
        }
        blocks++;
    });
    print();
}

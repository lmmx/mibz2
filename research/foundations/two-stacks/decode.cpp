#include "stack_read.hpp"
using namespace stacks;
struct Source {
    Graph g;
    vector<int> terminal;
    int mark = -1;
    Source(const Block &b, int t) {
        array<vector<int>, 256> list;
        vector<int> rank;
        g.V = 1;
        int x = 0;
        auto add = [&](int a, int w, bool cut) {
            if (!w)
                return;
            if (cut) {
                int off = rank.size();
                if (x <= b.p && b.p < x + w)
                    mark = off + b.p - x;
                list[a].push_back(~off);
                rank.push_back(-w);
                rank.resize(off + w);
                if (!g.X.empty() && g.a[g.X.back()].v < 0)
                    g.a[g.X.back()].w += w;
                else
                    g.X.push_back(g.add(0, ~off, w, 0));
            } else {
                int id = g.add(0, 0, w, a + 1);
                list[a].push_back(id);
                g.X.push_back(id);
            }
            x += w;
        };
        for (auto [a, w] : b.runs) {
            if (w > t && x <= b.p && b.p < x + w) {
                int l = b.p - x;
                add(a, l, false);
                add(a, 1, true);
                add(a, w - 1 - l, false);
            } else
                add(a, w, w <= t);
        }
        assert(x == b.n && mark >= 0);
        for (int c = 0; c < 256; c++) {
            bool tail = false;
            for (int j : list[c]) {
                if (j >= 0) {
                    g.Y.push_back(j);
                    tail = false;
                } else {
                    int x = ~j, w = -rank[x], y = terminal.size();
                    if (tail)
                        g.a[g.Y.back()].w += w;
                    else
                        g.Y.push_back(g.add(~y, 0, w, c + 1));
                    tail = true;
                    for (int i = 0; i < w; i++) {
                        terminal.push_back(x + i);
                        rank[x + i] = y + i;
                    }
                }
            }
        }
        assert(rank.size() == terminal.size() && g.verify() == b.n);
        terminal = move(rank);
    }
};
int main(int argc, char **argv) {
    int t = argc > 1 ? atoi(argv[1]) : 0;
    assert(t >= 0);
    ios::sync_with_stdio(false);
    Block b;
    cerr << "block,n,m,start,levels,wires,contacts,legs,rules,reports,volume,steps,writes,"
            "calls\n";
    while (b.read(cin)) {
        Source u(b, t);
        int init = u.g.a.size(), m = u.terminal.size();
        Solver p(move(u.g));
        Reader<8> read(p.book);
        vector<pair<int, int>> step(m);
        for (auto [y, x, w, label] : p.output)
            for (int i = 0; i < w; i++) {
                assert(!step[y + i].second);
                step[y + i] = {x + i, label};
            }
        vector<Byte> s(b.n);
        int j = u.mark, k = 0;
        do {
            auto [x, id] = step.at(u.terminal[j]);
            assert(id && k + p.book.length(id) <= b.n);
            read.visit(id, s.data() + k);
            k += p.book.length(id);
            j = x;
        } while (j != u.mark);
        assert(k > 0);
        reverse(s.begin(), s.begin() + k);
        for (int i = k; i < b.n; i++)
            s[i] = s[i - k];
        assert(s == oracle(b.last(), b.p));
        auto plain = finish(s);
        cout.write((char *)plain.data(), plain.size());
        auto z = p.s;
        cerr << b.id << ',' << b.n << ',' << m << ',' << init << ',' << z.levels << ','
             << z.wires << ',' << z.contacts << ',' << z.legs << ',' << p.book.r.size() - 257
             << ',' << p.output.size() << ',' << z.volume << ',' << read.steps << ','
             << read.writes << ',' << read.calls << '\n';
    }
}

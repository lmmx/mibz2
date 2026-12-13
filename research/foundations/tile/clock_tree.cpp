#include "clock_tree.hpp"
using namespace cone;
struct Stats {
    I books = 0, syms = 0, mis = 0, bits = 0, total = 0, waste = 0, slots = 0, longest = 0,
      raw = 0, stalled = 0;
    void put(int d, int b, int k) {
        cout << d << ' ' << b << ' ' << k << ' ' << books << ' ' << syms << ' ' << mis << ' '
             << bits << ' ' << total << ' ' << waste << ' ' << slots << ' ' << longest << ' '
             << raw << ' ' << stalled << '\n';
    }
};
int main(int argc, char **argv) {
    assert(argc == 2);
    Stats s[2][2][6];
    I cnt[21][2] = {}, dist[2][6][21] = {}, variants = 0, subsets = 0, body = 0, tail = 0,
      blocks = 0, nomore = 0, selector = 0;
    visit(argv[1], cin, [&](const Header &h) {
        blocks++;
        nomore += int(h.sel.size()) * 50 - h.size() >= 50;
        int last = (h.size() - 1) / 50 * 50;
        tail += h.size() - last;
        body += last;
        selector += h.sel.size();
        for (int a = 0; a < (int)h.t.size(); a++)
            if (!h.t[a].lut.empty()) {
                auto &t = h.t[a];
                auto &l = t.lengths;
                variants++;
                int end = l.back(), u = t.codes.back();
                cnt[end][u + 1 == (1 << end)]++;
                for (int e : {0, 1}) {
                    Tree all(l, 20, e);
                    // Exhaust every leaf against this independent tree.
                    for (int j = 0; j < (int)l.size(); j++) {
                        int q = all.root;
                        for (int i = l[j] - 1; i >= 0; i--) {
                            q = all.branch[q][(t.codes[j] >> i) & 1];
                            if (i)
                                assert(q > 0);
                        }
                        assert(q == -(e && j == h.eob));
                    }
                    for (int k = 0; k <= 5; ++k) {
                        int d = t.width;
                        while (d >= 1 && Tree(l, d, e).pre(k) > 16)
                            --d;
                        assert(d);
                        int q = Tree(l, d, e).pre(k);
                        subsets += q;
                        for (int w : {0, 1}) {
                            int R = 7 << (w ? 4 : 3);
                            auto &c = s[e][w][k];
                            c.books++;
                            if (d == t.width)
                                c.longest++;
                            int n = e ? h.size() : last;
                            for (int j = 0; j < n;) {
                                int g = h.sel[j / 50], p = j;
                                while (j < n && h.sel[j / 50] == g)
                                    j = min(n, j + 50);
                                if (g != a)
                                    continue;
                                int start = h.position[p], stop = h.position[j], prev = start;
                                c.total += stop - start;
                                c.syms += j - p;
                                if (!w)
                                    dist[e][k][d] += j - p;
                                if (d == t.width)
                                    c.raw += j - p;
                                // raw complete matches for EOB anywhere, starts inside actual
                                // stretch.
                                if (!e && k == 0 && !w)
                                    for (int i = start; i < stop; i++)
                                        c.stalled += (int)h.data.peek(i, end) == u;
                                for (int i = p; i < j; i++) {
                                    int sym = h.symbol[i];
                                    if (l[sym] <= d && !(e && sym == h.eob))
                                        continue;
                                    int z = h.position[i], f = z + l[sym];
                                    c.mis++;
                                    c.bits += f - z;
                                    // round restart to last group of R bits previous to failed
                                    // code.
                                    c.waste += (z - prev) % R;
                                    c.slots += (z - prev) / R + 1;
                                    prev = f;
                                }
                                c.slots += (stop - prev + R - 1) / R;
                            }
                        }
                    }
                }
            }
    });
    cout << "blocks " << blocks << " unused " << nomore << " selectors " << selector
         << " books " << variants << " checks " << subsets << " body " << body << " tail "
         << tail << '\n';
    cout << "EOB length then nonmax max books\n";
    for (int i = 1; i <= 20; i++)
        if (cnt[i][0] + cnt[i][1])
            cout << i << ' ' << cnt[i][0] << ' ' << cnt[i][1] << '\n';
    cout << "stop group prior books syms mis misbits bits rechecked uppergroups fullbooks "
            "fullsyms rawmatches\n";
    for (int e : {0, 1})
        for (int w : {0, 1})
            for (int k = 0; k <= 5; k++)
                s[e][w][k].put(e, 56 << w, k);
    for (int e : {0, 1})
        for (int k = 0; k <= 5; k++) {
            cout << "depth " << e << ' ' << k;
            for (int i = 1; i <= 20; i++)
                if (dist[e][k][i])
                    cout << "  " << i << '=' << dist[e][k][i];
            cout << '\n';
        }
}

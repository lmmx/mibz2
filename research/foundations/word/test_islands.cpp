#include "phase_islands.hpp"
using namespace islands;
Stats st;
struct Survey {
    I total = 0, invalid = 0, found = 0, raw = 0, weight = 0, change = 0, skip = 0;
};
constexpr int lengths[] = {20, 25, 50, 100, 200, 500};
Survey C[size(lengths)];
I true_runs = 0, covered = 0, guarded = 0;
void tally(const Header &h, Test &x, int t) {
    auto &v = x.index[t];
    int n = h.end - h.start;
    assert(!v.empty() || h.end > h.start);
    auto &a = h.t[t];
    V alive(n + 1), reach(n + 1, n + 501);
    Y chain(n + 1);
    for (int i = n - 1; i >= 0; i--) {
        int y = a.load(h.data, h.start + i);
        int k = i + len(y);
        if (k > n || code(y) == h.eob)
            continue;
        alive[i] = 1 + alive[k];
        chain[i] = code(y) < 2 ? min(20, 1 + chain[k]) : 0;
        reach[i] = chain[i] == 20 ? 20 : 1 + reach[k];
    }
    int j = 0, last = 0;
    for (int i = 0; i < n; i++) {
        int start = h.start + i;
        while (j < int(v.size()) && v[j].z.x < start)
            j++;
        int l = j;
        while (l < int(v.size()) && v[l].z.x - start <= a.width * 480 + 1 && !v[l].hit(start))
            l++;
        int b = (l == int(v.size())) ? n + 10000 : v[l].z.x - start;
        int c = b <= a.width * 480 + 1 ? price(h.data, start, start + b, a.width) : n + 501;
        int first = n + 1;
        if (b <= a.width * 480 + 1 && c <= 480 && alive[i] >= c + 20)
            assert(reach[i] <= c + 20);
        // Exact distance to first captured streak on the scalar table. It suffices
        // that its final zero is reached before the given count.
        if (reach[i] <= 500 && l < int(v.size())) {
            first = v[l].z.y - h.start;
        }
        int pos = i, steps = 0;
        for (int r = 0; r < int(size(lengths)); r++) {
            int k = lengths[r];
            if (alive[i] < k) {
                last &= ~(1 << r);
                continue;
            }
            auto &m = C[r];
            m.total++;
            bool real = reach[i] <= k;
            if (real) {
                while (steps < k && pos <= first && first <= n) {
                    pos += len(a.load(h.data, h.start + pos));
                    steps++;
                }
                m.invalid++;
                m.found += pos > first && first <= n;
            }
            assert(c + 20 > k || real);
            m.weight += c + 20 <= k;
            m.raw += b + 20 <= k;
            if (c + 20 <= k) {
                m.change += !(last & (1 << r));
                last |= 1 << r;
            } else
                last &= ~(1 << r);
        }
    }
    // Direct independent check on the barrier masks for every bit and
    // each nontruncated point. Some masks outlive the 64 stored bits.
    for (auto &g : v) {
        int x = g.z.x;
        for (int d = 1; d <= min(256, x - h.start); d++) {
            int p = x - d, y = 0;
            while (p <= x) {
                y = a.load(h.data, p);
                p += len(y);
            }
            if (d <= g.tested || !g.open)
                assert(g.hit(x - d) == (code(y) < 2));
            else
                assert(!g.hit(x - d));
            guarded++;
        }
    }
}
void check(const Header &h, Test &x) {
    for (int j = 0; j < h.size() - 1;) {
        int t = h.sel[j / 50];
        int u = j + 1;
        while (u < h.size() - 1 && h.sel[u / 50] == t)
            u++;
        if (active(h.t[t])) {
            auto q = x.ask(t, h.position[j], u - j, h.position[u]);
            true_runs++;
            covered += u - j;
            assert(!q.complete && !q.weighted && !q.plain);
        }
        j = u;
    }
}
int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    visit(argv[1], cin, [](const Header &h) {
        Test x(h, st, true);
        check(h, x);
        for (int t = 0; t < int(h.t.size()); t++)
            if (!h.t[t].lut.empty() && active(h.t[t]))
                tally(h, x, t);
    });
    cout << "blocks " << st.blocks << " bits " << st.bits << " cells " << st.cells << " coarse "
         << st.coarse << " points " << st.all << " active " << st.family << " kept " << st.kept
         << "\n";
    cout << "tables " << st.tables << " profiles " << st.profile << " simple " << st.intact
         << " complete " << st.extended << " partial " << st.stalled << " arcs " << st.arcs
         << " direct_checks " << guarded << "\n";
    cout << "true_runs " << true_runs << " true_nonend " << covered << " queries " << st.queries
         << " probes " << st.checks << "\n";
    cout << "tokens all invalid witnessed weighted plain intervals\n";
    for (int j = 0; j < int(size(lengths)); j++) {
        auto c = C[j];
        assert(c.raw <= c.weight && c.weight <= c.found && c.found <= c.invalid);
        cout << lengths[j] << ' ' << c.total << ' ' << c.invalid << ' ' << c.found << ' '
             << c.weight << ' ' << c.raw << ' ' << c.change << '\n';
    }
}

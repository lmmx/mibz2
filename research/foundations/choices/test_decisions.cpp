#include "decision_orbit.hpp"
using namespace decisions;
using Bytes = vector<Byte>;
long long tests = 0, rows = 0, periodic = 0, births = 0, silent = 0, segs = 0, primary = 0;
void verify(const Bytes &l, int p, int k, int file = -1) {
    int n = l.size();
    Column col(l);
    Index ix(col);
    Transfer t(ix, p, k);
    auto f = standard(l);
    V seen(n), indeg(n);
    auto check = [&](Segment v, bool all) {
        int x = v.x;
        for (int j = 0; j < v.dist; j++) {
            assert(l.at(x) == v.letter(ix.b, j));
            if (all)
                assert(!seen.at(x)++);
            x = f[x];
        }
        assert(x == v.to);
        if (all)
            assert(!indeg.at(x)++);
    };
    for (auto v : t.a)
        check(v, true);
    if (t.initial.x >= 0) {
        assert(t.initial.x == p);
        check(t.initial, false);
        primary++;
    }
    for (int i = 0; i < n; i++) {
        assert(int(t.cuts.at(i)) == indeg[i]);
        if (!seen[i])
            assert(!seen.at(f[i]));
    }
    auto &z = t.stats;
    assert(int(t.a.size()) == z.chosen + z.births);
    assert(n == z.list + z.period_steps + z.silent);
    assert(t.emit() == oracle(l, p));
    assert(z.births * k <= n && z.maxdepth <= 2 * k);
    tests++;
    rows += n;
    periodic += z.periodic;
    births += z.births;
    silent += z.silent;
    segs += t.a.size();
    if (file >= 0) {
        cout << file << ',' << n << ',' << k << ',' << col.b << ',' << z.contexts << ','
             << z.types << ',' << z.window << ',' << z.selected << ',' << z.chosen << ','
             << z.roots << ',' << z.leaves << ',' << z.nodes << ',' << z.list << ',' << z.branch
             << ',' << z.single << ',' << z.decisions << ',' << z.bitplanes << ',' << z.leafwork
             << ',' << z.maxdepth << ',' << z.maxgap << ',' << z.periodic << ',' << z.families
             << ',' << z.births << ',' << z.silent << ',' << z.cost.phases << ','
             << z.cost.open_words << ',' << z.cost.closed_words << ',' << z.cost.rounds << ','
             << z.cost.skipped << ',' << z.cost.labels << ',' << t.a.size() << endl;
    }
}
int main(int argc, char **argv) {
    if (argc > 1) {
        int k = atoi(argv[1]), from = argc > 2 ? atoi(argv[2]) : 0,
            to = argc > 3 ? atoi(argv[3]) : INT_MAX;
        cout << "id,n,k,b,contexts,types,window,selected,chosen,roots,leaves,nodes,list,branch,"
                "single,decisions,bitplanes,leafwork,maxdepth,maxgap,periodic,families,births,"
                "silent,phases,open_words,closed_words,rounds,skipped,labels,segments"
             << endl;
        Block b;
        while (b.read(cin) && b.id <= to)
            if (b.id >= from)
                verify(b.last(), b.p, k, b.id);
        return 0;
    }
    for (int a : {2, 3}) {
        int u = 1;
        for (int n = 1; n <= (a == 2 ? 9 : 6); n++) {
            u *= a;
            for (int v = 0; v < u; v++) {
                Bytes l(n);
                int d = v;
                for (auto &x : l)
                    x = d % a, d /= a;
                for (int p = 0; p < n; p++)
                    for (int k = 1; k <= 4; k++)
                        verify(l, p, k);
            }
        }
    }
    mt19937 gen(78422);
    for (int trial = 0; trial < 2000; trial++) {
        int n = trial < 20 ? 15001 : 1 + gen() % 800, b = 1 + gen() % 8;
        if (trial % 4 == 0)
            b = 1;
        int k = 1 + gen() % (32 / b);
        Bytes l(n);
        for (auto &x : l)
            x = (trial % 3 == 0 && gen() % 97) ? 0 : gen() % (1 << b);
        verify(l, gen() % n, k);
    }
    for (int a : {1, 2, 3, 7, 16, 31, 32}) {
        Bytes l;
        int copies = 900000 / a;
        for (int j = a - 1; j >= 0; j--)
            l.insert(l.end(), copies, Byte(j == a - 1));
        for (int k : {4, 16, 32})
            verify(l, l.size() / 2, k);
        for (int i = 0; i < 11; i++)
            l[gen() % l.size()] ^= 1;
        verify(l, gen() % l.size(), 32);
    }
    cout << "cases " << tests << " rows " << rows << " periodic " << periodic << " births "
         << births << " silent " << silent << " segments " << segs << " inside " << primary
         << endl;
}

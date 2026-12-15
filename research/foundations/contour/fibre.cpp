#include "anchored.hpp"

#ifndef ACQUIRE
#define ACQUIRE 0
#endif
using namespace test_orbit;
int main() {
    cout << "n,step,p,records,commands,sections,levels,wires,contacts,writes,repeats,maxgap,"
            "cut,oldsteps,oldpeak,projected,periods\n";
    for (int n = 5, j = 3; n <= 900000;) {
        for (int p : {0, 1, n / 3, n / 2, n - 1, n - j - 1, n - j}) {
            Block b;
            b.n = n;
            b.p = p;
            b.runs = {{1, n - j}, {0, j}};
            auto [o, q] = Chart::initial(b);
            stems::Pattern<8> a(o, q, ACQUIRE);
            Reel t(a);
            Compare h(t);
            auto v = h.execute();
            if (v != oracle(b.last(), p))
                abort();
            int m = 0;
            for (auto z : h.c)
                m = max(m, z.w);
            int steps = -1, cut = -1, peak = -1;
            if (n <= 17711) {
                live::Supply d(t);
                vector<Byte> z(n);
                live::Resolve<true> r(n, z.data());
                r.place(d);
                r.run();
                assert(v == z);
                steps = r.m.steps;
                cut = r.m.asked;
                peak = r.m.maxdepth;
            }
            auto s = h.h.stat;
            cout << n << ',' << j << ',' << p << ',' << t.a.size() << ',' << h.c.size() << ','
                 << h.intervals << ',' << s.levels << ',' << s.wires << ',' << s.contacts << ','
                 << h.h.init.size() + h.h.after.size() << ',' << h.h.m.turn << ',' << m << ','
                 << cut << ',' << steps << ',' << peak << ',' << h.one->a.size() << ','
                 << h.one->repeats << '\n';
        }
        int i = n;
        n += j;
        j = i;
    }
}

#include "anchored.hpp"

#ifndef ACQUIRE
#define ACQUIRE 0
#endif
using namespace test_orbit;
template <int T>
vector<Byte> test(const Block &b, const mono::Order &o, int p, const vector<Byte> &v) {
    Reel r{stems::Pattern<T>(o, p, ACQUIRE)};
    Compare h(r);
    auto z = h.execute();
    if (z != v)
        abort();
    auto s = h.h.stat;
    cerr << b.id << ',' << b.n << ',' << T << ',' << h.c.size() << ',' << h.intervals << ','
         << s.levels << ',' << s.wires << ',' << s.contacts << ','
         << h.h.init.size() + h.h.after.size() << ',' << h.h.m.cycle << ',' << h.h.m.turn << ','
         << h.one->fragments << ',' << h.one->splits << ',' << h.one->a.size() << ','
         << h.one->repeats << '\n';
    return z;
}
int main() {
    Block b;
    ios::sync_with_stdio(false);
    cerr << "block,n,k,commands,sections,levels,wires,contacts,writes,cycles,repeats,fragments,"
            "splits,projected,periods\n";
    while (b.read(cin)) {
        auto [o, p] = Chart::initial(b);
        auto v = oracle(b.last(), b.p);
        test<8>(b, o, p, v);
        auto w = finish(test<16>(b, o, p, v));
        cout.write((const char *)w.data(), w.size());
    }
}

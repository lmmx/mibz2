#include "anchored.hpp"

#ifndef ACQUIRE
#define ACQUIRE 0
#endif
using namespace live;
template <int T>
void test(const Block &b, const mono::Order &o, int p, const vector<Byte> &truth,
          vector<Byte> &out) {
    Supply h{Reel(stems::Pattern<T>(o, p, ACQUIRE))};
    Resolve<true, true> z(b.n, out.data());
    z.place(h);
    auto y = resume::apply(z, (b.n + T - 1) / T);
    if (out != truth)
        abort();
    auto &s = z.m;
    cerr << b.id << ',' << b.n << ',' << T << ',' << h.a.size() << ',' << h.bytes() << ','
         << s.pieces << ',' << s.edges << ',' << s.asked << ',' << s.cycles << ',' << s.runs
         << ',' << s.steps << ',' << s.probes << ',' << s.live << ',' << s.maxdepth << ','
         << y.spent << ',' << !y.fast << ',' << y.partial << ',' << y.commands << ',' << y.jobs
         << '\n';
}
int main() {
    Block b;
    ios::sync_with_stdio(false);
    cerr << "block,n,k,records,size,copies,edges,asked,back,runs,steps,probes,peak_stack,peak_"
            "depth,spent,slow,partial,boxes,jobs\n";
    while (b.read(cin)) {
        auto [o, p] = Chart::initial(b);
        auto truth = oracle(b.last(), b.p);
        vector<Byte> out(b.n);
        test<8>(b, o, p, truth, out);
        test<16>(b, o, p, truth, out);
        auto w = finish(out);
        cout.write((const char *)w.data(), w.size());
    }
}

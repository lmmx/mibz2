#include "checks.hpp"

using namespace valley;
template <int T>
void one(const Block &b, const mono::Order &o, int p, const vector<Byte> &truth,
         vector<Byte> &out) {
    lamp::Count a;
    auto r = [&] {
        if constexpr (T == 1)
            return direct::acquire<T>(o, p);
        else
            return direct::checked<T>(o, p, &a);
    }();
    int lit = r.raw.size(), records = r.a.size(), size = r.weight();
    live::Supply h(move(r));
    live::Resolve<true, true> z(b.n, out.data());
    z.place(h);
    auto rep = resume::apply(z, (b.n + T - 1) / T);
    if (out != truth)
        abort();
    cerr << b.id << ',' << b.n << ',' << T << ',' << records << ',' << lit << ',' << size << ','
         << a.potentials << ',' << a.late << ',' << a.all << ',' << a.shortGaps << ','
         << a.cancelled << ',' << a.most << ',' << z.m.asked << ',' << z.m.edges << ','
         << rep.spent << ',' << !rep.fast << '\n';
}
int main() {
    Block b;
    ios::sync_with_stdio(false);
    cerr << "block,n,k,records,literals,bytes,potentials,late,legs,short,cancelled,laps,asked,"
            "edges,spent,slow\n";
    while (b.read(cin)) {
        auto [o, p] = grid::Chart::initial(b);
        vector<Byte> v = oracle(b.last(), b.p), z(b.n);
        one<1>(b, o, p, v, z);
        one<8>(b, o, p, v, z);
        one<16>(b, o, p, v, z);
        auto w = finish(z);
        cout.write((const char *)w.data(), w.size());
    }
}

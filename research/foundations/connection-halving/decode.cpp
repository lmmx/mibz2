#include "program.hpp"
using namespace bounded;
int main(int argc, char **argv) {
    Block b;
    cerr << "block,n,r,depth,visits,d,exact,wires,pow,atoms,rise,out,advance,scans,products,"
            "powers,rules\n";
    auto check = [&](bool save) {
        Program<> z(Order::initial(b.runs), b.p);
        auto text = z.emit();
        if (save) {
            auto bytes = finish(text);
            cout.write((char *)bytes.data(), bytes.size());
        } else
            assert(text == oracle(b.last(), b.p));
        int visits = 0, d = 0, wires = 0, exact = 0, pow = 0, atoms = 0, rise = 0, out = 0,
            advance = 0, ticks = 0;
        for (auto s : z.stats) {
            visits += s.r;
            d += s.d;
            exact += s.exact;
            wires += s.wires;
            pow += s.pow;
            atoms += s.atoms;
            rise += s.rises;
            out += s.r2;
            advance += s.advance;
            ticks += s.steps;
        }
        auto &g = z.g;
        cerr << b.id << ',' << b.n << ',' << b.runs.size() << ',' << z.stats.size() << ','
             << visits << ',' << d << ',' << exact << ',' << wires << ',' << pow << ',' << atoms
             << ',' << rise << ',' << out << ',' << advance << ',' << ticks << ',' << g.products
             << ',' << g.powers << ',' << g.count() << '\n';
    };
    if (argc > 1)
        for (int h : {2, 3, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 1339}) {
            b.id = h;
            b.n = h * (h + 3) / 2 + 1;
            b.p = 0;
            b.runs.clear();
            for (int i = 1; i <= h; i++) {
                b.runs.push_back({1, 1});
                b.runs.push_back({0, i + (i == h)});
            }
            check(false);
        }
    else
        while (b.read(cin))
            check(true);
}

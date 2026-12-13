#include "program.hpp"
using namespace local_split;
int main(int argc, char **) {
    Block b;
    constexpr int K = 5;
    bool stage = argc == 1;
    cerr << "block,n,r,k,stage,vertices,edges,mass,initial,price,opened,maximum,smooth,queries,"
            "hops,match,new,duplicate,peak,headwalk,allocs,up,down,cuts,joins\n";
    while (b.read(cin)) {

        Network h(split_F(Parts(b).o), b.p);
        for (int k = stage ? 1 : K; k <= K; k++) {
            h.solve(k);
            auto &z = h.z;
            auto &t = h.t;
            cerr << b.id << ',' << b.n << ',' << b.runs.size() << ',' << K << ',' << k << ','
                 << z.V << ',' << z.E << ',' << z.m << ',' << z.initial << ',' << z.price << ','
                 << z.steps << ',' << z.max_paid << ',' << z.smooth << ',' << z.queries << ','
                 << z.hops << ',' << z.match << ',' << z.newly << ',' << z.duplicate << ','
                 << z.peak << ',' << z.headwalk << ',' << t.allocs << ',' << t.up << ','
                 << t.down << ',' << t.cuts << ',' << t.joins << '\n';
            if (h.root_word())
                break;
        }
        {
            if (!h.root_word())
                throw logic_error("nonempty core at K=5");
            auto bytes = h.decode();

            bytes = finish(bytes);
            cout.write((char *)bytes.data(), bytes.size());
        }
    }
}

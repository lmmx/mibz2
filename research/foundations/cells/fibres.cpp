#include "fragments.hpp"
using namespace cocycle;
template <int Z> struct Maps {
    array<unordered_set<U>, Z> data;
    void add(int at, U x) { data[at].insert(x); }
    pair<int, int> result() const {
        int m = 0, s = 0;
        for (auto &v : data) {
            s += v.size();
            m = max(m, int(v.size()));
        }
        return {m, s};
    }
};
int main(int argc, char **argv) {
    assert(argc == 2);
    cout << "id,table,used,b,mode,cost";
    for (string k :
         {"n", "first", "tail", "out", "in", "self", "bits", "full", "nonzero", "difference"})
        cout << ',' << k << "_max," << k << "_sum";
    cout << '\n';
    visit(argv[1], cin, [&](const Header &h) {
        vector<V> cnt(h.t.size(), V(h.eob + 1));
        for (int i = 0; i < h.size(); i++)
            cnt[h.sel[i / 50]][h.symbol[i]]++;
        for (int j = 0; j < (int)cnt.size(); j++)
            if (!h.t[j].lut.empty()) {
                for (auto mode :
                     {Output::ordinal, Output::add, Output::xorlabel, Output::digit}) {
                    auto &l = h.t[j].lengths;
                    int d = h.t[j].width;
                    while (Coded(l, mode, d).width(1) > 16)
                        d--;
                    Coded a(l, mode, d);
                    int lost = 0;
                    for (int i = 0; i <= a.last; i++)
                        lost += !a.ordinary(i) * cnt[j][i];
                    for (int b : {7, 6}) {
                        Maps<8> n, first, tail;
                        Maps<512> out, in;
                        Maps<128> self, bits;
                        Maps<1> full;
                        Maps<8> nz, diff;
                        for (int s = 1; s <= a.root; s++)
                            for (int u = 0; u < (1 << b); u++) {
                                auto z = a.run(s, u, b);
                                if (z.target < 0)
                                    continue;
                                auto [k, x] = z.p;
                                n.add(k, x);
                                first.add(k, Byte(x));
                                tail.add(k, x >> 8);
                                out.add(z.target * 8 + k, x);
                                in.add(s * 8 + k, x);
                                self.add(z.mask, x);
                                bits.add(u, x);
                                full.add(0, x);
                                if (k)
                                    nz.add(k, x & ((U(1) << (8 * k)) - 1));
                                diff.add(k, Byte(x - (x >> (8 * k))));
                            }
                        cout << h.index << ',' << j << ','
                             << accumulate(cnt[j].begin(), cnt[j].end(), 0) << ',' << b << ','
                             << int(mode) << ',' << lost;
                        for (auto [m, s] :
                             {n.result(), first.result(), tail.result(), out.result(),
                              in.result(), self.result(), bits.result(), full.result(),
                              nz.result(), diff.result()})
                            cout << ',' << m << ',' << s;
                        cout << '\n';
                    }
                }
            }
    });
}

#include "fragments.hpp"
using namespace cocycle;
int main(int argc, char **argv) {
    assert(argc == 2);
    cout << "id,book,mode,used,width,states,gaps,k1,k2,h,kept,lost,ordinary,live,choices,full_"
            "pairs,full_values,only_pairs,shifted,half,halfVal\n";
    visit(argv[1], cin, [&](const Header &h) {
        vector<V> counts(h.t.size(), V(h.eob + 1));
        for (int i = 0; i < h.size(); i++)
            counts[h.sel[i / 50]][h.symbol[i]]++;
        for (int i = 0; i < int(h.t.size()); i++)
            if (!h.t[i].lut.empty()) {
                auto &t = h.t[i];
                auto &l = t.lengths;
                auto &cnt = counts[i];
                int total = accumulate(cnt.begin(), cnt.end(), 0);
                for (auto mode : {Output::ordinal, Output::add, Output::xorlabel, Output::digit,
                                  Output::nonA, Output::literal, Output::inert}) {
                    Coded all(l, mode);
                    all.check();
                    int d = t.width;
                    while (d > 1 && Coded(l, mode, d).width(1) > 16)
                        d--;
                    Coded a(l, mode, d);
                    assert(a.root > 0 && a.width(1) <= 16);
                    a.check();
                    int lost = 0;
                    for (int j = 0; j <= a.last; j++)
                        if (!a.ordinary(j))
                            lost += cnt[j];
                    cout << h.index << ',' << i << ',' << int(mode) << ',' << total << ','
                         << t.width << ',' << all.root << ',' << all.split << ','
                         << all.width(1) << ',' << all.width(2) << ',' << d << ','
                         << total - lost << ',' << lost << ',' << a.letters.size() << ','
                         << a.root << ',' << a.width(1);
                    for (int n : {7, 6}) {
                        set<Pair> pairs, suf, noend;
                        set<U> values;
                        for (int s = 1; s <= a.root; s++)
                            for (int u = 0; u < (1 << n); u++) {
                                auto f = a.run(s, u, n);
                                if (f.target < 0)
                                    continue;
                                pairs.insert(f.p);
                                values.insert(f.p.x);
                                noend.insert(Pair{f.p.n, f.p.x & ((U(1) << (f.p.n * 8)) - 1)});
                                suf.insert(Pair{f.p.n, f.p.x >> 8});
                            }
                        cout << ',' << pairs.size() << ',' << values.size();
                        if (n == 7)
                            cout << ',' << noend.size() << ',' << suf.size();
                    }
                    cout << '\n';
                }
            }
    });
}

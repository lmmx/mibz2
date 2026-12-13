#include "depthprice.hpp"
int main(int argc, char **argv) {
    assert(argc == 2);
    cout
        << "block,book,b,ctx,maxlen,h,mass,lost,col,depth,anti,any,lane,full,uniq,free,slots\n";
    visit(argv[1], cin, [&](const Header &h) {
        vector<V> cnt(h.t.size(), V(h.eob + 1));
        for (int i = 0; i < h.size(); i++)
            cnt[h.sel[i / 50]][h.symbol[i]]++;
        for (int j = 0; j < (int)cnt.size(); j++)
            if (!h.t[j].lut.empty()) {
                int tot = accumulate(cnt[j].begin(), cnt[j].end(), 0);
                auto &l = h.t[j].lengths;
                for (int k = h.t[j].width; k >= 1; k--) {
                    Survey p(l, k);
                    if (p.a.root <= 0)
                        break;
                    int lost = tot;
                    for (int v : p.a.letters)
                        lost -= cnt[j][v];
                    for (auto [b, c] : {pair{7, 1}, pair{7, 0}, pair{7, 2}, pair{6, 1},
                                        pair{6, 0}, pair{6, 2}}) {
                        auto s = p.run(b, c);
                        cout << h.index << ',' << j << ',' << b << ',' << c << ',' << p.maxlen
                             << ',' << k << ',' << tot << ',' << lost << ',' << s.col << ','
                             << s.depth << ',' << s.anti << ',' << s.any << ',' << s.lane << ','
                             << s.full << ',' << s.uniq << ',' << s.free << ',' << s.dslots
                             << '\n';
                    }
                }
            }
    });
}

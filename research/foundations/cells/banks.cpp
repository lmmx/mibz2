#include "banks.hpp"
using namespace bank;
string name(Mask t) {
    string s;
    for (int x : t)
        s.push_back('0' + x);
    return s;
}
int main(int argc, char **argv) {
    assert(argc == 2);
    cout << "block,book,h,mass,lost,min,max,free,width,demand,needs,fit,hard,morph\n";
    visit(argv[1], cin, [&](const Header &h) {
        vector<V> cnt(h.t.size(), V(h.eob + 1));
        for (int j = 0; j < h.size(); j++)
            cnt[h.sel[j / 50]][h.symbol[j]]++;
        for (int j = 0; j < (int)cnt.size(); j++)
            if (!h.t[j].lut.empty()) {
                auto &l = h.t[j].lengths;
                int mass = accumulate(cnt[j].begin(), cnt[j].end(), 0);
                for (int k = h.t[j].width; k >= 1; k--) {
                    Survey t(l, k);
                    if (t.a.root <= 0)
                        break;
                    Profiles d(t);
                    if (d.width > 16)
                        continue;
                    int lost = mass;
                    for (int x : t.a.letters)
                        lost -= cnt[j][x];
                    cout << h.index << ',' << j << ',' << k << ',' << mass << ',' << lost << ','
                         << t.minlen << ',' << t.maxlen << ',' << d.best << ',' << d.width
                         << ',' << d.hi << ',';
                    for (auto &v : d.states) {
                        for (auto q : v)
                            cout << name(q.need) << '/';
                        cout << '|';
                    }
                    Plan hard;
                    hard.B = {1, 4, 2, 1, 0, 0, 0, 0};
                    Plan morph;
                    morph.B = {1, 3, 2, 2, 0, 0, 0, 0};
                    cout << ',' << Plan().price(d) << ',' << hard.price(d) << ','
                         << morph.price(d) << '\n';
                }
            }
    });
}

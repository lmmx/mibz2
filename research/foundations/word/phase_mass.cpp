#include "phase.hpp"
using namespace phase;
int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    cout << "block,level,n,table,referenced,kraft,groups,adjacent,words,bits,a,b,codea,codeb,"
            "digit,demand,excess,streak,high19,high20\n";
    visit(argv[1], cin, [](const Header &h) {
        vector<I> count(h.t.size()), pairs(count), tokens(count), bits(count), digits(count),
            need(count), high(count), streak(count), high19(count), high20(count);
        int last = -1;
        for (int t : h.sel) {
            count[t]++;
            pairs[t] += t == last;
            last = t;
        }
        I d = 0;
        for (int i = 0; i < h.size(); i++) {
            int t = h.sel[i / 50];
            tokens[t]++;
            bits[t] += h.position[i + 1] - h.position[i];
            bool x = h.symbol[i] <= 1;
            digits[t] += x;
            d = x ? d + 1 : 0;
            int w = h.work[i + 1] - h.work[i];
            need[t] += w;
            high[t] = max<I>(high[t], w);
            streak[t] = max(streak[t], d);
            high19[t] += d >= 19;
            high20[t] += d >= 20;
        }
        for (int i = 0; i < int(h.t.size()); i++) {
            auto &u = h.t[i];
            cout << h.index << ',' << h.level << ',' << h.n << ',' << i << ',' << !!count[i]
                 << ',' << u.complete() << ',' << count[i] << ',' << pairs[i] << ','
                 << tokens[i] << ',' << bits[i] << ',' << u.lengths[0] << ',' << u.lengths[1]
                 << ',' << u.codes[0] << ',' << u.codes[1] << ',' << digits[i] << ',' << need[i]
                 << ',' << high[i] << ',' << streak[i] << ',' << high19[i] << ',' << high20[i]
                 << '\n';
        }
    });
}

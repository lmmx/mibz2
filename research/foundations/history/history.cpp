#include "history_index.hpp"
using namespace history;
int main() {
    ios::sync_with_stdio(false);
    Block b;
    cout << "block,n,r,S,W,K,level,events,takes,offers,inside,fetched,miss,evicted,joint\n";
    while (b.read(cin)) {
        auto seq = mtf(b);
        int S = b.entropy.back() - 1;
        for (auto [w, k] : vector<pair<int, int>>{{64, 16}, {256, 32}, {2048, 64}}) {
            Index z(S, w, k, seq, 12, 64);
            vector<int> label(seq.size()), t(256, -1);
            for (int i = 0; i < S; i++)
                t[b.alphabet[i]] = S - 1 - i;
            for (int i = 0; i < S; i++)
                label[S - 1 - i] = b.alphabet[i];
            for (int i = S; i < int(seq.size()); i++) {
                int c = b.runs[i - S].a, j = z.from(i);
                assert(j == t[c] && z.to(j) == i && label[j] == c && z.down[j] == z.up[i]);
                label[i] = label[j];
                t[c] = i;
            }
            for (int j : t)
                if (j >= 0)
                    assert(z.to(j) < 0);
            int i = 0;
            for (auto &a : z.levels)
                cout << b.id << ',' << b.n << ',' << b.runs.size() << ',' << S << ',' << w
                     << ',' << k << ',' << i++ << ',' << a.n << ',' << a.here.in.n() << ','
                     << a.here.out.n() << ',' << a.local << ',' << a.used << ',' << a.escapes
                     << ',' << a.aged << ',' << a.joint << '\n';
        }
    }
}

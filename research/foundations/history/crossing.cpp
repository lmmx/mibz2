#include "frontier.hpp"
#include "crossing.hpp"
using namespace crossing;
using frontier::List;
int main() {
    ios::sync_with_stdio(false);
    Block b;
    cout << "block,n,r,S,fields,full,leaf,visits,packets,active,path,contract,roots,edges,"
            "depth\n";
    while (b.read(cin)) {
        auto m = mtf(b);
        int S = b.entropy.back() - 1;
        span<const Action> a(m.begin() + S, m.end());
        List cost, counter(S), head(S);
        iota(head.begin(), head.end(), 0);
        for (auto t : b.runs)
            cost.push_back(t.w);
        constexpr int W = 128, K = 16;
        frontier::Tree f(S, W, K, a, cost, head);
        Router r;
        auto t = decode(r, a, S, W, K);
        for (int i = 0; i < int(t.size()); i++) {
            int id = t[i];
            assert(b.alphabet[id] == b.runs[i].a);
            assert(f.out[i] == (unsigned(id) | (counter.at(id) << 8)));
            counter[id] += cost[i];
        }
        for (auto u : head)
            assert(u >> 8 == counter[u & 255]);
        cout << b.id << ',' << b.n << ',' << a.size() << ',' << S << ',' << f.fields << ','
             << f.full << ',' << f.keys << ',' << f.visits << ',' << r.packets << ','
             << r.active << ',' << r.total << ',' << r.loads << ',' << r.forward << ','
             << r.back << ',' << r.maxdepth << '\n';
    }
}

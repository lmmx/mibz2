#include "program.hpp"
using namespace bounded;
int main() {
    Block b;
    cout << "block,n,r,cuts,paths,d,bill,gross,peak,rounds,sum_d,advance,products,powers,"
            "entropy\n";
    while (b.read(cin)) {
        if (b.n < 500000)
            continue;
        Order o = Order::initial(b.runs);
        linear::rotate_mark(o, b.p);
        vector<int> e(o.n, -1), in(o.n);
        for (auto a : o.a)
            for (int j = 1; j < a.w; j++) {
                e[a.x + j] = a.y + j;
                in[a.y + j]++;
            }
        int d = 0, c = 0, paths = 0, mass = 0, peak = 0;
        for (int i = 1; i < o.n; i++)
            if (!in[i]) {
                int l = 0;
                for (int j = i; j >= 0; j = e[j])
                    l++;
                d += l > 1;
                paths++;
                peak = max(peak, l);
                c += bit_width(unsigned(l - 1));
                mass += l;
            }
        assert(paths == int(o.a.size()) - 1 && d == seams::nontrivial(o) && mass == o.n - 1);
        Program<> z(o, 0);
        int visits = 0, w = 0;
        for (auto s : z.stats) {
            w += s.d;
            visits += s.advance;
        }
        assert(w <= c);
        cout << b.id << ',' << b.n << ',' << b.runs.size() << ',' << o.a.size() << ',' << paths
             << ',' << d << ',' << c << ',' << c + o.a.size() << ',' << peak << ','
             << z.stats.size() << ',' << w << ',' << visits << ',' << z.g.products << ','
             << z.g.powers << ',' << b.entropy.size() << '\n';
    }
}

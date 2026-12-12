#include "interrupted.hpp"
using namespace interrupted;
mt19937_64 gen(9011);
Cost cost;
long long total = 0, n = 0, links = 0;
void check(const Bytes &l, const Bits &ask, int k) {
    measure::Column col(l);
    Index ix(col);
    Solver t(ix, ask, k, cost);
    auto f = standard(l);
    ask.ones([&](int x) {
        auto &w = t.path(x);
        int i = x;
        for (int j = 0; j < int(w.word.size()); j++) {
            assert((!j || !ask.at(i)) && w.word[j] == l[i]);
            i = f[i];
            links++;
        }
        assert(!w.word.empty() && w.to == i && ask.at(i));
    });
    n += l.size();
    total++;
}
void random(const Bytes &l, int rate, int k) {
    Bits a(l.size());
    for (int i = 0; i < a.n; i++)
        if (int(gen() % 10000) < rate)
            a.set(i);
    check(l, a, k);
}
int main() {
    for (int d : {2, 3}) {
        for (int n = 1, r = d; n <= (d == 2 ? 6 : 4); n++, r *= d) {
            for (int i = 0; i < r; i++) {
                Bytes l(n);
                int j = i;
                for (auto &x : l)
                    x = j % d, j /= d;
                for (int mask = 0; mask < (1 << n); mask++)
                    for (int k = 1; k <= 3; k++) {
                        Bits a(n);
                        a.w[0] = mask;
                        check(l, a, k);
                    }
            }
        }
    }
    for (int i = 0; i < 1500; i++) {
        int n = i < 6 ? 12000 : 1 + gen() % 600;
        int b = 1 + gen() % 8;
        Bytes l(n);
        for (auto &x : l)
            x = i % 3 && gen() % 30 ? 0 : gen() % (1 << b);
        random(l, gen() % 10001, 1 + gen() % (32 / b));
    }
    for (int d : {1, 2, 3, 7, 19, 31}) {
        int n = 12000 / d * d;
        Bytes l(n);
        fill(l.begin(), l.begin() + n / d, 1);
        random(l, 10000, 32);
        for (int j = 0; j < 13; j++)
            l[gen() % l.size()] ^= 1;
        for (int k : {3, 16, 32})
            random(l, gen() % 10001, k);
    }
    assert(links == cost.digits && cost.requests == cost.loop + cost.open + cost.ordinary);
    cout << "tests " << total << " rows " << n << " visits " << links << " marks "
         << cost.requests << " ordinary " << cost.ordinary << " periodic " << cost.open
         << " closed " << cost.loop << " segments " << cost.segments << " pieces "
         << cost.pieces << " table " << cost.schedule.lookups << endl;
}

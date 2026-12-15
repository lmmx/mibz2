#include "roulette.hpp"
#include "decision_orbit.hpp"
using namespace roulette;
struct Invert {
    int linked = 0;
    long long coupled = 0;
    Tape operator()(const Binary &x) {
        auto a = x.bytes();
        auto z = oracle(a, x.p);
        if (linked) {
            measure::Column c(a);
            decisions::Index ix(c);
            decisions::Transfer t(ix, x.p, linked);
            assert(t.emit() == z);
            coupled++;
        }
        Tape u;
        for (auto it = z.rbegin(); it != z.rend(); it++)
            u.push(*it, 1);
        return u;
    }
};
int main() {
    Work w;
    Invert inv;
    R gen(883100);
    long long tests = 0, rows = 0;
    auto test = [&](V x, int h, int span, int stop, bool check = true) {
        auto t = Tree::encode(h, x);
        auto v = bands(t, span, gen, w, inv, stop, check);
        assert(v == x);
        rows += x.size();
        tests++;
    };
    for (int h : {1, 2, 3}) {
        for (int n = 1; n * h <= 11; n++)
            for (int j = 0; j < (1 << (n * h)); j++) {
                V v(n);
                for (int i = 0; i < n; i++)
                    v[i] = (j >> (h * i)) & ((1 << h) - 1);
                test(v, h, h, 0);
                if (h > 1)
                    test(v, h, 1, 2);
            }
    }
    for (int i = 0; i < 350; i++) {
        int h = 1 + gen() % 10, n = 2 + gen() % 380;
        V v(n);
        for (auto &x : v)
            x = gen() % (1 << h);
        inv.linked = i < 10 ? 3 + gen() % 6 : 0;
        test(v, h, 1 + gen() % h, int(sqrt(n)));
    }
    inv.linked = 0;
    for (int h = 7; h <= 16; h++) {
        int n = (1 << h) - gen() % 71;
        V v(n);
        for (auto &x : v)
            x = gen() % (1 << h);
        test(v, h, h, int(sqrt(n)), true);
        test(v, h, max(1, h / 4), int(sqrt(n)), false);
    }
    cout << "cases " << tests << " inputs " << rows << " bands " << w.bands << " start "
         << w.starting << " peels " << w.peel << " through " << w.through << " small "
         << w.small << " longest " << w.deepest << " headers " << w.letters << " bits "
         << w.cells << " repaired " << w.repair << " trials " << w.trials << " reduced_words "
         << w.matrix_words << " primitive " << w.one << " linked " << inv.coupled << endl;
}

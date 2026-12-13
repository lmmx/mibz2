#include "timers.hpp"
using namespace timers;
mt19937_64 gen(22032603);
Stats total;
long long cases = 0, audits = 0, checks = 0;
template <int B, bool A> void run(const Tree &t, const V &out, int cap) {
    Machine<B, A> m(t.h);
    Packed p(t, m.s, cap);
    int n = 0;
    auto compare = [&](int x, int l) {
        assert(n + l <= int(out.size()));
        for (int j = 0; j < l; j++)
            assert(out[n + j] == x);
        n += l;
    };
    m.play(p, compare);
    assert(n == int(out.size()));
    total.add(m.s);
    cases++;
    audits += A;
    Runs l(t);
    Machine<B> r(t.h);
    Lengths a(l, r.s, cap);
    n = 0;
    r.play(a, compare);
    assert(n == int(out.size()) && r.s.pieces == m.s.pieces && r.s.runs == m.s.runs &&
           r.s.bursts == m.s.bursts);
    for (int i = 1; i < (1 << t.h); i++) {
        assert(a.ptr[i] == int(l.a[i].widths.size()) && a.rest[i] == 0 &&
               p.cursor[i] == t.a[i].n);
    }
    checks += n;
}
int main() {
    for (int h = 0; h <= 5; h++)
        for (int n = 1; n * max(h, 1) <= 13; n++) {
            for (int j = 0; j < (1 << (h * n)); j++) {
                V x(n);
                for (int i = 0; i < n; i++)
                    x[i] = (j >> (i * h)) & ((1 << h) - 1);
                auto t = Tree::encode(h, x);
                run<1, true>(t, x, 64);
                run<2, true>(t, x, 3);
                run<4, true>(t, x, 2);
                run<8, true>(t, x, 1);
            }
        }
    for (int i = 0; i < 720; i++) {
        int h = 1 + gen() % 10, n = 1 + gen() % 256;
        V x(n);
        for (int j = 0; j < n; j++)
            x[j] = j && gen() % 4 == 0 ? x[j - 1] : gen() % (1 << h);
        auto t = Tree::encode(h, x);
        run<2, true>(t, x, 1 + gen() % 64);
        run<3, true>(t, x, 2);
        run<5, true>(t, x, 63);
    }
    for (int h = 8; h <= 17; h += 3) {
        for (int u = 0; u < 8; u++) {
            int n = (1 << h) + 127;
            V x(n);
            for (int j = 0; j < n; j++) {
                int k = gen() % (1 << h);
                if (u == 1)
                    k = 0;
                if (u == 2)
                    k = j % (1 << h);
                if (u == 3)
                    k = (j % 2) * ((1 << h) - 1);
                if (u == 4)
                    k = (j / 64) % (1 << h);
                if (u == 5)
                    k = j && gen() % 84 ? x[j - 1] : k;
                if (u == 6)
                    k = gen() % 16;
                if (u == 7)
                    k = (j % 65 < 3 ? gen() : j / 128) % (1 << h);
                x[j] = k;
            }
            auto t = Tree::encode(h, x);
            run<3, false>(t, x, 64);
            run<4, false>(t, x, 5);
            run<7, false>(t, x, 53);
        }
    }
    cout << "cases " << cases << " audit " << audits << " words " << checks << " bits "
         << total.depth << " runs " << total.runs << " periods " << total.pieces << " batches "
         << total.bursts << " expiries " << total.events << " switch " << total.switches
         << " tear " << total.cut << " extra " << total.extra << " peak " << total.peak
         << " path_check " << total.inspected << endl;
}

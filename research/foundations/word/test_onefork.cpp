#include "onefork.hpp"
using namespace onefork;
int main() {
    mt19937_64 rng(522235);
    Stats st;
    long long pairs = 0, tests = 0, risky = 0, fast = 0, trace = 0;
    int maxprefix = 0, maxcycle = 0, maxn = 0;
    auto check = [&](int a, int m, int b, int k, int count) {
        Decoder t(a, m, b, k);
        pairs++;
        maxprefix = max(maxprefix, t.prefix);
        maxn = max(maxn, t.n);
        for (auto &c : t.cycles)
            maxcycle = max(maxcycle, int(c.seq.size()));
        auto one = [&](U x, int w, int start) {
            tests++;
            auto q = t.packed(x, w, start, &st), r = t.scalar(x, w, start);
            if (q != r) {
                cerr << a << "/" << m << " " << b << "/" << k << " x " << x << " w " << w
                     << " start " << start << " depth " << t.depth << "\n";
                cerr << q.a << " " << q.b << " " << q.accepted << " " << q.state << " vs "
                     << r.a << " " << r.b << " " << r.accepted << " " << r.state << "\n";
                abort();
            }
            if (!start && (m + k == 3 || (m == 2 && k == 2))) {
                pair<U, U> p;
                if (a == 0 && m == 1 && b == 2 && k == 2)
                    p = second_short(x, w);
                else if (b == 0 && k == 1 && a == 2 && m == 2)
                    p = second_short(x, w, true);
                else if (a == 0 && m == 2 && b == 1 && k == 2)
                    p = both_two(x, w);
                else
                    return;
                fast++;
                assert(p.first == q.a && p.second == q.b);
            }
        };
        if (count < 0) {
            for (int w = 1; w <= 9; w++)
                for (int j = 0; j < 1 << w; j++)
                    for (int s = 0; s < t.n; s++)
                        one(j, w, s);
        }
        for (int i = 0; i < abs(count); i++) {
            int w = 1 + rng() % 64;
            one(rng(), w, rng() % t.n);
            // Long valid traces, sometimes ending inside a word or mutating.
            U x = 0;
            for (int j = 0; j < 64;) {
                bool sec = rng() & 1;
                int d = sec ? k : m, y = sec ? b : a;
                for (int z = d - 1; z >= 0 && j < 64; z--, j++)
                    x |= U(y >> z & 1) << j;
            }
            one(x, 64, 0);
            one(x ^ (U(1) << (rng() % 64)), 64, 0);
            trace++;
        }
        for (auto &c : t.cycles) {
            int s = c.seq.front() / t.n;
            U x = 0;
            for (int i = 0; i < 64; i++) {
                int j = c.seq[i % c.seq.size()];
                int z = t.step[j];
                int bit = t.dest(t.next[j / t.n][0]) == z / t.n &&
                                  t.dest(t.next[j % t.n][0]) == z % t.n
                              ? 0
                              : 1;
                x |= U(bit) << i;
            }
            risky++;
            one(x, 64, s);
            for (int i = 0; i < 3; i++)
                one(x ^ (U(1) << (rng() % 64)), 64, s);
        }
    };
    for (int m = 1; m <= 4; m++)
        for (int a = 0; a < 1 << m; a++)
            for (int k = 1; k <= 4; k++)
                for (int b = 0; b < 1 << k; b++)
                    if ((a >> max(m - k, 0)) != (b >> max(k - m, 0)))
                        check(a, m, b, k, -5);
    for (int n = 1; n <= 20; n++)
        for (int k = 1; k <= 20; k++)
            for (int i = 0; i < 10; i++) {
                int a = rng() & low(n), b = rng() & low(k);
                if (i == 0) {
                    a = 0;
                    b = 1;
                }
                if (i == 1) {
                    a = 0;
                    b = 0;
                }
                if (i == 2) {
                    a = low(n);
                    b = low(k);
                }
                if (i == 3) {
                    a = low(n) >> 1;
                    b = low(k) >> 1;
                }
                if ((a >> max(n - k, 0)) == (b >> max(k - n, 0)))
                    b ^= 1 << (k - 1);
                check(a, n, b, k, 6);
            }
    check(0, 1, 2, 2, 10000);
    check(2, 2, 0, 1, 10000);
    check(0, 2, 1, 2, 10000);
    cout << "pairs " << pairs << " tests " << tests << " cycles " << risky << " fast " << fast
         << " traces " << trace << "\n";
    cout << "max_prefix " << maxprefix << " max_cycle " << maxcycle << " max_states " << maxn
         << " calls " << st.calls << " window_steps " << st.window << " phases " << st.tries
         << "\n";
    cout << "ambiguous " << st.amb << " starts " << st.carries << " live_ambiguous " << st.live
         << "\n";
}

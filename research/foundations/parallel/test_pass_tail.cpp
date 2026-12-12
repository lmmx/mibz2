#include "pass_tail.hpp"
using namespace pass_tail;
mt19937_64 g(32092622122ULL);
Stats st;
long long inputs = 0, cases = 0, covered = 0, labels = 0, asked = 0, circ = 0;
void test(int u, Bits gone, const Bits &watch, const V &caps) {
    if (u)
        mark(gone, u - 1);
    int n = 0;
    each(gone, [&](int) { n++; });
    Result a(n);
    deque<int> q;
    V time(n);
    for (int i = 0; i < n; i++)
        q.push_back(i);
    for (int r = 0; r < u; r++) {
        auto i = q.front();
        q.pop_front();
        if (bit(watch, r)) {
            a.ask(i, r, time[i]);
            asked++;
        }
        if (bit(gone, r))
            a.finish(i, r, time[i]);
        else {
            time[i]++;
            q.push_back(i);
        }
    }
    assert(q.empty());
    inputs++;
    labels += n;
    circ += u;
    for (int c : caps) {
        auto z = solve(u, gone, watch, c);
        assert(z.ends == a.ends && z.hits == a.hits);
        st.add(z.st);
        cases++;
        covered += u;
        assert(z.st.pop <= 4 * z.st.leaves);
        assert(z.st.grid * 64 <= 2LL * u + 64 * z.st.rows);
    }
}
int main() {
    test(0, {}, {}, {0, 3});
    for (int n = 1; n <= 8; n++)
        for (int x = 0; x < (1 << (n - 1)); x++)
            for (int y = 0; y < (1 << n); y++)
                test(n, Bits{U(x)}, Bits{U(y)}, {0, 1, 3, 12});
    for (int it = 0; it < 1000; it++) {
        int n = 1 + g() % 4096;
        Bits a = blank(n), b = blank(n);
        int x = g() % 1000, y = g() % 1000;
        for (int i = 0; i < n; i++) {
            if (int(g() % 1000) < x)
                mark(a, i);
            if (int(g() % 1000) < y)
                mark(b, i);
        }
        test(n, a, b, {0, int(g() % 9), 65});
    }
    for (int i = 0; i < 9; i++) {
        int n = 900000;
        Bits a = blank(n), b = blank(n);
        for (int j = 0; j < n; j++) {
            bool die = i == 1   ? j >= n - 128
                       : i == 2 ? j % 973 == 0
                       : i == 3 ? j % 65000 == 0
                       : i == 4 ? j % 64 == 0
                       : i == 5 ? j % 27 == 0
                       : i == 6 ? j % 11 == 0
                       : i == 7 ? j % 169 == 1
                       : i == 8 ? j > n - 128000 && j % 7 == 2
                                : false;
            bool ask = i < 2 || i == 4 || i == 6 ? true
                       : i == 2                  ? j % 19519 == 0
                       : i == 7                  ? false
                                                 : g() % 17 == 0;
            if (die)
                mark(a, j);
            if (ask)
                mark(b, j);
        }
        test(n, a, b, {0, 2, 71, 900000});
    }
    cout << "input " << inputs << " positions " << circ << " labels " << labels << " asks "
         << asked << " checks " << cases << " visited " << covered << "\n";
    cout << "prefix " << st.prefix << " skipped " << st.skipped << " tail " << st.leaves
         << " maps " << st.maps << " pieces " << st.pieces << "\n";
    cout << "epochs " << st.epochs << " bases " << st.pop << " retained " << st.rows
         << " words " << st.grid << " histories " << st.patterns << " tiles " << st.tiles
         << " tail_asks " << st.seen << " all_asks " << st.asks << "\n";
}

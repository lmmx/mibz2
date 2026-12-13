#include "phase.hpp"
using namespace phase;
struct Counter {
    I letters = 0, words = 0, raw = 0, hot = 0, bad = 0, special = 0, in = 0, tri = 0,
      cycles = 0;
    array<I, 21> hist{}, truth{};
};
constexpr int checkpoints[] = {0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 24, 32, 48, 64, 128};
Counter c[2][size(checkpoints)];
void measure(const Header &h, int t, int i, int j, int mode) {
    auto &a = h.t[t];
    int s = h.position[i], b = h.position[j], n = b - s;
    V f(n), prefix(n + 1);
    Y live(n, 1), next(n), real(n);
    for (int k = i; k < j; k++)
        real[h.position[k] - s] = 1;
    for (int k = 0; k < n; k++)
        f[k] = min(n, k + len(a.load(h.data, s + k)));
    int r = 0;
    for (int h = 0; h <= checkpoints[size(checkpoints) - 1]; h++) {
        if (h == checkpoints[r]) {
            auto &y = c[mode][r++];
            for (int x = 0; x < n; x++)
                prefix[x + 1] = prefix[x] + live[x];
            bool bad = false;
            int last = -1;
            for (int k = 0; k < n; k++) {
                assert(!real[k] || live[k]);
                if (!live[k])
                    continue;
                assert(f[k] == n || live[f[k]]);
                int v = prefix[f[k]] - prefix[k];
                assert(1 <= v && v <= a.width);
                y.hist[v]++;
                y.truth[v] += real[k];
                y.hot++;
                if (v > 5) {
                    bad = true;
                    y.bad++;
                    y.special += real[k];
                    y.cycles += k / 64 != last;
                    last = k / 64;
                }
            }
            y.in += bad;
            y.words += (n + 63) / 64;
            y.raw += n;
            y.letters += j - i;
            y.tri++;
        }
        if (r == int(size(checkpoints)))
            break;
        fill(next.begin(), next.end(), 0);
        next[0] = 1;
        for (int k = 0; k < n; k++)
            if (live[k] && f[k] < n)
                next[f[k]] = 1;
        swap(live, next);
    }
}
int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    visit(argv[1], cin, [&](const Header &h) {
        for (int i = 0; i < h.size() - 1;) {
            int t = h.sel[i / 50], j = i + 1;
            while (j < h.size() - 1 && h.sel[j / 50] == t)
                ++j;
            measure(h, t, i, j, h.n > 500000);
            i = j;
        }
    });
    cout << "large,h,symbols,bits,stretches,with_long,tiles,long_tiles,kept,long,true_long";
    for (int i = 1; i <= 20; i++)
        cout << ",J" << i;
    for (int i = 1; i <= 20; i++)
        cout << ",T" << i;
    cout << '\n';
    for (int j : {0, 1})
        for (int i = 0; i < int(size(checkpoints)); i++) {
            auto &m = c[j][i];
            cout << j << ',' << checkpoints[i] << ',' << m.letters << ',' << m.raw << ','
                 << m.tri << ',' << m.in << ',' << m.words << ',' << m.cycles << ',' << m.hot
                 << ',' << m.bad << ',' << m.special;
            for (int i = 1; i <= 20; i++)
                cout << ',' << m.hist[i];
            for (int i = 1; i <= 20; i++)
                cout << ',' << m.truth[i];
            cout << '\n';
        }
}

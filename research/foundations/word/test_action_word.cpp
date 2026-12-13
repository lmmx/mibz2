#include "action_word.hpp"
using namespace action;
mt19937_64 rng(155);
long long checked = 0;
template <int K> void validate(const Map<K> &x, const Map<K> &p) {
    for (int a = 0; a < K; a++) {
        int v = a;
        for (int t = 0; t < 64; t++) {
            int next = -1;
            for (int j = 0; j < K; j++)
                if ((x[v][j] >> t) & 1) {
                    assert(next < 0);
                    next = j;
                }
            assert(next >= 0);
            for (int j = 0; j < K; j++)
                if (bool((p[a][j] >> t) & 1) != (next == j)) {
                    cerr << "error K " << K << " step " << t << " from " << a << " after " << v
                         << " expected " << next << endl;
                    abort();
                }
            v = next;
            checked++;
        }
    }
}
template <int K> void sequences() {
    int n = 1;
    for (int i = 0; i < K; i++)
        n *= K;
    for (int z = 0; z < n * n + 10000; z++) {
        Map<K> a{};
        for (int i = 0; i < 64; i++) {
            array<int, K> b;
            iota(b.begin(), b.end(), 0);
            if (z < n * n) {
                int q = (i & 1) ? z % n : z / n;
                for (auto &v : b) {
                    v = q % K;
                    q /= K;
                }
            } else {
                shuffle(b.begin(), b.end(), rng);
                if ((z % 3 == 1 && i == z % 64) || z % 3 == 2)
                    for (auto &v : b)
                        v = rng() % K;
            }
            for (int j = 0; j < K; j++)
                a[j][b[j]] |= U(1) << i;
        }
        validate<K>(a, all<K>(a));
    }
    cout << "maps " << K << " " << n * n + 10000 << "\n";
}
template <int K> void jumps() {
    int n = 1;
    for (int i = 0; i < 6; i++)
        n *= K + 1;
    for (int z = 0; z < n + 10000; z++) {
        Map<K> a{};
        Label<K + 1> j{};
        int q = z;
        for (int i = 0; i < 64; i++) {
            int d;
            if (z >= n)
                d = rng() % (K + 1);
            else if (i >= 6)
                d = (z & 1) ? K : 0;
            else {
                d = q % (K + 1);
                q /= K + 1;
            }
            j[d] |= U(1) << i;
            for (int s = 0; s < K; s++)
                a[s][d ? (s ? s - 1 : d - 1) : s] |= U(1) << i;
        }
        validate<K>(a, countdown<K>(j));
    }
    cout << "jumps " << K << " " << n + 10000 << "\n";
}
int main() {
    sequences<2>();
    sequences<3>();
    sequences<4>();
    jumps<2>();
    jumps<3>();
    jumps<4>();
    jumps<5>();
    cout << "prefix_images " << checked << "\n";
}

#include "unary.hpp"
long long cases = 0, hops = 0, other = 0, cells = 0;
void check(const vector<Byte> &a, int s, int w, int k) {
    unary::Index z(a, s, w, k);
    vector<int> f = standard(a), freq(s);
    for (int i = 0; i < int(a.size()); i++) {
        int c = a[i], r = (i * 13 + 5) % s;
        assert(z.forward(i) == f[i]);
        assert(z.back(f[i]) == i);
        assert(z.rank(i, c) == freq[c] && z.select(c, freq[c]) == i);
        freq[c]++;
        assert(z.rank(i + 1, r) == freq[r]);
        hops++;
        other++;
    }
    for (int i = 0; i < s; i++) {
        assert(z.rank(a.size(), i) == freq[i]);
        assert(z.rank(0, i) == 0);
        other += 2;
    }
    cases++;
    cells += z.F * s;
}
int main(int argc, char **) {
    ios::sync_with_stdio(false);
    if (argc > 1) {
        Block b;
        while (b.read(cin)) {
            vector<Byte> a;
            for (auto r : b.runs)
                a.push_back(r.a);
            check(a, 256, 128, 16);
        }
    } else {
        for (int s : {1, 2, 3, 4}) {
            for (int n = 1, m = s; n <= 11 && m < 16000; n++, m *= s) {
                for (int x = 0; x < m; x++) {
                    vector<Byte> a(n);
                    int v = x;
                    for (auto &c : a)
                        c = v % s, v /= s;
                    for (auto [w, k] :
                         vector<pair<int, int>>{{1, 1}, {4, 2}, {5, 5}, {6, 1}, {16, 4}})
                        check(a, bit_ceil(unsigned(s)), w, k);
                }
            }
        }
        mt19937 rng(1234567);
        for (int s = 1; s <= 256; s *= 2) {
            for (int z = 0; z < 52; z++) {
                int k = 1 + rng() % 64, w = k * (1 + rng() % 19), n = 1 + rng() % 5131;
                vector<Byte> a(n);
                for (int i = 0; i < n; i++)
                    a[i] = z % 4 == 0 ? s - 1 : z % 4 == 1 ? (i / 67) % s : rng() % s;
                check(a, s, w, k);
            }
        }
    }
    cout << "cases " << cases << " routes " << hops << " extra ranks " << other << " cells "
         << cells << endl;
}

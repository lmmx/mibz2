#include <bits/stdc++.h>
using namespace std;
using U = uint64_t;
int L, H, a[21], last, number, tests, exceed;
void test(int h, int m, int g) {
    number++;
    int d = gcd(h, m);
    if (d == g)
        return;
    tests++;
    int z = 0, t[261][2];
    for (int i = 0, b = 1; i < h; i++) {
        int j = 2 * b - a[i];
        for (int u = 0; u < 2 * b; u++)
            t[z + u / 2][u % 2] = u < a[i] ? 0 : z + b + u - a[i];
        z += b;
        b = j;
    }
    // make a shortest-spine residual. Try random deterministic words
    // then full pair reducibility on failures.
    int f[10], w = 0;
    int j = 0;
    for (int i = 0; i < m; i++) {
        f[w++] = j;
        j = t[j][0];
    }
    uint32_t seed = 127412;
    for (int i = 0; i < 128 && w > g; i++) {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        for (int j = 0; j < w; j++) {
            f[j] = t[f[j]][seed & 1];
            for (int k = 0; k < j; k++)
                if (f[k] == f[j]) {
                    f[j] = f[--w];
                    j--;
                    break;
                }
        }
    }
    if (w <= g)
        return;
    unsigned char mark[270][270] = {};
    bool change = true;
    while (change) {
        change = false;
        for (int x = z - 1; x >= 0; x--)
            for (int y = x + 1; y < z; y++) {
                if (mark[x][y])
                    continue;
                for (int u : {0, 1}) {
                    int p = t[x][u], q = t[y][u];
                    if (p == q || mark[p][q]) {
                        mark[x][y] = mark[y][x] = 1;
                        change = true;
                        break;
                    }
                }
            }
    }
    j = 0;
    for (int i = 0; i < m; i++) {
        if (i % g == 0 && j && !mark[0][j]) {
            cout << "FAIL ";
            for (int k = 0; k < h; k++)
                cout << a[k] << ",";
            cout << " m " << m << " g " << g << " offset " << i << endl;
            exit(0);
        }
        j = t[j][0];
    }
    exceed++;
}
void rec(int i, int b, int m, int g, int rem) {
    if (i >= H || 2 * b > rem)
        return;
    int t = 2 * b;
    for (int k = 0; k <= min(t, rem - t); k++) {
        a[i] = t - k;
        int u = m ? m : (t > k ? i + 1 : 0);
        int v = t > k ? gcd(g, i + 1) : g;
        if (u && u == 1)
            continue;
        if (k == 0)
            test(i + 1, u, v);
        else
            rec(i + 1, k, u, v, rem - (t - k));
    }
}
int main(int argc, char **argv) {
    H = atoi(argv[1]);
    L = atoi(argv[2]);
    rec(0, 1, 0, 0, L);
    cout << H << " " << L << " " << number << " " << tests << " " << exceed << endl;
}

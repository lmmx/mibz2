#include "contour.hpp"

using namespace orbit;
long long checked = 0, valid = 0, cells = 0, repeat = 0, defect = 0, cycles = 0, packed = 0;
int largest = 0, depth = 0;
void test(int n, const vector<Box> &v) {
    checked++;
    Tour t(n, v);
    vector<int> next(n, -1), val(n, -1);
    for (auto [x, d, w] : v)
        for (int i = 0; i < w; i++) {
            assert(next[x + i] < 0);
            next[x + i] = d + i;
        }
    bool ok = true;
    for (int i = 0; i < n; i++)
        if (next[i] < 0)
            val[i] = (i * 49 + 7) % 256;
    for (int i = 0; i < n; i++)
        if (val[i] < 0) {
            int j = i;
            while (val[j] == -1) {
                val[j] = -2;
                j = next[j];
            }
            if (val[j] < 0) {
                ok = false;
                break;
            }
            for (int k = i; val[k] < 0; k = next[k])
                val[k] = val[j];
        }
    assert(ok == t.resolves());
    if (!ok) {
        defect += t.valid;
        return;
    }
    vector<Byte> out(2 * n, 0);
    dye::Paint h(2 * n);
    for (auto [x, w] : t.root)
        for (int j = x; j < x + w; j++)
            h.src.push_back(val[j]);
    dye::Layout l;
    h.layout = &l;
    t.generate(h);
    Cover cv(h, l);
    auto one = cv.execute<true>(h);
    spell<true>(h, out.data());
    for (int i = 0; i < n; i++)
        assert(one[i] == val[i] && out[i] == val[i] && out[n + i] == val[i]);
    valid++;
    cells += n;
    packed += t.a.size();
    cycles += h.m.cycle;
    repeat += h.m.turn;
    largest = max(largest, n);
    depth = max(depth, int(h.stat.levels));
}
int main() {
    for (int n = 1; n <= 6; n++) {
        int t = 1;
        for (int i = 0; i < n; i++)
            t *= n + 1;
        for (int m = 0; m < t; m++) {
            vector<Box> v;
            int q = m;
            for (int i = 0; i < n; i++) {
                int d = q % (n + 1);
                q /= n + 1;
                if (d == n)
                    continue;
                if (!v.empty() && v.back().x + v.back().w == i && v.back().d + v.back().w == d)
                    v.back().w++;
                else
                    v.push_back({i, d, 1});
            }
            test(n, v);
        }
    }
    mt19937 rng(55980);
    for (int k = 0; k < 30000; k++) {
        int n = 2 + rng() % 242, m = 1 + rng() % 35;
        vector<Box> v;
        for (int i = 0; i < n;) {
            int w = min(n - i, 1 + int(rng() % m));
            if (rng() % 4 || i) {
                int a = rng() % (n + 1 - w);
                if (k % 3 == 0)
                    a = i ? rng() % i : 0;
                if ((rng() & 7) && a != i)
                    v.push_back({i, a, w});
            }
            i += w;
        }
        shuffle(v.begin(), v.end(), rng);
        test(n, v);
    }
    for (int n : {2, 3, 17, 99, 405, 1000, 3129, 10000})
        for (int j = 1; j < n && j < 40; j++)
            if (gcd(n, j) == 1) {
                vector<Box> v;
                if (n - j > 1)
                    v.push_back({1, 1 + j, n - j - 1});
                v.push_back({n - j, 0, j});
                test(n, v);
            }
    for (int n : {5, 100, 1024, 9741}) {
        vector<Box> v;
        for (int i = 1; i < n; i++)
            v.push_back({i, 0, 1});
        test(n, v);
    }
    assert(!Tour(8, {{0, 4, 4}, {2, 5, 2}}).resolves());
    assert(!Tour(8, {{5, 7, 3}}).resolves());
    cout << "checked " << checked << " valid " << valid << " cyclic_after_basic " << defect
         << " slots " << cells << " intervals " << packed << " cycles " << cycles << " repeats "
         << repeat << " largest " << largest << " levels " << depth << endl;
}

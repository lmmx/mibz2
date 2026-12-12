#include "checks.hpp"

using namespace valley;
using grid::nexts;
long long orders = 0, checks = 0, points = 0, steady = 0, states = 0, counted = 0, loops = 0,
          vol = 0, mixed = 0, mixedtest = 0, spins = 0;
int height = 0;
void test(const vector<int> &h, const mono::Order &o, int p) {
    Witness x(o, p);
    x.strict = true;
    zeros::Sweep s(o, x);
    x.audit(s);
    if (s.report.two) {
        if (!mixed) {
            cerr << "first partial re-entry step";
            for (int j : h)
                cerr << ' ' << j;
            cerr << " widths";
            for (auto a : o.a)
                cerr << ' ' << a.w;
            cerr << " cut " << p << endl;
        }
        mixed += s.report.two;
        mixedtest++;
    }
    spins += s.report.borrowed;
    checks++;
    points += o.n;
    steady += x.equal;
    states += s.stat.vertices;
    counted += s.stat.contacts;
    loops += s.report.roots;
    vol += s.stat.mass;
    height = max(x.depth, height);
}
mono::Order make(const vector<int> &h, const vector<int> &end) {
    int n = h.size();
    mono::Order o;
    o.n = n;
    int x = 0;
    for (int y : end) {
        int i = o.a.size();
        o.X.push_back(i);
        o.a.push_back({x, h[x], y + 1 - x, (i * 23 + y * 17) % 256 + 1});
        x = y + 1;
    }
    assert(x == n);
    o.Y = o.X;
    sort(o.Y.begin(), o.Y.end(), [&](int i, int j) { return o.a[i].y < o.a[j].y; });
    o.verify();
    return o;
}
void scan(const vector<int> &h) {
    orders++;
    int n = h.size();
    vector<int> forced, extra;
    for (int i = 0; i < n; i++) {
        if (i == n - 1 || h[i + 1] != h[i] + 1)
            forced.push_back(i);
        else
            extra.push_back(i);
    }
    for (int mask = 0; mask < (1 << int(extra.size())); mask++) {
        auto e = forced;
        for (int j = 0; j < int(extra.size()); j++)
            if (mask >> j & 1)
                e.push_back(extra[j]);
        sort(e.begin(), e.end());
        auto o = make(h, e);
        for (int i : o.X)
            if (o.a[i].w == 1)
                test(h, o, i);
    }
}
void all_grids() {
    for (int n = 1; n <= 8; n++) {
        vector<int> a(n);
        iota(a.begin(), a.end(), 0);
        do {
            scan(nexts(a));
        } while (next_permutation(a.begin() + 1, a.end()));
    }
    mt19937_64 rng(111);
    for (int n : {5, 13, 70, 193, 701, 1051, 3030}) {
        for (int j = 1; j < min(n, 37); j++)
            if (gcd(n, j) == 1) {
                vector<int> h(n);
                for (int i = 0; i < n; i++)
                    h[i] = (i + j) % n;
                for (int rep = 0; rep < 11; rep++) {
                    int p = rng() % n;
                    set<int> marks = {n - 1, n - j - 1, p};
                    if (p > 0)
                        marks.insert(p - 1);
                    for (int k = 0; k < rep; k++)
                        marks.insert(rng() % n);
                    auto o = make(h, {marks.begin(), marks.end()});
                    test(h, o, distance(marks.begin(), marks.find(p)));
                }
            }
    }
}
int main() {
    vector<int> mixedCase{7, 8, 9, 0, 1, 2, 3, 4, 5, 6};
    test(mixedCase, make(mixedCase, {0, 2, 5, 9}), 0);
    all_grids();
    for (int n = 3, j = 2; n < 900000;) {
        vector<int> h(n);
        for (int i = 0; i < n; i++)
            h[i] = (i + j) % n;
        test(h, make(h, {n - j - 1, n - 1}), 0);
        if (n - j > 1)
            test(h, make(h, {0, n - j - 1, n - 1}), 0);
        int q = n;
        n += j;
        j = q;
    }
    cout << "cases " << checks << " points " << points << " visits " << vol << " equal "
         << steady << " states " << states << " contacts " << counted << " cycles " << loops
         << " height " << height << " re-entries " << mixed << " in cases " << mixedtest
         << " cyclic legs " << spins << endl;
}

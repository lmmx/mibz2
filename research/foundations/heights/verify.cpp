#include "checks.hpp"

using namespace resume;
using grid::nexts;
long long orders = 0, cases = 0, checked = 0, slow = 0, partial = 0, jobs = 0, attached = 0;
template <int T> void check(const mono::Order &o, int p, const vector<Byte> &expected) {
    auto a = [&] {
        if constexpr (T == 1)
            return direct::acquire<T>(o, p);
        else
            return direct::checked<T>(o, p);
    }();
    Supply s{move(a)};
    auto attempt = [&](long long lim) {
        vector<Byte> out(o.n);
        Resolve<true, true> z(o.n, out.data());
        z.place(s);
        auto rep = resume::apply(z, lim);
        assert(out == expected);
        checked++;
        slow += !rep.fast;
        partial += rep.partial > 0;
        jobs += rep.jobs;
        attached += rep.commands;
        return rep.spent;
    };
    if (attempt(0)) {
        abort();
    }
    attempt(1);
    attempt(o.n / T);
    attempt(o.n / 3 + 3);
}
void test(const vector<int> &h, const mono::Order &o, int q) {
    vector<Byte> truth, x;
    for (auto e : o.a)
        x.insert(x.end(), e.w, e.label - 1);
    for (int i = 0, j = o.a[q].x; i < o.n; i++, j = h[j])
        truth.push_back(x[j]);
    reverse(truth.begin(), truth.end());
    cases++;
    check<1>(o, q, truth);
    check<8>(o, q, truth);
    check<16>(o, q, truth);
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
    for (int n = 34, j = 21; n <= 900000;) {
        vector<int> h(n);
        for (int i = 0; i < n; i++)
            h[i] = (i + j) % n;
        auto o = make(h, {0, n - j - 1, n - 1});
        test(h, o, 0);
        int k = n;
        n += j;
        j = k;
    }
    cout << "cases " << cases << " schedules " << checked << " slow " << slow
         << " interrupted after writes " << partial << " unfinished boxes " << attached
         << " jobs " << jobs << endl;
}

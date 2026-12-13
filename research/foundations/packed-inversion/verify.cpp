#include "marks.hpp"
#include <random>
#include <functional>
#include <string>
using namespace measure;

long long checked = 0, rowchecks = 0, marks_used = 0, spellings = 0;
struct Audit {
    vector<int> f, g;
    int n;
    const vector<Byte> &l;
    Audit(const Column &a, const vector<Byte> &v) : f(a.n), g(a.n), n(a.n), l(v) {
        iota(g.begin(), g.end(), 0);
        stable_sort(g.begin(), g.end(), [&](int i, int j) { return v[i] < v[j]; });
        for (int i = 0; i < n; i++)
            f[g[i]] = i;
        for (int i = 0; i < n; i++)
            assert(a.prefix(v[i], i) == f[i]);
    }
    int span(const Bits &j) const {
        int h = 0;
        each(j, [&](int x) {
            int t = f[x], d = 1;
            while (!bit(j, t)) {
                d++;
                t = f[t];
            }
            h = max(h, d);
        });
        return h;
    }
    void check(const Column &a, const Bits &j, int p, int d, bool allp = false) const {
        auto r = acquire(a, j, p, d);
        int m = r.d.size();
        for (int i = 0; i < m; i++) {
            int x = r.x[i], q = x;
            U k = 0;
            int z = 0;
            do {
                assert(z * a.b < 64);
                k |= U(l[q]) << (z * a.b);
                q = f[q];
                z++;
            } while (!bit(j, q));
            assert(r.d[i] == z && r.key[i] == k);
        }
        for (int i = 0; i < m; i++) {
            int x = r.x[i], q = x;
            do {
                q = g[q];
            } while (!bit(j, q));
            assert(r.x[r.y[i]] == q);
            if (allp || x == p) {
                if (x == p)
                    assert(r.start == i);
                int t = x;
                auto tmp = r.start;
                r.start = i;
                auto out = r.emit();
                r.start = tmp;
                for (int j = 0; j < n; j++) {
                    t = g[t];
                    assert(out[j] == l[t]);
                }
                spellings++;
            }
        }
        checked++;
        rowchecks += n;
        marks_used += m;
    }
};
void arbitrary_marks() {
    for (int d : {2, 3}) {
        vector<Byte> l;
        function<void()> rec = [&]() {
            int n = l.size();
            if (n) {
                Column a(l);
                Audit c(a, l);
                for (U mask = 1; mask < (U(1) << n); mask++) {
                    Bits j{mask};
                    c.check(a, j, countr_zero(mask), c.span(j), true);
                }
            }
            if (n < (d == 2 ? 8 : 6))
                for (int q = 0; q < d; q++) {
                    l.push_back(q);
                    rec();
                    l.pop_back();
                }
        };
        rec();
    }
    cout << "arbitrary " << checked << " rows " << rowchecks << " marks " << marks_used
         << " spellings " << spellings << endl;
}
Costs totals;
long long selections = 0;
int worst = 0;
void chosen(const vector<Byte> &l, int k, int p) {
    Column a(l);
    Audit c(a, l);
    Deterministic e(a, p, k);
    totals.add(e.t);
    selections++;
    assert(c.span(e.j) <= 2 * k && bit(e.j, p));
    assert(e.t.finite <= e.t.periodic && e.t.periodic <= a.n);
    assert(e.t.failures * k <= a.n);
    worst = max(worst, c.span(e.j));
    c.check(a, e.j, p, 2 * k);
    // Confirm periodic signs, depth and required sample positions directly on the orbit.
    if (k > 1) {
        auto step = [&](int x, int d) {
            while (d--)
                x = c.g[x];
            return x;
        };
        int finite = 0, hits = 0;
        for (int x = 0; x < a.n; x++) {
            int q = 0;
            for (int d = 1; d <= k; d++) {
                int t = x, u = step(x, d);
                bool ok = true;
                for (int i = d; i < 3 * k; i++) {
                    t = c.g[t];
                    u = c.g[u];
                    if (l[t] != l[u]) {
                        ok = false;
                        break;
                    }
                }
                if (ok) {
                    q = d;
                    break;
                }
            }
            assert(bool(q) == bit(e.periodic, x));
            if (!q)
                continue;
            if (a.n > 1024)
                continue;
            int t = step(x, 3 * k - q), u = step(x, 3 * k), d = 0;
            for (; d < a.n; d++) {
                t = c.g[t];
                u = c.g[u];
                if (l[t] != l[u])
                    break;
            }
            if (d < a.n) {
                finite++;
                if (d % k == 0) {
                    assert(bit(e.j, x));
                    hits++;
                }
            }
        }
        if (a.n <= 1024)
            assert(finite == e.t.finite && hits == e.t.periodic_marks);
    }
}
vector<Byte> forward(const vector<Byte> &v) {
    int n = v.size();
    vector<int> ids(n), cur(v.begin(), v.end()), r(n);
    iota(ids.begin(), ids.end(), 0);
    for (int h = 1; h < n; h += h) {
        auto key = [&](int x) { return pair{cur[x], cur[(x + h) % n]}; };
        stable_sort(ids.begin(), ids.end(), [&](int a, int b) { return key(a) < key(b); });
        int s = 0;
        for (int i = 0; i < n; i++) {
            if (i && key(ids[i]) != key(ids[i - 1]))
                s++;
            r[ids[i]] = s;
        }
        swap(cur, r);
    }
    vector<Byte> l;
    for (int i : ids)
        l.push_back(v[(i + n - 1) % n]);
    return l;
}
int main() {
    arbitrary_marks();
    for (int d : {2, 3}) {
        vector<Byte> l;
        function<void()> rec = [&]() {
            int n = l.size();
            if (n)
                for (int k : {2, 3, 4})
                    chosen(l, k, n / 2);
            if (n < (d == 2 ? 11 : 7))
                for (int q = 0; q < d; q++) {
                    l.push_back(q);
                    rec();
                    l.pop_back();
                }
        };
        rec();
    }
    mt19937 g(701);
    for (int trial = 0; trial < 320; trial++) {
        int b = 1 + g() % 8, k = 2 + g() % (16 / b - 1);
        vector<Byte> v(65 + g() % 800);
        for (auto &x : v)
            x = g() & low(b);
        chosen(v, k, g() % v.size());
        int q = 1 + g() % k;
        for (int i = q; i < int(v.size()); i++)
            if (g() % (6 * k))
                v[i] = v[i - q];
        chosen(forward(v), k, g() % v.size());
    }
    for (int k : {2, 3, 4, 5, 8, 16})
        for (int q = 1; q <= k; q++) {
            vector<Byte> v;
            for (int r = 0; r < 220; r++) {
                v.push_back(g() % 2);
                int w = 5 * k + g() % (10 * k);
                for (int t = 0; t < w; t++)
                    v.push_back(t % q == 0);
            }
            chosen(forward(v), k, 0);
            vector<Byte> u(970);
            u[0] = 1;
            for (int i = 1; i < int(u.size()); i++)
                u[i] = i % q != 0;
            u[929] ^= 1;
            chosen(forward(u), k, 1);
        }
    auto &t = totals;
    cout << "selected " << selections << " maxspan " << worst << " windows " << t.win
         << " endpoint " << t.endpoint << " periodic " << t.periodic << " finite " << t.finite
         << " marks " << t.periodic_marks << " failures " << t.failures << " heavy_layers "
         << t.heavy << " epochs " << t.epochs << " events " << t.events << endl;
    cout << "total " << checked << " rows " << rowchecks << " marks " << marks_used
         << " spellings " << spellings << endl;
}

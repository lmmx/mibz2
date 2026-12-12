#include "program.hpp"
using namespace bounded;
long long tests = 0, rounds = 0, total_path = 0, total_charge = 0, induced = 0, arrows = 0,
          halves = 0, cycles = 0;
struct Auditor {
    vector<int> f, e, old, eo, where;
    int account = 0;
    void init(const Order &o) {
        f.assign(o.n, -1);
        e.assign(o.n, -1);
        for (auto [x, y, w, l] : o.a)
            for (int j = 0; j < w; j++) {
                f[x + j] = y + j;
                if (j)
                    e[x + j] = y + j;
            }
    }
    static vector<pair<int, bool>> paths(const vector<int> &e) {
        vector<int> du(e.size());
        for (int v : e)
            if (v >= 0)
                du[v]++;
        vector<pair<int, bool>> v;
        for (int i = 1; i < int(e.size()); i++)
            if (!du[i]) {
                v.emplace_back(i, false);
                for (int j = i; j >= 0; j = e[j])
                    du[j] = -1;
            }
        for (int i = 1; i < int(e.size()); i++)
            if (du[i] >= 0) {
                v.emplace_back(i, true);
                for (int j = i; du[j] >= 0; j = e[j])
                    du[j] = -1;
            }
        return v;
    }
    void begin(const Order &o) {
        init(o);
        if (old.empty()) {
            for (auto [i, cycle] : paths(e))
                if (!cycle) {
                    int l = 0;
                    for (int j = i; j >= 0; j = e[j])
                        l++;
                    account += bit_width(unsigned(l - 1));
                    total_path++;
                }
            total_charge += account;
        }
        old = f;
        eo = e;
        where.resize(o.n);
        iota(where.begin(), where.end(), 0);
    }
    void accept(const Order &h, const vector<int> &use) {
        assert(use.size() == f.size() && use.front());
        vector<int> rho(use.size(), -1), r(use.size(), -1), now;
        for (int i = 0; i < int(f.size()); i++)
            if (use[i]) {
                r[i] = now.size();
                if (i && use[i - 1])
                    rho[i] = r[i];
                now.push_back(where[i]);
            }
        assert(h.n == int(now.size()));
        where = move(now);
        auto before = move(f), ed = move(e);
        init(h);
        for (int i = 0; i < int(before.size()); i++)
            if (use[i]) {
                int t = before[i];
                while (!use[t])
                    t = before[t];
                assert(f[r[i]] == r[t]);
                if (rho[i] < 0) {
                    assert(e[r[i]] < 0);
                    continue;
                }
                int v = ed[i];
                while (v >= 0 && rho[v] < 0)
                    v = ed[v];
                assert(e[r[i]] == (v < 0 ? -1 : rho[v]));
                arrows++;
            }
        induced++;
    }
    void filtered(const Order &o, const Order &h, int method) {
        vector<int> b(f.size(), 1);
        if (method == 0)
            for (int i = 0; i < int(f.size()); i++)
                b[i] = f[i] != i;
        if (method == 1) {
            vector<int> w(o.n);
            for (auto a : o.a)
                w[a.y] = a.w;
            for (auto a : o.a)
                if (a.x && w[a.x] == a.w)
                    fill(b.begin() + a.x, b.begin() + a.x + a.w, 0);
        }
        if (method == 2)
            for (auto a : o.a) {
                int l = max(a.x, a.y), r = min(a.x, a.y) + a.w;
                if (l < r)
                    fill(b.begin() + l, b.begin() + r, 0);
            }
        accept(h, b);
    }
    void section(const Order &, const Order &h, const Mask &mask) {
        vector<int> b(f.size());
        for (auto [l, r, x] : mask.keep)
            fill(b.begin() + l, b.begin() + r, 1);
        accept(h, b);
    }
    void done(const Order &h) {
        vector<int> used(old.size());
        for (int i : where)
            used[i] = 1;
        for (int i : where)
            assert(!used[old[i]]);
        int d = 0;
        for (auto [i, cycle] : paths(eo)) {
            int w = 0, s = 0, j = i;
            do {
                w++;
                s += used[j] && used[j - 1];
                j = eo[j];
            } while (j >= 0 && j != i);
            if (cycle) {
                assert(2 * s <= w);
                cycles++;
            } else {
                assert(2 * s <= w + 1);
                d += w > 1;
                halves++;
            }
        }
        account -= d;
        assert(account >= 0);
        assert(2 * h.n <= int(old.size()));
        rounds++;
    }
};
void check(const Order &o, int p) {
    vector<int> f(o.n), x(o.n);
    for (auto [a, b, w, l] : o.a)
        for (int j = 0; j < w; j++) {
            f[b + j] = a + j;
            x[a + j] = l - 1;
        }
    vector<Byte> want;
    int u = p;
    for (int i = 0; i < o.n; i++) {
        u = f[u];
        want.push_back(x[u]);
    }
    Program<Auditor> a(o, p);
    assert(a.emit() == want);
    tests++;
}

void all(const Order &o) {
    for (int p = 0; p < o.n; p++)
        check(o, p);
}
int main() {
    for (int alphabet : {2, 3}) {
        vector<int> v;
        function<void()> build = [&]() {
            if (!v.empty()) {
                vector<Run> r;
                for (int a : v) {
                    if (r.empty() || r.back().a != a)
                        r.push_back({a, 1});
                    else
                        r.back().w++;
                }
                all(Order::initial(r));
            }
            if (v.size() < (alphabet == 2 ? 11u : 8u))
                for (int a = 0; a < alphabet; a++) {
                    v.push_back(a);
                    build();
                    v.pop_back();
                }
        };
        build();
        cout << "column " << alphabet << " cumulative " << tests << endl;
    }
    for (int n = 1; n <= 7; n++) {
        vector<int> v(n);
        iota(v.begin(), v.end(), 0);
        do {
            Order z;
            z.n = n;
            for (int i = 0; i < n; i++) {
                z.X.push_back(i);
                z.a.push_back({i, v[i], 1, (i * i + n) % 5 + 1});
            }
            z.Y = z.X;
            sort(z.Y.begin(), z.Y.end(), [&](int a, int b) { return v[a] < v[b]; });
            all(z);
            // Merge the same permutation into maximal translations, now with a letter per
            // translation.
            Order k;
            k.n = n;
            for (int i = 0; i < n;) {
                int j = i + 1;
                while (j < n && v[j] == v[i] + j - i)
                    j++;
                k.X.push_back(k.a.size());
                k.a.push_back({i, v[i], j - i, (i * j + n) % 7 + 1});
                i = j;
            }
            k.Y = k.X;
            sort(k.Y.begin(), k.Y.end(), [&](int a, int b) { return k.a[a].y < k.a[b].y; });
            all(k);
        } while (next_permutation(v.begin(), v.end()));
    }
    cout << "permutation cumulative " << tests << endl;
    mt19937 rng(21931);
    for (int i = 0; i < 500; i++) {
        Order z;
        int n = 1 + rng() % 60;
        for (int j = 0; j < n; j++) {
            int w = 1 + rng() % 200;
            z.X.push_back(j);
            z.a.push_back({z.n, -1, w, 1 + int(rng() % 256)});
            z.n += w;
        }
        z.Y = z.X;
        shuffle(z.Y.begin(), z.Y.end(), rng);
        int t = 0;
        for (int q : z.Y) {
            z.a[q].y = t;
            t += z.a[q].w;
        }
        for (int p : {0, z.n - 1, int(rng() % z.n)})
            check(z, p);
    }
    for (int n : {17, 1003, 99999, 900000})
        for (int h : {1, 2, 5, 11, 133, 5555, 445711})
            if (h < n) {
                vector<Run> v = {{1, h}, {0, n - h}};
                for (int p : {0, 1, h - 1, h, n / 2, n - 1})
                    check(Order::initial(v), p);
            }
    cout << "tested " << tests << " rounds " << rounds << " paths " << total_path << " charge "
         << total_charge << " induced " << induced << " arrows " << arrows << " halves "
         << halves << " cycles " << cycles << endl;
}

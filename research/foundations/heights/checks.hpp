#pragma once
#include "payload.hpp"

namespace valley {
struct Register {
    vector<pair<int, int>> path;
    int pull(int h) {
        int z = 0;
        while (!path.empty() && path.back().first > h) {
            int x = path.back().second;
            z = max(x, z) + (x == z);
            path.pop_back();
        }
        return z;
    }
    void put(int h) {
        int x = pull(h);
        path.emplace_back(h, x);
    }
    int finish() { return pull(-1); }
};
struct MultiRegister {
    struct Entry {
        int height, largest = 0, second = 0;
        void add(int x) {
            if (x > largest)
                swap(largest, x);
            second = max(second, x);
        }
    };
    vector<Entry> path;
    int pull(int h) {
        int z = 0;
        while (!path.empty() && path.back().height > h) {
            auto &v = path.back();
            v.add(z);
            z = max(v.largest, 1 + v.second);
            path.pop_back();
        }
        return z;
    }
    void put(int h) {
        int x = pull(h);
        if (path.empty() || path.back().height < h)
            path.push_back({h});
        path.back().add(x);
    }
    int finish() { return pull(-1); }
};
struct Witness {
    int n, r;
    bool strict = false;
    vector<int> lives;
    vector<int> name, d, t, step, off, fringe, multi, active;
    int at(int j) const { return j >= n ? j - n : j < 0 ? j + n : j; }
    long long volume = 0;
    int equal = 0, depth = 0;
    explicit Witness(const mono::Order &o, int p)
        : n(o.n), r(o.a.size()), name(n), d(n), t(r, -1), step(r), off(r), fringe(r), multi(r),
          active(n) {
        vector<int> owner(n, -1), h(n);
        for (int i = 0; i < r; i++) {
            auto x = o.a[i];
            for (int k = 0; k < x.w; k++) {
                owner[x.x + k] = i;
                h[x.x + k] = x.y + k;
            }
        }
        lives.assign(r, 0);
        int x = o.a[p].x + o.a[p].w - 1, start = x, j = p, last = 0;
        Register c;
        MultiRegister a;
        for (int i = 0; i < n; i++) {
            active[i] = i;
            int b = owner[x];
            auto e = o.a[b];
            name[i] = b;
            d[i] = e.x + e.w - 1 - x;
            if (!d[i]) {
                assert(t[b] < 0);
                t[b] = i;
                if (i) {
                    off[j] = b;
                    step[j] = i - last;
                    fringe[b] = c.finish();
                    multi[b] = a.finish();
                }
                j = b;
                last = i;
            } else
                c.put(d[i]), a.put(d[i]);
            x = h[x];
        }
        off[j] = p;
        step[j] = n - last;
        fringe[p] = c.finish();
        multi[p] = a.finish();
        assert(x == start);
    }
    void hit(int start, int len, int direction, Hit a) const {
        if (!len) {
            assert(a.mark < 0);
            return;
        }
        assert(len > 0 && a.mark >= 0 && a.step > 0 && a.step <= len);
        int x = at(start + direction * a.step);
        assert(name[x] == a.mark && d[x] == a.height && d[x] > 0);
        for (int k = 1; k <= len; k++)
            assert(d[at(start + direction * k)] >= a.height);
    }
    void operator()(const Layer &g) {
        g.audit();
        depth++;
        vector<int> newId(r, -1), count(g.n);
        for (int i = 0; i < g.n; i++) {
            Node u = g.v[i];
            newId[u.mark] = i;
            auto f = g.F.a[i], b = g.B.a[i];
            int first = t[u.mark];
            int last = 0;
            for (int j = 1; j < f.len; j++)
                if (!d[at(first + j)])
                    last = j;
            assert(last == u.span && t[u.tail] == at(first + last));
            hit(t[u.tail], f.len - last - (f.rise == 0), 1, u.up);
            if (b.w)
                hit(first, b.len, -1, u.down);
        }
        int L = active.size();
        volume += L;
        vector<int> next;
        for (int j = 0; j < L; j++) {
            int p = active[j ? j - 1 : L - 1], x = active[j],
                y = active[j + 1 == L ? 0 : j + 1];
            int i = newId[name[x]], k = newId[name[y]];
            assert(min(i, k) >= 0 && d[x] < g.v[i].width);
            count[i]++;
            auto e = d[x] <= d[y] ? g.F.a[i] : g.B.a[k];
            assert(e.to == (d[x] <= d[y] ? k : i) && e.rise == abs(d[x] - d[y]));
            assert(min(d[x], d[y]) < e.w);
            assert(e.len == (y > x ? y - x : n + y - x));
            if (d[p] > d[x] && d[x] <= d[y]) {
                if (strict) {
                    int q = (j + 1) % L;
                    while (d[active[q]] == d[x])
                        q = (q + 1) % L;
                    if (d[active[q]] < d[x])
                        continue;
                }
                next.push_back(x);
                if (!d[x])
                    lives[name[x]]++;
            }
        }
        for (int i = 0; i < g.n; i++)
            assert(count[i] == g.v[i].width);
        assert(2 * next.size() <= active.size());
        equal += g.n == int(g.B.order.size());
        active.swap(next);
    }
    void audit(const Scheme &s) const {
        assert(active.empty() && s.C == off && s.b == step && s.life == lives &&
               s.life == (strict ? multi : fringe));
        assert(volume == s.stat.mass && volume < 2LL * n);
        for (int i = 0; i < r; i++)
            hit(t[i], s.b[i] - 1, 1, s.best[i]);
        assert(s.stat.vertices == r + accumulate(s.life.begin(), s.life.end(), 0LL));
        assert(s.stat.contacts == 2 * s.stat.vertices - r);
    }
};
} // namespace valley

namespace lamp {
template <int T, class Method = Word<T>> struct Inspect : Method {
    using G = Element<T>;
    using U = typename G::U;
    Witness names;
    vector<U> m;
    Inspect(const mono::Order &o, int p) : Method(o), names(o, p), m(o.n + 1) {
        names.strict = true;
        for (int i = 0; i < o.n; i++)
            m[i + 1] = m[i] ^ (U(o.a[names.name[i]].label - 1) << (8 * (i % T)));
    }
    U read(int a, int w) const {
        int n = names.n;
        if (a < 0)
            a += n;
        assert(0 <= a && a < n && 0 <= w && w <= n);
        int b = min(n, a + w);
        U x = G::shift(m[a] ^ m[b], -a);
        if (b < a + w)
            x ^= G::shift(m[a + w - b], b - a);
        return x;
    }
    void operator()(const Layer &g) {
        Method::operator()(g);
        for (int i = 0; i < g.n; i++) {
            auto u = g.v[i];
            auto d = g.F.a[i], e = g.B.a[i];
            int a = names.t[u.mark];
            assert(read(a, u.span) == this->stem[i]);
            assert(read(a, d.len) == this->F[i]);
            if (e.w)
                assert(read(a - e.len, e.len) == this->B[i]);
        }
        names(g);
    }
};

} // namespace lamp

namespace direct {
template <int T> closed::Reel checked(const mono::Order &o, int p, lamp::Count *out = nullptr) {
    lamp::Inspect<T, Word<T>> f(o, p);
    zeros::Sweep s(o, f);
    f.names.audit(s);
    if (out)
        *out = f.stats;
    return valley::form<T>(o, p, s, f.literal);
}
} // namespace direct

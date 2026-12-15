#pragma once
// Inverse of a wavelet tree via arbitrary last columns. Experimental code
// with at most 20 sublevels and a signed 32-bit position bound.
#include "data.hpp"
#include "../packed-inversion/measure.hpp"
namespace roulette {
using U = uint64_t;
using V = vector<int>;
using R = mt19937_64;
using measure::Bits;
using measure::extract;
using measure::low;
using measure::put;
using measure::take;
struct Work {
    long long bands = 0, peel = 0, through = 0, starting = 0, kept = 0, repair = 0, trials = 0,
              small = 0, matrix_words = 0, letters = 0, cells = 0, one = 0;
    int deepest = 0;
};
struct Tape {
    int n = 0;
    Bits b;
    int words() const { return (n + 63) / 64; }
    void push(U x, int k) {
        assert(k >= 0 && k <= 64);
        b.resize((n + k + 63) / 64);
        put(b, n, x & low(k), k);
        n += k;
    }
    void append(const Tape &x) {
        for (int j = 0; j < x.n; j += 64)
            push(x.b[j / 64], min(64, x.n - j));
    }
    void run(int v, int k) {
        for (int j = 0; j < k; j += 64)
            push(-U(v), min(64, k - j));
    }
    int ones() const {
        int z = 0;
        for (U x : b)
            z += popcount(x);
        return z;
    }
    int bit(int i) const { return measure::bit(b, i); }
    U first(int i, int k) const {
        assert(i + k <= n);
        return take(b, i, k);
    }
    void balanced(int k, R &gen, Work &w) {
        assert(n == 0 && k > 0);
        for (int j = 0; j < k; j += 64)
            push(gen(), min(64, k - j));
        int err = ones() - k / 2;
        w.repair += abs(err);
        uniform_int_distribution<int> sample(0, k - 1);
        while (err) {
            int j = sample(gen);
            w.trials++;
            if (bit(j) == (err > 0)) {
                b[j / 64] ^= U(1) << (j % 64);
                err += err > 0 ? -1 : 1;
            }
        }
    }
};
struct Tree {
    int h, r;
    vector<Tape> a;
    V cnt;
    explicit Tree(int h, int n) : h(h), r(n), a(1 << h), cnt(2 << h) {
        assert(0 <= h && h <= 20 && n >= 1);
        cnt[1] = r;
    }
    static Tree encode(int h, const V &x) {
        Tree t(h, int(x.size()));
        for (int i : x) {
            int p = 1;
            for (int j = h - 1; j >= 0; j--) {
                int d = (i >> j) & 1;
                t.a[p].push(d, 1);
                p = 2 * p + d;
                t.cnt[p]++;
            }
        }
        return t;
    }
    Tree group(int from, int d, V &base) const {
        assert(from >= 0 && from + d <= h);
        Tree t(d, r);
        t.cnt[1] = 0;
        for (int i = (1 << from); i < (2 << from); i++) {
            base[i] = t.cnt[1];
            int k = 0;
            for (int j = 1; j < (2 << d); j++) {
                if (j == (2 << k))
                    k++;
                int z = ((i - 1) << k) + j;
                t.cnt[j] += cnt[z];
                if (k < d)
                    t.a[j].append(a[z]);
            }
        }
        return t;
    }
    explicit Tree(int r, R &gen, Work &w) : Tree(bit_width(unsigned(r - 1)), r) {
        for (int j = 1; j < (1 << h); j++) {
            int k = cnt[j];
            assert(k);
            a[j].balanced(k, gen, w);
            cnt[2 * j] = k - k / 2;
            cnt[2 * j + 1] = k / 2;
        }
        for (int j = 1 << h; j < (2 << h); j++)
            assert(cnt[j] <= 1);
    }
    Tree restrict_to(Tape keep, Work &w) const {
        assert(keep.n == r);
        Tree t(h, keep.ones());
        vector<Tape> live(2 << h);
        live[1] = move(keep);
        for (int i = 1; i < (1 << h); i++) {
            auto &v = a[i];
            const Tape &k = live[i];
            assert(k.n == cnt[i] && k.n == v.n);
            auto &l = live[2 * i];
            auto &u = live[2 * i + 1];
            for (int j = 0; j < v.words(); j++) {
                U x = v.b[j], y = k.b[j], z = low(min(64, v.n - 64 * j)) ^ x;
                t.a[i].push(extract(x, y), popcount(y));
                l.push(extract(y, z), popcount(z));
                u.push(extract(y, x), popcount(x));
                w.matrix_words++;
            }
            assert(t.a[i].n == t.cnt[i]);
            t.cnt[2 * i] = l.ones();
            t.cnt[2 * i + 1] = u.ones();
        }
        return t;
    }
    V direct() const {
        V pos(r, 1), used(1 << h);
        for (int j = 0; j < h; j++)
            for (int &v : pos)
                v = 2 * v + a[v].bit(used[v]++);
        for (int &v : pos)
            v -= 1 << h;
        return pos;
    }
};
struct Alphabet {
    static constexpr int bits = 9;
    int code[6]{};
    struct Suffix {
        int count = 0, one = 0, depth = 0;
    };
    vector<Suffix> proper;
    Alphabet() {
        map<string, Suffix> names;
        for (int i = 0; i < 6; i++) {
            string v = "001";
            for (int j = 2; j >= 0; j--) {
                v.push_back(char('0' + ((i >> j) & 1)));
                v += '1';
            }
            assert(v.size() == bits);
            for (int j = 0; j < bits; j++) {
                int b = (v[j] == '1');
                code[i] |= b << (bits - 1 - j);
                if (j + 1 != bits) {
                    auto &u = names[v.substr(j + 1)];
                    u.count |= 1 << i;
                    u.one |= b << i;
                    u.depth = bits - j - 1;
                }
            }
        }
        for (auto &[_, x] : names)
            proper.push_back(x);
    }
};
inline const Alphabet alpha;
struct Binary {
    int p;
    Tape col;
    vector<Byte> bytes() const {
        vector<Byte> l(col.n);
        for (int i = 0; i < col.n; i++)
            l[i] = col.bit(i);
        return l;
    }
};
struct Pair {
    Tape lo, hi, component;
    int p = -1;
    Pair(const Tree &a, const Tree &b) {
        assert(a.r == b.r);
        build(a, 0, 0, 0);
        build(b, 1, 0, 0);
        assert(lo.n == a.r * (a.h + b.h + 2));
    }
    void build(const Tree &x, int sel, int path, int d) {
        if (d < x.h) {
            build(x, sel, path, d + 1);
            build(x, sel, path | (1 << d), d + 1);
        }
        int i = (1 << d) + path, n = x.cnt[i];
        if (d == x.h) {
            lo.run(0, n);
            hi.run(1, n);
            component.run(sel ^ 1, n);
        } else {
            if (!d && !sel)
                p = lo.n;
            lo.append(x.a[i]);
            hi.run(0, n);
            component.run(sel, n);
        }
    }
    int at(int i) const { return lo.bit(i) + 2 * hi.bit(i) + 3 * component.bit(i); }
    Binary binary() const {
        Binary u{p, {}};
        u.col.run(1, lo.n);
        for (auto h : alpha.proper) {
            for (int j = 0; j < lo.words(); j++) {
                U x = lo.b[j], y = hi.b[j], s = component.b[j], f = low(min(64, lo.n - 64 * j));
                U v[] = {~x & ~y & ~s, x & ~s, y & ~s, ~x & ~y & s, x & s, y & s};
                U z = 0, b = 0;
                for (int k = 0; k < 6; k++) {
                    if (h.count >> k & 1)
                        z |= v[k];
                    if (h.one >> k & 1)
                        b |= v[k];
                }
                z &= f;
                u.col.push(extract(b, z), popcount(z));
            }
        }
        assert(u.col.n == lo.n * alpha.bits);
        return u;
    }
    void audit(const Binary &u) const {
        vector<Byte> l(lo.n);
        for (int i = 0; i < lo.n; i++)
            l[i] = at(i);
        auto f = standard(l);
        auto t = u.bytes();
        auto g = standard(t);
        V seen(t.size());
        for (int i = 0; i < lo.n; i++) {
            int x = i;
            for (int j = 0; j < alpha.bits; j++) {
                assert(!seen[x]++ && t[x] == ((alpha.code[l[i]] >> j) & 1));
                x = g[x];
            }
            assert(x == f[i]);
        }
    }
};
struct Reader {
    // Output of a primary query in f orientation.
    Tape v;
    int pos = 0;
    template <class Oracle> explicit Reader(const Binary &u, Oracle &oracle) : v(oracle(u)) {
        assert(v.n == u.col.n);
    }
    int read(int h, int sel) {
        int y = 0;
        for (int i = 0; i < h; i++) {
            int code = v.first(pos, alpha.bits);
            int d = code == alpha.code[3 * sel + 1];
            assert(code == alpha.code[3 * sel + d]);
            y |= d << (sel ? i : h - 1 - i);
            pos += alpha.bits;
        }
        assert(v.first(pos, alpha.bits) == unsigned(alpha.code[3 * (sel ^ 1) + 2]));
        pos += alpha.bits;
        return y;
    }
};
template <class Oracle>
V solve(Tree t, R &gen, Work &w, Oracle &oracle, int stop = 0, bool audit = false) {
    int n = t.r;
    V answer(n, -1), indices(n);
    iota(indices.begin(), indices.end(), 0);
    w.bands++;
    w.starting += n;
    int rounds = 0;
    while (t.r > max(stop, 1)) {
        int r = t.r;
        w.through += r;
        w.peel++;
        rounds++;
        w.deepest = max(w.deepest, rounds);
        Tree b(r, gen, w);
        Pair pair(t, b);
        Binary u = pair.binary();
        if (audit)
            pair.audit(u);
        w.letters += pair.lo.n;
        w.cells += u.col.n;
        Reader f(u, oracle);
        int x = 0, d = 0;
        do {
            int z = indices.at(x);
            assert(answer[z] < 0);
            answer[z] = f.read(t.h, 0);
            x = f.read(b.h, 1);
            d++;
        } while (x);
        if (d == r) {
            w.one++;
            return answer;
        }
        w.kept += r - d;
        Tape keep;
        int j = 0;
        for (int v : indices) {
            int ok = answer[v] < 0;
            keep.push(ok, 1);
            if (ok)
                indices[j++] = v;
        }
        assert(j == r - d);
        indices.resize(j);
        t = t.restrict_to(move(keep), w);
    }
    w.small += t.r;
    auto v = t.direct();
    for (int i = 0; i < t.r; i++)
        answer[indices[i]] = v[i];
    return answer;
}
template <class Oracle>
V bands(const Tree &t, int span, R &gen, Work &w, Oracle &oracle, int stop = 0,
        bool audit = false) {
    int n = t.r;
    V a(n, 1), at(n), counts(t.cnt.size()), base(t.cnt.size(), -1);
    iota(at.begin(), at.end(), 0);
    for (int i = 0; i < t.h; i += span) {
        int d = min(span, t.h - i);
        auto v = solve(t.group(i, d, base), gen, w, oracle, stop, audit);
        for (int j = 0; j < n; j++) {
            int z = a[j];
            assert(at[j] < t.cnt[z]);
            int k = v.at(base[z] + at[j]);
            a[j] = z = (z << d) + k;
            at[j] = counts[z]++;
        }
    }
    for (int &z : a)
        z -= 1 << t.h;
    return a;
}
} // namespace roulette

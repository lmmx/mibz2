#pragma once
#include "measure.hpp"
namespace measure {
struct Interval {
    int x, z;
    int size() const { return z - x; }
};
using Ranges = map<U, Interval>;
inline Ranges longer(const Column &l, const Ranges &s, int d) {
    Ranges r;
    for (int a : l.alphabet)
        for (auto [u, I] : s) {
            int x = l.prefix(a, I.x), z = l.prefix(a, I.z);
            if (x < z)
                r.emplace_hint(r.end(), (U(a) << (d * l.b)) | u, Interval{x, z});
        }
    return r;
}
struct Type {
    Interval I{};
    int id = 0, q = 0, prev = 0, next = 0;
    int zero[2] = {0, 0};
};
struct Window {
    Interval I;
    vector<int> word;
    bool done = false;
};
struct Phase {
    int cursor[2]{}, last[2]{}, a[2]{};
    vector<int> failures;
    int at[2]{};
};
struct Costs {
    long long nonempty = 0, win = 0, endpoint = 0, failures = 0, epochs = 0, events = 0,
              heavy = 0, periodic = 0, finite = 0, periodic_marks = 0;
    void add(const Costs &p) {
        nonempty += p.nonempty;
        win += p.win;
        endpoint += p.endpoint;
        failures += p.failures;
        epochs += p.epochs;
        events += p.events;
        heavy += p.heavy;
        periodic += p.periodic;
        finite += p.finite;
        periodic_marks += p.periodic_marks;
    }
};
// A finite transition independent of the absolute intervals. For auditing, evaluate
// on demand. Its asymptotic implementation tabulates all packed states as in §3.
struct Epoch {
    struct Entry {
        int a = 0, pos = 0, miss = 0, dec = 0;
    };
    vector<Entry> v;
    int d, k, left, phase = 0, j = 0;
    long long mass = 0;
    enum Event { END, MARK, MISS };
    struct Result {
        Event kind;
        int i = 0, offset = 0;
    };
    Epoch(int depth, int k, int q) : v(q), d(depth % k), k(k), left(k * k) {}
    Result until_event() {
        int q = v.size();
        while (left) {
            int A = 0;
            for (auto z : v)
                A += z.a;
            if (!A)
                return {END};
            for (; phase < q; phase++) {
                auto &z = v[phase];
                if (!d && j < z.a)
                    return {MARK, phase, z.pos + j++};
                if (z.miss < z.pos + z.a) {
                    assert(z.miss >= z.pos && z.dec < z.a);
                    z.dec++;
                    return {MISS, phase, z.miss};
                }
                j = 0;
            }
            for (auto &z : v) {
                z.pos += z.a;
                z.a -= z.dec;
                z.dec = 0;
            }
            // Phase IDs increase in f order.
            int t = v.back().a;
            for (int i = q - 1; i > 0; i--)
                v[i].a = v[i - 1].a;
            v[0].a = t;
            mass += A;
            left--;
            d = (d + 1) % k;
            phase = 0;
        }
        return {END};
    }
};
struct Deterministic {
    const Column &l;
    int n, b, k, h;
    map<U, Type> types;
    Bits j, periodic;
    Costs t;
    int letter(U u, int from_right) const { return (u >> (from_right * b)) & low(b); }
    U before(U u, int q) const { return (u >> b) | (U(letter(u, h - q)) << ((h - 1) * b)); }
    Deterministic(const Column &l, int p, int k)
        : l(l), n(l.n), b(l.b), k(k), h(3 * k), j(blank(n)), periodic(blank(n)) {
        if (k < 1 || 4 * b * k > 64)
            throw invalid_argument("implementation enumerates prefixes in one key");
        Ranges r{{0, {0, n}}};
        for (int d = 1; d <= 4 * k - 1; d++) {
            r = longer(l, r, d - 1);
            t.nonempty += r.size();
            if (d == h)
                identify(r);
            if (d == h + 1)
                zeroes(r);
        }
        if (k == 1) {
            set_range(j, 0, n);
            return;
        }
        ordinary(r);
        auto next = l.send(periodic, false), prev = l.send(periodic, true);
        for (size_t w = 0; w < j.size(); w++)
            j[w] |= (periodic[w] ^ next[w]) | (periodic[w] ^ prev[w]);
        families();
        mark(j, p);
    }
    void identify(const Ranges &r) {
        int id = 0;
        for (auto [u, I] : r) {
            auto &z = types[u];
            z.I = I;
            z.id = id++;
            for (int q = 1; q <= k; q++)
                if (((u >> q * b) ^ u) & low((h - q) * b))
                    continue;
                else {
                    z.q = q;
                    z.prev = letter(u, h - q);
                    z.next = letter(u, q - 1);
                    set_range(periodic, I.x, I.z);
                    t.periodic += I.size();
                    break;
                }
        }
    }
    void zeroes(const Ranges &r) {
        for (auto [u, I] : r) {
            auto &z = types.at(u >> b);
            int a = letter(u, 0);
            if (z.q && a != z.next)
                z.zero[a > z.next] += I.size();
        }
    }
    void ordinary(const Ranges &r) {
        int m = types.size();
        vector<vector<int>> incidence(m);
        vector<int> all(m), ends(m), choices;
        vector<Window> v;
        for (auto [u, I] : r) {
            vector<int> word;
            for (int i = k - 1; i >= 0; i--) {
                auto &z = types.at((u >> (i * b)) & low(h * b));
                if (z.q)
                    break;
                word.push_back(z.id);
            }
            if (int(word.size()) < k)
                continue;
            for (int a : word) {
                incidence[a].push_back(v.size());
                all[a] += I.size();
            }
            ends[word.front()] += I.size();
            ends[word.back()] += I.size();
            v.push_back({I, move(word)});
            t.win += I.size();
        }
        auto ok = [&](int a) { return all[a] && 1LL * ends[a] * k <= 2LL * all[a]; };
        for (int a = 0; a < m; a++)
            if (ok(a))
                choices.push_back(a);
        auto right = blank(n);
        int count = 0;
        while (!choices.empty()) {
            int a = choices.back();
            choices.pop_back();
            if (!ok(a))
                continue;
            for (int i : incidence[a])
                if (!v[i].done) {
                    auto &w = v[i];
                    w.done = true;
                    count++;
                    auto [x, z] = w.I;
                    if (w.word.front() == a) {
                        set_range(j, x, z);
                        t.endpoint += z - x;
                    }
                    if (w.word.back() == a) {
                        set_range(right, x, z);
                        t.endpoint += z - x;
                    }
                    ends[w.word.front()] -= z - x;
                    ends[w.word.back()] -= z - x;
                    for (int e : w.word) {
                        all[e] -= z - x;
                        if (ok(e))
                            choices.push_back(e);
                    }
                }
        }
        assert(count == int(v.size()) && k * t.endpoint <= 2 * t.win);
        right = l.send(move(right), false, k - 1);
        for (size_t i = 0; i < j.size(); i++)
            j[i] |= right[i];
    }

    void families() {
        map<U, bool> seen;
        for (auto [u, z] : types)
            if (z.q && !seen[u]) {
                vector<Phase> v(z.q);
                U w = u;
                for (Phase &f : v) {
                    seen[w] = true;
                    auto it = types.find(w);
                    if (it != types.end()) {
                        auto &a = it->second;
                        auto [lo, hi] = a.I;
                        f.cursor[0] = lo;
                        f.cursor[1] = hi - 1;
                        f.last[0] = hi;
                        f.last[1] = lo - 1;
                        f.a[0] = a.zero[0];
                        f.a[1] = a.zero[1];
                        for (int i = lo; i < hi; i += 64) {
                            int len = min(hi - i, 64);
                            U fail = 0;
                            for (int s = 0; s < b; s++)
                                fail |= take(l.plane[s], i, len) ^
                                        (((a.prev >> s) & 1) ? low(len) : 0);
                            for (; fail; fail &= fail - 1)
                                f.failures.push_back(i + countr_zero(fail));
                        }
                        f.at[1] = int(f.failures.size()) - 1;
                        t.failures += f.failures.size();
                    }
                    w = before(w, z.q);
                }
                assert(w == u);
                process(v, 0);
                process(v, 1);
                for (auto &f : v)
                    assert(f.cursor[0] <= f.cursor[1] + 1);
            }
    }
    void process(vector<Phase> &v, int sign) {
        int q = v.size(), dir = 1 - 2 * sign, depth = 0;
        auto mission = [&](int i, int cap) {
            auto &f = v[i];
            int z = f.at[sign];
            if (z < 0 || z >= int(f.failures.size()))
                return cap;
            int d = dir * (f.failures[z] - f.cursor[sign]);
            assert(d >= 0);
            return min(cap, d);
        };
        auto emit = [&](int i, int offset) {
            int x = v[i].cursor[sign] + dir * offset;
            assert(x >= 0 && x < n && bit(periodic, x));
            mark(j, x);
            t.periodic_marks++;
        };
        for (;;) {
            int A = 0;
            for (auto &f : v)
                A += f.a[sign];
            if (!A)
                break;
            if (A > k * k) {
                t.heavy++;
                t.finite += A;
                vector<int> next(q);
                for (int i = 0; i < q; i++) {
                    auto &f = v[i];
                    int c = f.a[sign], left = c;
                    if (depth % k == 0)
                        for (int x = 0; x < c; x++)
                            emit(i, x);
                    while (mission(i, c) < c) {
                        f.at[sign] += dir;
                        left--;
                    }
                    f.cursor[sign] += dir * c;
                    next[(i + 1) % q] = left;
                }
                for (int i = 0; i < q; i++)
                    v[i].a[sign] = next[i];
                depth++;
                continue;
            }
            t.epochs++;
            Epoch e(depth, k, q);
            int cap = k * k * k * k;
            for (int i = 0; i < q; i++) {
                e.v[i].a = v[i].a[sign];
                e.v[i].miss = mission(i, cap);
            }
            for (;;) {
                auto [kind, i, h] = e.until_event();
                t.events++;
                if (kind == Epoch::END)
                    break;
                if (kind == Epoch::MARK)
                    emit(i, h);
                else {
                    v[i].at[sign] += dir;
                    e.v[i].miss = mission(i, cap);
                }
            }
            t.finite += e.mass;
            for (int i = 0; i < q; i++) {
                auto &f = v[i];
                auto &a = e.v[i];
                f.a[sign] = a.a;
                f.cursor[sign] += dir * a.pos;
                assert(dir * (f.last[sign] - f.cursor[sign]) >= 0);
            }
            depth += k * k - e.left;
        }
    }
};
} // namespace measure

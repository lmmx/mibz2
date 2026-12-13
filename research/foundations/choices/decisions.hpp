#pragma once
#include "circulation.hpp"
#include "../packed-inversion/measure.hpp"
namespace decisions {
using U = uint64_t;
using Key = __uint128_t;
using V = vector<int>;
using circulation::Bits;
using circulation::Census;
using circulation::Phase;
using Column = measure::Column;
struct Interval {
    int l, n;
    int end() const { return l + n; }
};
struct Context {
    Key key;
    Interval rows;
};
using Level = vector<Context>;
struct KeyHash {
    size_t operator()(Key x) const {
        U a = U(x) ^ rotl(U(x >> 64), 23);
        a ^= a >> 32;
        a *= 0xd6e8feb86659fd93ULL;
        a ^= a >> 32;
        return a;
    }
};
struct Index {
    const Column &col;
    array<int, 256> base{};
    int n, b;
    explicit Index(const Column &a) : col(a), n(a.n), b(a.b) {
        for (int c : a.alphabet)
            base[c] = col.c[c] - origin(c);
    }
    int origin(int c) const {
        int l = 0;
        for (int j = 0; j < b; j++)
            l = col.level[j].follow(l, (c >> j) & 1);
        return l;
    }
    int at(int i) const {
        int c = 0;
        for (int j = 0; j < b; j++)
            c |= int(measure::bit(col.plane[j], i)) << j;
        return c;
    }
    int f(int x) const { return col.prefix(at(x), x); }
    Interval extend(Interval a, int c) const {
        int l = col.prefix(c, a.l), r = col.prefix(c, a.end());
        return {l, r - l};
    }
    template <class F> void descend(int d, int c, int x, int y, F &fn) const {
        if (d == b) {
            fn(c, Interval{x + base[c], y - x});
            return;
        }
        auto &v = col.level[d];
        int k = v.dir.ones(v.mask, x), j = v.dir.ones(v.mask, y);
        if (x - k < y - j)
            descend(d + 1, c, x - k, y - j, fn);
        if (k < j)
            descend(d + 1, c | (1 << d), v.z + k, v.z + j, fn);
    }
    template <class F> void children(Interval a, F fn) const {
        descend(0, 0, a.l, a.end(), fn);
    }
    Level grow(const Level &v, int depth) const {
        array<Level, 256> bucket;
        for (auto f : v)
            children(f.rows, [&](int c, Interval next) {
                bucket[c].push_back({f.key | (Key(c) << (b * depth)), next});
            });
        Level u;
        size_t z = 0;
        for (int c : col.alphabet)
            z += bucket[c].size();
        u.reserve(z);
        for (int c : col.alphabet)
            u.insert(u.end(), bucket[c].begin(), bucket[c].end());
        return u;
    }
    Bits misses(Interval a, int c) const {
        Bits f(a.n);
        for (int x = 0; x < a.n; x += 64) {
            U z = 0;
            for (int i = 0; i < b; i++) {
                U h = measure::take(col.plane[i], a.l + x, min(64, a.n - x));
                z |= (c >> i & 1) ? ~h : h;
            }
            f.w[x / 64] = z & circulation::mask(min(64, a.n - x));
        }
        return f;
    }
};
struct Info {
    long long contexts = 0, families = 0, types = 0, periodic = 0, births = 0, window = 0,
              selected = 0, firsts = 0, roots = 0, chosen = 0, leaves = 0, nodes = 0, list = 0,
              decisions = 0, branch = 0, single = 0, bitplanes = 0, leafwork = 0, silent = 0,
              period_steps = 0, packed = 0, cycles = 0;
    int maxdepth = 0, maxgap = 0;
    circulation::Cost cost;
    void add(const circulation::Cost &x) {
        cost.rows += x.rows;
        cost.phases += x.phases;
        cost.faults += x.faults;
        cost.open_words += x.open_words;
        cost.closed_words += x.closed_words;
        cost.compact += x.compact;
        cost.labels += x.labels;
        cost.rounds += x.rounds;
        cost.skipped += x.skipped;
        cost.cycles += x.cycles;
    }
};
struct Select {
    int k, h, b;
    const Index &ix;
    Info &stats;
    Bits periodic, mark;
    vector<Interval> roots;
    struct Type {
        Context row;
        int q;
    };
    vector<Type> type;
    unordered_map<Key, int, KeyHash> names;
    Select(const Index &a, int k, Info &stats)
        : k(k), h(3 * k), b(a.b), ix(a), stats(stats), periodic(a.n), mark(a.n) {
        if (k < 1 || 4 * k * b > 128)
            throw invalid_argument("context key exceeds 128 bits");
        Level u{{0, {0, a.n}}};
        for (int i = 1; i <= 4 * k; i++) {
            u = a.grow(u, i - 1);
            stats.contexts += u.size();
            if (i == h)
                classify(u);
        }
        choose(u);
    }
    int digit(Key u, int left) const { return int(u >> ((h - left - 1) * b)) & ((1 << b) - 1); }
    Key before(Key u, int q) const {
        return (u >> b) | (Key(digit(u, q - 1)) << ((h - 1) * b));
    }
    void classify(const Level &v) {
        names.reserve(v.size());
        type.reserve(v.size());
        for (auto row : v) {
            int q = 1;
            for (; q <= k; q++) {
                int s = (h - q) * b;
                if (!(((row.key >> (q * b)) ^ row.key) & ((Key(1) << s) - 1)))
                    break;
            }
            if (q <= k) {
                periodic.fill(row.rows.l, row.rows.end());
                stats.periodic += row.rows.n;
            } else
                q = 0;
            names.emplace(row.key, int(type.size()));
            type.push_back({row, q});
        }
        stats.types += v.size();
    }
    int type_of(Key u, int offset) const {
        return names.at((u >> ((k - offset) * b)) & ((Key(1) << (b * h)) - 1));
    }
    void choose(const Level &v) {
        const int m = type.size();
        V cnt(m), end(m), todo, all;
        vector<V> hit(m);
        vector<Byte> use(v.size()), done(v.size());
        for (int z = 0; z < int(v.size()); z++) {
            auto [u, a] = v[z];
            if (type[type_of(u, 0)].q)
                continue;
            int n = a.n;
            if (type[type_of(u, 1)].q) {
                use[z] = 1;
                stats.firsts += n;
            }
            if (k <= 2) {
                if (k == 1 || !type[type_of(u, 1)].q) {
                    use[z] = 1;
                    stats.window += n;
                    stats.selected += n;
                }
                continue;
            }
            int i = 0;
            for (; i < k; i++)
                if (type[type_of(u, i)].q)
                    break;
            if (i < k)
                continue;
            stats.window += n;
            end[type_of(u, 0)] += n;
            end[type_of(u, k - 1)] += n;
            for (i = 0; i < k; i++) {
                int c = type_of(u, i);
                cnt[c] += n;
                hit[c].push_back(z);
            }
        }
        auto good = [&](int i) { return cnt[i] && int64_t(end[i]) * k <= 2LL * cnt[i]; };
        for (int i = 0; i < m; i++)
            if (good(i))
                todo.push_back(i);
        long long removed = 0;
        while (!todo.empty()) {
            int t = todo.back();
            todo.pop_back();
            if (!good(t))
                continue;
            for (int j : hit[t])
                if (!done[j]) {
                    done[j] = 1;
                    auto [u, a] = v[j];
                    int n = a.n;
                    removed += n;
                    int i = type_of(u, 0), r = type_of(u, k - 1);
                    if (i == t || r == t) {
                        use[j] = 1;
                        stats.selected += n;
                    }
                    end[i] -= n;
                    end[r] -= n;
                    for (int l = 0; l < k; l++) {
                        int c = type_of(u, l);
                        cnt[c] -= n;
                        if (good(c))
                            todo.push_back(c);
                    }
                }
        }
        assert((k <= 2 || removed == stats.window) && stats.selected * k <= 2 * stats.window);
        for (size_t i = 0; i < v.size(); i++)
            if (use[i]) {
                auto a = v[i].rows;
                roots.push_back(a);
                mark.fill(a.l, a.end());
                stats.chosen += a.n;
            }
        stats.roots += roots.size();
    }
};
} // namespace decisions

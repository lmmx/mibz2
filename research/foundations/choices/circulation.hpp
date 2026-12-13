#pragma once
// The abstract cycle of ordered filters. See Section 2 of README.md.
#include "data.hpp"
#ifdef __BMI2__
#include <immintrin.h>
#endif
namespace circulation {
using V = vector<int>;
using U = uint64_t;
struct Cost {
    long long phases = 0, rows = 0, faults = 0, open_words = 0, closed_words = 0, skipped = 0,
              rounds = 0, compact = 0, labels = 0, cycles = 0;
};
inline U mask(int n) {
    return n == 64 ? ~U(0) : (U(1) << n) - 1;
}
inline U put(U b, U x) {
#ifdef __BMI2__
    return _pdep_u64(b, x);
#else
    U z = 0;
    for (; x && b; x &= x - 1, b >>= 1)
        if (b & 1)
            z |= x & -x;
    return z;
#endif
}
struct Bits {
    int n = 0;
    vector<U> w;
    explicit Bits(int n = 0) : n(n), w((n + 63) / 64 + 1) {}
    U get(int k) const {
        assert(0 <= k && k <= n);
        int i = k / 64, b = k % 64;
        return w[i] >> b | (b ? w[i + 1] << (64 - b) : 0);
    }
    void set(int k) {
        assert(0 <= k && k < n);
        w[k >> 6] |= U(1) << (k & 63);
    }
    bool at(int k) const { return bool(get(k) & 1); }
    void fill(int l, int r) {
        while (l < r) {
            int d = min(64 - l % 64, r - l);
            w[l / 64] |= mask(d) << (l % 64);
            l += d;
        }
    }
    int word_count() const { return (n + 63) / 64; }
    int count() const {
        int z = 0;
        for (U x : w)
            z += popcount(x);
        return z;
    }
    template <class F> void ones(F f) const {
        for (int j = 0; j < word_count(); j++)
            for (U x = w[j]; x; x &= x - 1)
                f(j * 64 + countr_zero(x));
    }
};
struct Phase {
    int n = 0, left = 0; // incoming survivors start at left
    Bits death;
    explicit Phase(int n = 0) : n(n), death(n) {}
};
struct Slot {
    int phase, pos;
    auto operator<=>(const Slot &) const = default;
};
struct Passage {
    Slot from, to;
    int steps;
};
struct Live {
    // The initial reference identities are implicit. New births count positively.
    int l, r, base, inside, cnt;
    bool implicit = true;
    Bits bits;
    V side, mid;
    Cost &cost;
    Live(int a, int b, Cost &c)
        : l(b), r(b + a), base(b), inside(a), cnt(a), bits(a + 2 * b), side(2 * b), cost(c) {
        bits.fill(l, r);
    }
    int id(int k) const {
        if (k < base)
            return side[k];
        if (k >= base + inside)
            return side[k - inside];
        return implicit ? ~(k - base) : mid[k - base];
    }
    void add(bool prefix, int u) {
        int k = prefix ? --l : r++;
        bits.set(k);
        side[prefix ? k : k - inside] = u;
        cnt++;
    }
    void compact() {
        if (r - l <= 2 * cnt)
            return;
        V a;
        a.reserve(cnt);
        for (int j = l >> 6; j < (r + 63) / 64; j++) {
            for (U b = bits.w[j]; b; b &= b - 1)
                a.push_back(id(j * 64 + countr_zero(b)));
            bits.w[j] = 0;
        }
        assert(int(a.size()) == cnt && cnt <= base);
        cost.compact++;
        cost.labels += a.size();
        l = base;
        inside = cnt;
        r = base + cnt;
        mid.swap(a);
        implicit = false;
        bits.fill(l, r);
    }
    template <class F> void step(const Bits &m, int pos, F exit) {
        assert(pos >= 0 && pos + cnt <= m.n);
        int used = 0, total = 0;
        for (int j = l / 64; j < (r + 63) / 64; j++) {
            U bits_now = bits.w[j], d = put(m.get(pos + used), bits_now);
            bits.w[j] ^= d;
            cost.open_words++;
            for (U x = d; x; x &= x - 1) {
                int bit = countr_zero(x);
                exit(id(j * 64 + bit), used + popcount(bits_now & mask(bit)));
                total++;
            }
            used += popcount(bits_now);
        }
        assert(used == cnt);
        cnt -= total;
        compact();
    }
    template <class F> void remains(F f) const {
        // Skip implicit reference bits, even if the middle is very large.
        if (implicit) {
            for (int i = l; i < base; i++)
                if (bits.at(i))
                    f(id(i));
            for (int i = base + inside; i < r; i++)
                if (bits.at(i))
                    f(id(i));
        } else
            for (int i = l; i < r; i++)
                if (bits.at(i) && id(i) >= 0)
                    f(id(i));
    }
};
struct Census {
    int a, q, b, query;
    vector<Passage> paths;
    Slot target{-1, -1};
    int remaining = -1;
    Cost work;
    V birth;
    int query_id = -1, prior = -1;
    explicit Census(const vector<Phase> &v, int p = -1)
        : a(v.at(0).n), q(v.size()), b(0), query(p) {
        assert(-1 <= p && p < a);
        int m = a;
        for (auto &x : v) {
            b += x.death.count();
            work.rows += x.n;
            assert(x.n == x.death.n);
        }
        work.phases += q;
        work.faults += b;
        paths.reserve(b);
        birth.reserve(b);
        Bits holes(a);
        vector<pair<int, Slot>> off;
        Live active(a, b, work);
        for (int t = 0; t < q; t++) {
            assert(v[t].n == active.cnt);
            active.step(v[t].death, 0, [&](int i, int j) {
                if (i < 0) {
                    holes.set(~i);
                    off.push_back({~i, {t, j}});
                } else
                    settle(i, {t, j}, t + 1 - birth[i]);
            });
            int h = (t + 1) % q, k = v[h].left, u = active.cnt;
            assert(k >= 0 && k + u <= v[h].n);
            auto add = [&](int j, bool left) {
                active.add(left, int(paths.size()));
                birth.push_back(t + 1);
                paths.push_back({{h, j}, {-1, -1}, 0});
            };
            for (int j = k; j-- > 0;)
                add(j, true);
            for (int j = k + u; j < v[h].n; j++)
                add(j, false);
        }
        assert(active.cnt == m && int(paths.size()) == b);
        V left, right;
        active.remains([&](int i) {
            // The position at birth determines on which side of all
            // reference survivors the item will finish.
            if (paths[i].from.pos < v[paths[i].from.phase].left)
                left.push_back(i);
            else
                right.push_back(i);
        });
        reverse(right.begin(), right.end());
        assert(left.size() + right.size() == off.size());
        V r(holes.word_count());
        int any = 0;
        for (int j = 0; j < int(r.size()); j++) {
            r[j] = any;
            any += popcount(holes.w[j]);
        }
        assert(any == int(off.size()));
        vector<Slot> dead(any);
        for (auto [i, h] : off)
            dead[r[i / 64] + popcount(holes.w[i / 64] & mask(i % 64))] = h;
        V places;
        holes.ones([&](int j) { places.push_back(j); });
        int first = left.empty() ? 0 : places[left.size() - 1] + 1;
        int last = right.empty() ? a : places[left.size()];
        assert(first <= last);
        work.cycles = last - first;
        if (query >= first && query < last)
            remaining = q; // on a closed orbit
        close(left, 0, places, dead, first);
        close(right, 1, places, dead, a - last);
        if (query_id >= 0) {
            target = paths[query_id].to;
            remaining = paths[query_id].steps - prior;
        }
        assert(query < 0 || remaining > 0);
        for (auto h : paths)
            assert(h.steps > 0);
    }
    void settle(int i, Slot y, int d) {
        assert(paths[i].steps == 0 && d > 0);
        paths[i].to = y;
        paths[i].steps = d;
    }
    void close(const V &id, bool rev, const V &pos, const vector<Slot> &stop, int len) {
        if (id.empty())
            return;
        Bits drop(len);
        int k = id.size();
        V at;
        for (int i = 0; i < k; i++) {
            int j = rev ? a - 1 - pos[pos.size() - 1 - i] : pos[i];
            at.push_back(j);
            drop.set(j);
        }
        int ask = query < 0 ? -1 : rev ? a - 1 - query : query;
        int z = 0, base = 0, pass = 0;
        Bits live(k);
        live.fill(0, k);
        V names = id;
        while (z < k) {
            int count = k - z, nxt = at[z];
            assert(nxt >= base && count > 0);
            int skip = (nxt - base) / count;
            work.skipped += skip;
            if (base <= ask && ask < base + (skip + 1) * count) {
                int d = (ask - base) % count;
                for (int j = 0; j < live.word_count(); j++) {
                    U x = live.w[j];
                    int m = popcount(x);
                    if (d < m) {
                        query_id = names[j * 64 + countr_zero(put(U(1) << d, x))];
                        prior = q - birth[query_id] + (pass + (ask - base) / count) * q;
                        break;
                    }
                    d -= m;
                }
            }
            base += skip * count;
            pass += skip;
            work.rounds++;
            assert(base + count <= len);
            int used = 0;
            for (int j = 0; j < live.word_count(); j++) {
                U x = live.w[j], done = put(drop.get(base + used), x);
                work.closed_words++;
                live.w[j] ^= done;
                used += popcount(x);
                for (U u = done; u; u &= u - 1) {
                    int b = names[j * 64 + countr_zero(u)];
                    auto terminal = stop[rev ? stop.size() - 1 - z : z];
                    settle(b, terminal, q - birth[b] + pass * q + terminal.phase + 1);
                    z++;
                }
            }
            assert(used == count);
            base += count;
            pass++;
            if (live.n > 2 * (k - z)) {
                V keep;
                keep.reserve(k - z);
                live.ones([&](int j) { keep.push_back(names[j]); });
                assert(int(keep.size()) == k - z);
                names.swap(keep);
                live = Bits(k - z);
                live.fill(0, k - z);
                work.compact++;
                work.labels += k - z;
            }
        }
        assert(base == len);
    }
};
} // namespace circulation

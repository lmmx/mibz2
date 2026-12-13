#pragma once
#include "data.hpp"
#ifdef __BMI2__
#include <immintrin.h>
#endif
namespace history {
using U = uint64_t;
inline U bit(int i) {
    return U(1) << i;
}
inline U low(int n) {
    assert(n >= 0 && n <= 64);
    return n == 64 ? ~U(0) : bit(n) - 1;
}
inline U drop(U x, int n) {
    assert(n >= 0 && n <= 64);
    return n == 64 ? U(0) : x >> n;
}
inline U rise(U x, int n) {
    assert(n >= 0 && n <= 64);
    return n == 64 ? U(0) : x << n;
}
inline U place(U x, U mask) {
#ifdef __BMI2__
    return _pdep_u64(x, mask);
#else
    U y = 0;
    while (mask && x) {
        U b = mask & -mask;
        if (x & 1)
            y |= b;
        mask -= b;
        x >>= 1;
    }
    return y;
#endif
}
inline int pick(U x, int j) {
    assert(j >= 0 && j < popcount(x));
    return countr_zero(place(bit(j), x));
}
struct Action {
    int r = -1;
    bool push = false;
};
struct Summary {
    U D = 0, I = 0;
    int k = 0;
    static Summary unit(int rank) { return {bit(rank), 1, 1}; }
    Summary operator*(Summary b) const {
        assert(k + b.k <= 64);
        int d = popcount(I);
        return {D | place(drop(b.D, d), ~D), rise(I ^ place(b.D, I), b.k) | b.I, k + b.k};
    }
    U advance(U x) const { return rise(x ^ place(D, x), k) | I; }
    int in(int r) const { // complement of local time, or inherited ordinal
        int d = popcount(I);
        return r < d ? ~(k - 1 - pick(I, r)) : pick(~D, r - d);
    }
};
// For a chunk of at most 64 events. Simulate the table transition without
// caching tables. Width W can span multiple hardware words.
struct Program {
    U live = 0;
    vector<U> used;
    vector<int> initial, at, back;
    int k, ext = 0;
    Program(span<const Action> a, int S)
        : used((S + 63) / 64), initial(S, -1), at(a.size(), INT_MIN), back(a.size(), -1),
          k(a.size()) {
        assert(k <= 64);
        for (int j = 0; j < k; j++) {
            auto [r, push] = a[j];
            if (r >= 0) {
                int d = popcount(live);
                if (r < d) {
                    int v = pick(live, r);
                    live ^= bit(v);
                    int i = j - 1 - v;
                    at[j] = i;
                    back[i] = j;
                } else {
                    r -= d;
                    int u = 0;
                    while (r >= 64 - popcount(used[u]))
                        r -= 64 - popcount(used[u++]);
                    int v = pick(~used[u], r), rank = u * 64 + v;
                    used[u] |= bit(v);
                    assert(rank < S);
                    at[j] = ~rank;
                    initial[rank] = j;
                    ext++;
                }
            }
            live = (live << 1) | push;
        }
    }
    U usedAt(int j) const {
        int i = j / 64, d = j % 64;
        if (i >= int(used.size()))
            return 0;
        return (used[i] >> d) | (i + 1 < int(used.size()) ? rise(used[i + 1], 64 - d) : U(0));
    }
    U taken() const {
        U r = 0;
        for (int j = 0; j < k; j++)
            if (back[j] >= 0)
                r |= bit(j);
        return r;
    }
};
// At the start of the chunk, just the oldest k positions are exposed.
// A single residual event can remove from the tail and insert at its head.
struct Boundary {
    U misses = 0, evictions = 0, served = 0;
    int h;
    Boundary(span<const Action> a, int hot, U rim, vector<Action> &out) {
        int k = a.size();
        assert(1 <= k && k <= 64 && !(rim & ~low(k)));
        h = hot;
        for (int j = 0; j < k; j++) {
            auto [r, push] = a[j];
            Action e;
            if (r >= 0) {
                if (r < h)
                    h--;
                else if (r < h + popcount(rim)) {
                    int i = pick(rim, r - h);
                    assert(i >= j);
                    served |= bit(i - j);
                    rim ^= bit(i);
                } else {
                    misses |= bit(j);
                    e.r = r - h - popcount(rim);
                }
            }
            if ((rim >> (k - 1)) & 1) {
                evictions |= bit(j);
                e.push = true;
            }
            rim = (rim << 1) & low(k);
            h += push;
            if (e.push || e.r >= 0)
                out.push_back(e);
        }
        assert(!rim);
    }
};
// Recent position 0 is one tick old. Use a multiple of k for full chunks.
struct Window {
    int W;
    vector<U> a;
    explicit Window(int w) : W(w), a((w + 63) / 64) {}
    U slice(int p) const {
        int i = p / 64, d = p % 64;
        return (a[i] >> d) | (i + 1 < int(a.size()) ? rise(a[i + 1], 64 - d) : U(0));
    }
    int rank(int p) const {
        assert(0 <= p && p <= W);
        int u = 0;
        for (int i = 0; i * 64 < p; i++)
            u += popcount(a[i] & low(min(64, p - 64 * i)));
        return u;
    }
    int select(int r) const {
        assert(r >= 0);
        for (int i = 0; i < int(a.size()); i++) {
            if (r < popcount(a[i]))
                return 64 * i + pick(a[i], r);
            r -= popcount(a[i]);
        }
        abort();
    }
    // Returns the mask of old positions actually served without delegation.
    Window advance(const Program &p, const Boundary &b) {
        Window hit(W);
        int k = p.k, h = 0;
        U carry = p.live;
        for (int i = 0; i < int(a.size()); i++) {
            U x = a[i];
            int y = clamp(W - k - i * 64, 0, 64);
            U removed = place(p.usedAt(h), x);
            h += popcount(x);
            U special = 64 * i >= W - k ? drop(b.served, 64 * i - (W - k)) : rise(b.served, y);
            hit.a[i] = (removed & low(y)) | special;
            assert(!(hit.a[i] & ~removed));
            x ^= removed;
            a[i] = rise(x, k) | carry;
            carry = drop(x, 64 - k);
        }
        a.back() &= low(W - 64 * (a.size() - 1));
        assert(rank(W) == b.h);
        return hit;
    }
};
inline vector<Action> mtf(const Block &b) {
    vector<Action> seq;
    int S = b.entropy.back() - 1;
    for (int c = S; c-- > 0;)
        seq.push_back({-1, true});
    if (b.entropy[0] < 2)
        seq.push_back({0, true});
    for (auto v : b.entropy)
        if (v >= 2 && v != b.entropy.back())
            seq.push_back({v - 1, true});
    assert(seq.size() == b.runs.size() + S);
    return seq;
}
} // namespace history

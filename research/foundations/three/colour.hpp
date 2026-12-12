#pragma once
#include "model.hpp"
namespace colour {
using namespace lead;
inline u encode(Unit w) {
    assert(w.d >= 1 && w.d <= 3);
    u v = __builtin_bswap32(w.word << 8) & (0xffffffu >> (8 * (3 - w.d)));
    return w.d == 3 ? v : v | (1u << 24) | (1u << (8 * w.d));
}
inline Unit decode(u x) {
    u d = (x >> 24) ? ((x >> 16) & 255 ? 2 : 1) : 3;
    return {0, d, __builtin_bswap32(x) >> 8};
}
inline wide mix(wide z) {
    z += 0x9e3779b97f4a7c15ULL;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}
struct Geometry {
    u p, h, mask, q, t, bound, colors, cap, radius;
    Geometry(u p, u h)
        : p(p), h(h), mask((1u << p) - 1), q(32 - p), t(25 - q + h), bound((1u << t) - 1),
          colors(1u << t), cap(1u << (p - t)), radius((t + h - 1) / h) {
        assert(h > 0 && t <= p && p <= 21);
    }
    u get(u x, u y) const { return (y >> p) | ((((x >> h) ^ y) & (bound >> h)) << q); }
    u cell(u x, u v) const { return (v << p) | x; }
};
struct Meter {
    u before = 0, excess = 0, maxload = 0, over = 0, tries = 0, repaired = 0, considered = 0;
};
// Chronological version. The question here is feasibility and local repair.
// Later constructors will have to obtain the same types of information without
// having an entire chronological list already.
struct Lab : Geometry {
    u m, k;
    V<u> C, N;
    Meter r;
    Lab(u p, u h, u m, u k) : Geometry(p, h), m(m), k(k % m), C(m), N(colors) {}
    void make(const V<u> &w, const V<u> &seed) {
        u sm = (1u << h) - 1;
        auto value = [&](u i) { return ((w[i] >> q) << h) | (seed[i] & sm); };
        for (u i = m; i--;) {
            u z = value(i);
            if (k && i + k < m)
                z ^= C[i + k] << h;
            else {
                for (u x = i, j = h; j < t; j += h) {
                    x += k;
                    if (x >= m)
                        x -= m;
                    z ^= value(x) << j;
                }
            }
            z &= bound;
            C[i] = z;
            u load = ++N[z];
            r.maxload = std::max(r.maxload, load);
            r.over += load == cap + 1;
            r.excess += load > cap;
        }
        r.before = r.excess;
    }
    // A changed seed XOR-translates this list of sites. If it encompasses a short
    // cycle, combine the deltas at equal addresses before testing the counts.
    bool repair(u x) {
        u sites[24]{}, bits[24]{}, after[24]{}, used = 0;
        u y = x;
        for (u j = 0; j < t; j += h) {
            u i = used;
            if (y == x && used)
                break;
            sites[i] = y;
            used++;
            y = y < k ? y + m - k : y - k;
        }
        u removed = 0;
        for (u i = 0; i < used; i++)
            removed += N[C[sites[i]]]-- > cap;
        assert(removed && removed <= r.excess);
        for (u d = 1; d < (1u << h); d++) {
            r.tries++;
            for (u i = 0; i < used; i++)
                bits[i] = 0;
            for (u j = 0, i = 0; j < t; j += h) {
                bits[i] ^= (d << j) & bound;
                if (++i == used)
                    i = 0;
            }
            u inserted = 0;
            for (u i = 0; i < used; i++) {
                after[i] = C[sites[i]] ^ bits[i];
                inserted += ++N[after[i]] > cap;
            }
            if (inserted < removed) {
                for (u i = 0; i < used; i++)
                    C[sites[i]] = after[i];
                r.excess -= removed - inserted;
                r.repaired++;
                return true;
            }
            for (u i = 0; i < used; i++)
                N[after[i]]--;
        }
        for (u i = 0; i < used; i++)
            N[C[sites[i]]]++;
        return false;
    }
    void heal() {
        for (u i = 0; i < m && r.excess; i++) {
            if (N[C[i]] <= cap)
                continue;
            r.considered++;
            repair(i);
        }
    }
    // Separately check every shifted equation, counts and membership.
    void check(const V<u> &w) const {
        V<u> n(colors);
        for (u i = 0; i < m; i++) {
            u y = C[(i + k) % m];
            assert(get(C[i], cell(y, w[i])) == w[i]);
            n[C[i]]++;
        }
        assert(n == N);
        u excess = 0;
        for (u z : n)
            if (z > cap)
                excess += z - cap;
        assert(excess == r.excess);
    }
};
} // namespace colour

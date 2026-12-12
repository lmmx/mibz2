#pragma once
#include "colour_table.hpp"
namespace scale {
using namespace colour;
constexpr u convert(u x, u y) {
    return (x + 4 * y - 64) >> 7;
}
template <u p> struct Names {
    static_assert(p >= 19 && p <= 21);
    static constexpr u bits = p - 5, bins = 1u << bits, mask = (1u << p) - 1,
                       ring = (1u << 27) - 1;
    const colour::Source &g;
    u m;
    V<u> z, prev;
    V<wide> pair, work;
    // ordinals using the joint intervals for the four incoming seeds.
    V<std::array<unsigned char, 4>> dist;
    u trials = 0, excess = 0, peak = 0;
    Names(const colour::Source &s)
        : g(s), m(s.P.size()), z(m), prev(m), pair(m), work(m), dist(bins) {}
    u color(u d) const { return d & (bins - 1); }
    void start(u block, u attempt) {
        for (u i = 0; i < m; i++) {
            u y = g.P[i];
            prev[y] = i;
            u v = u(mix((wide(block) << 32) | (wide(attempt) << 20) | g.slot[i])) & 3;
            pair[i] = (wide(y) << 32) | (g.code[i] << 2) | v;
        }
    }
    void step(u j) {
        // Combine the two summaries into one 64-bit result each.
        for (u i = 0; i < m; i++) {
            auto a = pair[i], b = pair[u(a >> 32)];
            u delta = u(b) << (2 * j);
            u sum = j == 1 ? u(a) - delta : u(a) + delta;
            work[i] = (b & 0xffffffff00000000ULL) | (sum & ring);
        }
        pair.swap(work);
    }
    u seed(u i) const { return u(pair[prev[i]]) & 3; }
    // High seed first. Counts saturate at 33 to detect failure.
    bool assign() {
        std::fill(dist.begin(), dist.end(), std::array<unsigned char, 4>{});
        for (u i = 0; i < m; i++) {
            auto &v = dist[color(u(pair[i]))][seed(i)];
            if (v < 33)
                v++;
        }
        peak = 0;
        excess = 0;
        constexpr u lo[4] = {16, 8, 0, 0}, hi[4] = {32, 32, 25, 17};
        for (auto &a : dist) {
            u cursor = 0, load = 0;
            for (u j = 4; j--;) {
                u n = a[j];
                load += n;
                cursor = std::max(cursor, lo[j]);
                a[j] = b(cursor);
                cursor += n;
                if (cursor > hi[j])
                    excess += cursor - hi[j];
            }
            peak = std::max(peak, load);
        }
        if (excess)
            return false;
        for (u i = 0; i < m; i++) {
            u d = u(pair[i]);
            u ordinal = dist[color(d)][seed(i)]++;
            z[i] = (d << 5) | ordinal;
        }
        return true;
    }
    void build(u block) {
        for (;;) {
            start(block, trials);
            for (u j : {1, 2, 4, 8})
                step(j);
            if (assign())
                break;
            trials++;
            assert(trials < 64);
        }
    }
    template <u K> Starts<K> initials() const {
        Starts<K> a{};
        for (u j = 0, i = g.primary; j < K; j++, i = g.P[i])
            a[j] = z[i];
        return a;
    }
    template <u K> void write(u *table) const {
        static_assert(K >= 1 && K <= 16);
        for (u i = 0; i < m; i++) {
            u target;
            if constexpr (K == 16)
                target = u(pair[i] >> 32);
            else {
                target = g.P[i];
                for (u j = 1; j < K; j++)
                    target = g.P[target];
            }
            table[z[i] & mask] = z[target];
        }
    }
    void verify() const {
        Bytes seen(1u << p);
        for (u i = 0; i < m; i++) {
            assert(!seen[z[i] & mask]++);
            u v = i, d = 0, factor = 1;
            for (u j = 0; j < 16; j++) {
                d += factor * ((g.code[v] << 2) | (u(pair[v]) & 3));
                factor *= -4u;
                v = g.P[v];
            }
            assert(v == (pair[i] >> 32) && (d & ring) == u(pair[i]));
            assert(z[i] >> 5 == (d & ring));
            assert(convert(z[i], z[g.P[i]]) == g.code[i]);
        }
    }
};
template <u K, u p>
[[gnu::noipa]] u send(const u *__restrict memory, u n, Starts<K> &seed, b *__restrict begin) {
    auto x = seed;
    constexpr u mask = (1u << p) - 1;
    ReleaseWriter<Overlap> w{begin};
    for (u i = 0; i < n / K; i++) {
        auto z = x;
        for (u j = 0; j < K; j++)
            x[j] = memory[z[j] & mask];
        for (u j = 0; j + 1 < K; j++)
            w.emit(colour::decode(convert(z[j], z[j + 1])));
        w.emit(colour::decode(convert(z[K - 1], x[0])));
    }
    for (u j = 0; j < n % K; j++) {
        u z = x[j];
        x[j] = memory[z & mask];
        w.emit(colour::decode(convert(z, x[j + 1])));
    }
    seed = x;
    return u(w.end() - begin);
}
} // namespace scale

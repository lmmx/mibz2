#pragma once
#include "colour.hpp"
#include "writer.hpp"

namespace colour {
struct Source {
    u n, primary;
    V<u> id, slot, P, code;
    // A front end for the trusted native program. Only these fields enter
    // the table compiler. No full chronological pass or active mask.
    Source(const V<Slot> &s, u n, u start) : n(n), id(n, ~0u) {
        Bytes used(n);
        used[start] = 1;
        for (u i = 0; i < s.size(); i++) {
            auto &row = s[i];
            u head = row.header(), tag = head & 255, limit = 16;
            if (tag >= 248) {
                reorder::Hidden g;
                g.unpack(head, row);
                limit = g.k;
            } else if (tag > 152 && reorder::Bin11::key(tag) < 0) {
                assert(tag <= 242);
                limit = (tag - 153) % 15 + 1;
            }
            for (u j = 0; j < limit && 16 * i + j < n; j++) {
                u v = row.a[j] & 0x3fffffff;
                assert(v < n);
                if (v)
                    used[v] = used[16 * i + j] = 1;
            }
        }
        for (u i = 0; i < n; i++) {
            if (!used[i])
                continue;
            id[i] = slot.size();
            slot.push_back(i);
        }
        primary = id[start];
        for (u i : slot) {
            auto &row = s[i / 16];
            u v = row.a[i % 16] & 0x3fffffff;
            assert(v < n && id[v] != ~0u);
            P.push_back(id[v]);
            code.push_back(encode(reorder::decode(row, i % 16)));
        }
    }
};
struct Compact : Geometry {
    const Source &g;
    u k, m;
    V<u> power, back, field, C, N, location, memory;
    u initial = 0, peak = 0, moves = 0, trials = 0, excess = 0, attempt = 0, reads = 0;
    Compact(const Source &g, u k, u p, u h)
        : Geometry(p, h), g(g), k(k), m(g.P.size()), power(m), back(m), field(m), C(m),
          N(colors), location(m), memory(1u << p) {}
    void arcs() {
        for (u i = 0; i < m; i++) {
            u y = g.P[i];
            for (u j = 1; j < k; j++)
                y = g.P[y];
            power[i] = y;
            back[y] = i;
        }
        for (u i = 0; i < m; i++)
            assert(back[power[i]] == i);
    }
    void choose(u block, u tried) {
        for (u i = 0; i < m; i++) {
            u seed = u(mix((wide(block) << 32) | (wide(tried) << 20) | g.slot[i]));
            field[i] = ((g.code[i] >> q) << h) | (seed & ((1u << h) - 1));
        }
        std::fill(N.begin(), N.end(), 0);
        initial = peak = excess = 0;
        for (u i = 0; i < m; i++) {
            u z = field[i];
            for (u j = h, x = i; j < t; j += h) {
                x = power[x];
                z ^= field[x] << j;
                reads++;
            }
            z &= bound;
            C[i] = z;
            u val = ++N[z];
            initial += val > cap;
            peak = std::max(peak, val);
        }
        excess = initial;
    }
    bool fix(u x) {
        u sites[24]{}, n = 0, drop = 0, used[24]{};
        for (u i = x; n < radius; i = back[i]) {
            if (i == x && n)
                break;
            sites[n++] = i;
            drop += N[C[i]]-- > cap;
        }
        assert(drop && drop <= excess);
        for (u change = 1; change < (1u << h); change++) {
            trials++;
            for (u j = 0; j < n; j++)
                used[j] = C[sites[j]];
            for (u j = 0, i = 0; j < t; j += h) {
                used[i] ^= (change << j) & bound;
                if (++i == n)
                    i = 0;
            }
            u cost = 0;
            for (u j = 0; j < n; j++)
                cost += ++N[used[j]] > cap;
            if (cost < drop) {
                excess -= drop - cost;
                moves++;
                for (u j = 0; j < n; j++)
                    C[sites[j]] = used[j];
                return true;
            }
            for (u j = 0; j < n; j++)
                --N[used[j]];
        }
        for (u j = 0; j < n; j++)
            N[C[sites[j]]]++;
        return false;
    }
    void build(u block) {
        arcs();
        for (;;) {
            choose(block, attempt);
            for (u i = 0; i < m && excess; i++)
                if (N[C[i]] > cap)
                    fix(i);
            if (!excess)
                break;
            assert(++attempt < 64);
        }
        std::fill(N.begin(), N.end(), 0);
        for (u i = 0; i < m; i++) {
            u a = N[C[i]]++;
            assert(a < cap);
            location[i] = C[i] + (a << t);
        }
        for (u i = 0; i < m; i++) {
            u y = cell(location[power[i]], g.code[i]);
            memory[location[i]] = y;
            assert(get(location[i], y) == g.code[i]);
        }
    }
    template <u K> Starts<K> starts() const {
        assert(K == k);
        Starts<K> z{};
        for (u j = 0, x = g.primary; j < K; j++, x = g.P[x])
            z[j] = location[x];
        return z;
    }
};
template <u p, u h> inline u unpack(u x, u y) {
    constexpr u bits = 25 + p - 32;
    return (y >> p) | ((((x >> h) ^ y) & ((1u << bits) - 1)) << (32 - p));
}
template <u K, u p, u h>
[[gnu::noipa]] u deliver32(const u *__restrict memory, u n, Starts<K> &seed,
                           b *__restrict begin) {
    static_assert(p <= 21 && p >= 18);
    ReleaseWriter<Overlap> w{begin};
    auto x = seed;
    constexpr u mask = (1u << p) - 1;
    for (u i = 0; i < n / K; i++) {
        auto z = x;
        for (u j = 0; j < K; j++)
            x[j] = memory[z[j] & mask];
        for (u j = 0; j < K; j++)
            w.emit(colour::decode(unpack<p, h>(z[j], x[j])));
    }
    for (u j = 0; j < n % K; j++) {
        u z = x[j];
        x[j] = memory[z & mask];
        w.emit(colour::decode(unpack<p, h>(z, x[j])));
    }
    for (u j = 0; j < K; j++)
        seed[j] = x[j] & mask;
    return u(w.end() - begin);
}
template <u K>
[[gnu::noipa]] u deliver64(const wide *__restrict memory, u n, Starts<K> &seed,
                           b *__restrict begin) {
    ReleaseWriter<Overlap> w{begin};
    auto x = seed;
    for (u i = 0; i < n / K; i++) {
        wide z[K]{};
        for (u j = 0; j < K; j++)
            z[j] = memory[x[j]];
        for (u j = 0; j < K; j++)
            x[j] = u(z[j]);
        for (u j = 0; j < K; j++)
            w.emit(colour::decode(u(z[j] >> 32)));
    }
    for (u j = 0; j < n % K; j++) {
        auto z = memory[x[j]];
        x[j] = u(z);
        w.emit(colour::decode(u(z >> 32)));
    }
    seed = x;
    return u(w.end() - begin);
}
} // namespace colour

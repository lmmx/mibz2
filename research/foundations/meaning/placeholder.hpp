#pragma once
#include "clearance.hpp"
namespace settlement {
// Only the chosen rank digits enter this object. Never use the full addresses
// in ranking during a reveal. All low address bits of active positions are removed.
struct Ranked {
    static constexpr u empty = 16;
    u n = 0;
    std::array<u, 16> rank{}, size{}, from{}, pos{};
    void read(const Slot &s) {
        reorder::Hidden z;
        z.unpack(s.header(), s);
        n = z.k;
        for (u h = 0; h < z.t; h++) {
            u a = z.offset[h], e = z.offset[h + 1], m = e - a;
            auto digit = reorder::Hidden::rank(s, a, e);
            std::array<u, 16> unassigned{};
            std::iota(unassigned.begin(), unassigned.end(), 0u);
            for (u j = a; j < e; j++) {
                auto scale = fact(e - 1 - j);
                u i = u(digit / scale);
                digit %= scale;
                assert(i < e - j);
                rank[j] = unassigned[i];
                size[j] = m;
                from[j] = a;
                pos[a + rank[j]] = j;
                for (u p = i; p + 1 < e - j; p++)
                    unassigned[p] = unassigned[p + 1];
            }
            assert(!digit);
        }
    }
    // k is a physical position. Mask is of already committed physical positions.
    u end(u k, u committed) const {
        u a = from[k], s = rank[k] + 1;
        assert(k < n && !(committed >> k & 1));
        while (s < size[k] && !(committed >> pos[a + s] & 1))
            s++;
        return s;
    }
    void init(Slot &s) const {
        for (u i = 0; i < n; i++)
            s.a[i] = (s.a[i] & ~address) | rank[i];
    }
    template <class Store> u add(Slot &s, u p, u actual, u committed, Store write) const {
        u a = from[p], r = rank[p], limit = end(p, committed);
        assert((s.a[p] & address) <= actual && actual <= address);
        for (u i = limit; i-- > r;) {
            u j = pos[a + i];
            assert(j < n && !(committed >> j & 1));
            u newAddress = actual + (i - r);
            assert((s.a[j] & address) <= newAddress && newAddress <= address);
            s.a[j] = (s.a[j] & ~address) | newAddress;
            if (i)
                assert((s.a[pos[a + i - 1]] & address) < newAddress);
            if (i + 1 < size[j])
                assert((s.a[pos[a + i + 1]] & address) > newAddress);
            write(j, s.a[j]);
        }
        assert((s.a[p] & address) == actual);
        return limit - r;
    }
};
struct Bindings {
    const Delivery &d;
    const Link &link;
    u k, look = 0;
    V<u> inverse, active, nativerank, order;
    V<Ranked> rules;
    V<Slot> bare;
    Bindings(const Delivery &d, const Link &l, u k)
        : d(d), link(l), k(k), inverse(d.n, ~0u), active(d.s.size()), nativerank(d.s.size()),
          order(d.s.size(), ~0u), bare(l.table) {
        for (u j = 0; j < d.active; j++)
            nativerank[d.cursor[d.first[j]] / 16] = j + 1;
        for (u v : d.cursor) {
            u x = link.id[v], i = x / 16;
            assert(i == v / 16 && x < d.n && inverse[x] == ~0u);
            inverse[x] = v;
            active[i] |= 1u << (x & 15);
            bare[i].a[x & 15] &= ~address;
        }
        for (u i : d.first) {
            u y = d.cursor[i] / 16;
            if ((bare[y].header() & 255) >= 248) {
                order[y] = rules.size();
                Ranked r;
                r.read(link.table[y]);
                rules.push_back(r);
                assert(active[y] == (1u << r.n) - 1);
                r.init(bare[y]);
            }
        }
    }
    // This offline scan calculates how much source information a field asks for.
    // The physical filler checks readiness by chasing only the installed source entries.
    void demands(Instance &a) const {
        V<u> committed(d.s.size());
        u need = 0, reach = 0;
        for (u i = 0; i < d.m; i++) {
            u v = d.cursor[i], x = link.id[v], line = x / 16, j = x & 15;
            assert((committed[line] == 0) == bool(d.fresh[i]));
            auto &f = a.fields[i];
            f.lineHalf = x / 8;
            f.first = d.fresh[i];
            while (reach < std::min(d.m, i + k)) {
                need = std::max(need, nativerank[d.cursor[reach++] / 16]);
            }
            f.admit = need;
            f.required = 0;
            for (u h = 0; h < k; h++)
                f.required = std::max(f.required, nativerank[d.cursor[(i + h) % d.m] / 16]);
            assert(f.required && f.required <= need);
            f.ordered = order[line] != ~0u;
            if (f.ordered && !f.first) {
                auto &r = rules[order[line]];
                f.extra = r.end(j, committed[line]) - r.rank[j];
            }
            assert(!(committed[line] >> j & 1));
            committed[line] |= 1u << j;
        }
        assert(committed == active);
    }
};
} // namespace settlement

#pragma once
#include "slots.hpp"

namespace translation {
using namespace events;
constexpr u length = 1024, pages = (address + 1) / length;
constexpr u none = ~0u;
struct Fibre {
    u start, end;
    // Physical positions in order of the required digit.
    std::array<u, 16> at{};
    // Actual targets in logical source order, before assigning within any group.
    std::array<u, 16> dst{};
    u need = 0, round = 0;
    V<u> users{};
};

struct Policy {
    u count, n, m;
    u redirects = 0, peak = 0, unresolved = 0, positions = 0;
    V<u> maxcopy, first;
    Bytes redirect;
    Policy(u n)
        : count((n + length - 1) / length), n(n), m(count), maxcopy(m), first(m), redirect(n) {}
    void finish() {
        for (u i = 0; i < m; i++) {
            first[i] = count;
            count += maxcopy[i];
            peak = std::max(peak, maxcopy[i]);
        }
    }
    // A source position is logical, and its target may already be assigned.
    u key(u x, u y) const {
        u index = redirect[x];
        if (!index)
            return y;
        u p = y / length;
        assert(index <= maxcopy[p]);
        return (first[p] + index - 1) * length + y % length;
    }
    V<u> mapping() const {
        V<u> p(count);
        std::iota(p.begin(), p.end(), 0u);
        for (u j = 0; j < m; j++)
            for (u q = 0; q < maxcopy[j]; q++)
                p[first[j] + q] = j;
        return p;
    }
};

struct Plan {
    const V<Slot> &s;
    u n, k, primary;
    V<Fibre> group;
    V<u> part;
    V<u> order;
    u ties = 0, deep = 0, moving = 0, ranked = 0;
    u step(u x) const {
        u y = s[x / 16].a[x % 16] & 0x3fffffff;
        assert(x < n && y < n);
        return y;
    }
    u power(u x) const {
        for (u j = 0; j < k; j++)
            x = step(x);
        return x;
    }
    void row(u line) {
        auto &r = s[line];
        auto h = r.header();
        if ((h & 255) < 248)
            return;
        ranked++;
        reorder::Hidden g;
        g.unpack(h, r);
        for (u i = 0; i < g.t; i++) {
            u a = g.offset[i], e = g.offset[i + 1];
            if (e - a < 2)
                continue;
            u y = 16 * line;
            Fibre f{y + a, y + e};
            moving += e - a;
            u mask = 0;
            for (u j = a; j < e; j++) {
                part[y + j] = group.size();
                f.dst[j - a] = power(y + j);
                u digit = 0;
                for (u t = a; t < e; t++)
                    digit += (r.a[t] & address) < (r.a[j] & address);
                assert(!(mask >> digit & 1));
                mask |= 1u << digit;
                f.at[digit] = y + j;
            }
            group.push_back(std::move(f));
        }
    }
    Plan(const V<Slot> &s, u n, u primary, u k)
        : s(s), n(n), k(k), primary(primary), part(n, none) {
        // Analyse only occupied positions in comparison rows. Every such
        // row records its own occupancy. No visit-order or mask input.
        for (u i = 0; i < s.size(); i++)
            row(i);
        for (u i = 0; i < group.size(); i++) {
            auto &g = group[i];
            for (u j = 0; j < g.end - g.start; j++) {
                u y = part[g.dst[j]];
                if (y == none)
                    continue;
                for (u z = 0; z < j; z++) {
                    if (part[g.dst[z]] != y)
                        continue;
                    ties++;
                    group[y].users.push_back(i);
                    g.need++;
                }
            }
            if (!g.need)
                order.push_back(i);
        }
        // These depths let the experiment vary the permitted number of
        // conventional rounds. Zero rounds never needs this peeling.
        for (u i = 0; i < order.size(); i++) {
            auto &g = group[order[i]];
            g.round++;
            deep = std::max(deep, g.round);
            for (u parent : g.users) {
                auto &p = group[parent];
                p.round = std::max(p.round, g.round);
                if (!--p.need)
                    order.push_back(parent);
            }
        }
        for (auto &g : group)
            if (g.need)
                g.round = none;
    }
    Policy policy(u rounds) const {
        Policy r(n);
        for (auto &g : group) {
            if (g.round <= rounds)
                continue;
            r.unresolved++;
            r.positions += g.end - g.start;
            for (u j = 0; j < g.end - g.start; j++) {
                u y = g.dst[j], t = part[y], v = 0;
                if (t == none || group[t].round <= rounds)
                    continue;
                for (u z = 0; z < j; z++)
                    v += part[g.dst[z]] == t;
                if (!v)
                    continue;
                r.redirect[g.start + j] = b(v);
                r.redirects++;
                r.maxcopy[y / length] = std::max(r.maxcopy[y / length], v);
            }
        }
        r.finish();
        return r;
    }
    // Assign the required digit by sorting the target keys after the
    // choice of aliases. All undecided comparisons are now strict.
    V<u> assign(u rounds, const Policy &r) const {
        V<u> id(n);
        std::iota(id.begin(), id.end(), 0u);
        auto apply = [&](const Fibre &g) {
            u a = g.start, e = g.end;
            u raw[16]{};
            for (u j = a; j < e; j++)
                raw[j - a] = r.key(j, id[g.dst[j - a]]);
            u mask = 0;
            for (u j = 0; j < e - a; j++) {
                u digit = 0;
                for (u t = 0; t < e - a; t++)
                    digit += raw[t] < raw[j];
                assert(!(mask >> digit & 1));
                mask |= 1u << digit;
                id[a + j] = g.at[digit];
            }
        };
        for (u j : order)
            if (group[j].round <= rounds)
                apply(group[j]);
        for (auto &g : group)
            if (g.round > rounds)
                apply(g);
        for (auto &g : group) {
            for (u i = 0; i < g.end - g.start; i++) {
                u x = g.start + i;
                auto v = r.key(x, id[g.dst[i]]);
                u rank = 0;
                for (u t = 0; t < g.end - g.start; t++)
                    rank += r.key(g.start + t, id[g.dst[t]]) < v;
                assert(id[x] == g.at[rank]);
            }
        }
        return id;
    }
};
} // namespace translation

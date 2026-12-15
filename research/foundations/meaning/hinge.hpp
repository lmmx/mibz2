#pragma once
#include "placeholder.hpp"
namespace settlement {
// A fibre is split once into lower and upper pieces. Transform the latter
// back to lower-envelope notation by reversing both axes.
struct Hinge {
    const Ranked &r;
    u start, rank, length, base;
    bool reverse;
    Hinge(const Ranked &rule, u j, bool split = true) : r(rule) {
        u m = r.size[j], cut = split ? m / 2 : m;
        reverse = r.rank[j] >= cut;
        rank = reverse ? m - r.rank[j] - 1 : r.rank[j];
        length = reverse ? m - cut : cut;
        start = r.from[j] + (reverse ? m - 1 : 0);
        base = r.from[j] + (reverse ? cut : 0);
        assert(slot(rank) == j);
    }
    u slot(u i) const {
        assert(i < length);
        return r.pos[reverse ? start - i : start + i];
    }
    u orient(u y, u n) const {
        assert(y < n);
        return reverse ? n - y - 1 : y;
    }
};
inline void add_reaches(const Bindings &x, Instance &a, bool split) {
    V<u> threshold(x.d.n);
    for (u i = 0; i < a.m; i++) {
        u loc = x.link.id[x.d.cursor[i]];
        threshold[loc] = a.fields[i].required;
    }
    for (u i = 0; i < a.m; i++) {
        auto &f = a.fields[i];
        if (!f.ordered || f.first)
            continue;
        u loc = x.link.id[x.d.cursor[i]], line = loc / 16;
        Hinge h(x.rules[x.order[line]], loc & 15, split);
        f.extra = a.reaches.size();
        Reach s;
        s.offset = line * 16 + h.base + h.rank;
        s.length = h.length - h.rank;
        u need = ~0u;
        for (u j = h.rank; j < h.length; j++) {
            need = std::min(need, threshold[line * 16 + h.slot(j)]);
            s.threshold[j - h.rank] = need;
        }
        a.reaches.push_back(s);
    }
}
} // namespace settlement

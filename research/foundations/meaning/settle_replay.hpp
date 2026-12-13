#pragma once
#include "hinge.hpp"
namespace settlement {
// As in the comparison clock, snapshots are taken atomically at request dates.
// Write the schedule at the earliest available slots, possibly many visits ahead.
struct Replay {
    const Bindings &x;
    const Delivery &d;
    const Instance &a;
    const Demand &payload;
    const Cost &schedule;
    V<Slot> native, final;
    V<u> known;
    Bytes received;
    u readpos = 0, paid = 0, copies = 0, repairs = 0, scalars = 0, reused = 0, commits = 0,
      early = 0;
    u last = 256, count = 0;
    u lanes[4]{};
    Replay(const Bindings &x, const Instance &a, const Demand &payload, const Cost &z)
        : x(x), d(x.d), a(a), payload(payload), schedule(z), native(d.s.size()),
          final(d.s.size()), known(d.s.size()) {
        for (u j = 0; j < x.k; j++)
            lanes[j] = x.link.id[d.cursor[j % d.m]];
        received.reserve(payload.output.size());
    }
    void observe() {
        u i = readpos++;
        u &ch = lanes[i % x.k];
        u loc = ch;
        assert(loc < d.n && loc == x.link.id[d.cursor[i]]);
        u y = loc / 16, j = loc & 15;
        const Slot &row = final[y];
        ch = row.a[j] & address;
        assert(ch == x.link.id[d.cursor[(i + x.k) % d.m]]);
        auto word = reorder::decode(row, j);
        u source = d.cursor[i];
        auto old = reorder::decode(d.s[source / 16], source & 15);
        assert(word.d == old.d && word.high(word.d) == old.high(word.d));
        for (u l = 0; l < word.d; l++) {
            auto val = b(word.word >> 16);
            word.word <<= 8;
            if (count == 4) {
                received.insert(received.end(), val, b(last));
                count = 0;
                last = 256;
            } else {
                received.push_back(val);
                count = val == last ? count + 1 : 1;
                last = val;
            }
        }
        assert(received.size() == payload.begin[i] + payload.amount[i]);
    }
    inline void charge(u due) {
        while (readpos < d.m && paid >= schedule.lead + a.available[readpos])
            observe();
        // The store is now placed in the next slot. It is required strictly
        // before request due, in this chronology of virtual deadlines.
        assert(due >= readpos && paid < schedule.lead + a.available[due]);
        early = std::max(early, due - readpos);
        paid++;
    }
    void ensure(u needed, u i) {
        while (copies < needed) {
            u line = d.cursor[d.first[copies]] / 16;
            assert(x.nativerank[line] == copies + 1);
            for (u h : {0, 8}) {
                charge(i);
                std::memcpy(native[line].a + h, d.s[line].a + h, 32);
            }
            copies++;
        }
    }
    // Compute only from paid native edges, with the supplied binding and slot mask.
    u get(u loc) const {
        u v = x.inverse[loc];
        assert(v < d.n);
        for (u j = 0; j < x.k; j++) {
            assert(x.nativerank[v / 16]);
            if (x.nativerank[v / 16] > copies)
                return ~0u;
            v = native[v / 16].a[v & 15] & address;
            assert(v < d.n);
        }
        return x.link.id[v];
    }
    void half(u line, u h, const Slot &s, u i) {
        charge(i);
        std::memcpy(final[line].a + h, s.a + h, 32);
    }
    void advance(u line, u h, Slot &v) {
        u todo = x.active[line] & ~known[line] & (255u << h);
        for (; todo; todo &= todo - 1) {
            u p = std::countr_zero(todo);
            u y = get(16 * line + p);
            if (y == ~0u)
                continue;
            v.a[p] = (v.a[p] & ~address) | y;
            known[line] |= 1u << p;
            commits++;
        }
    }
    bool split = true;
    // Store all fields at a first touch. At a later touch, the ready fields
    // of one changed interval become final, any others remain lower bounds.
    void ordered(u i, u line, u j, bool first) {
        const auto &r = x.rules[x.order[line]];
        auto &prior = known[line];
        Slot s = first ? x.bare[line] : final[line];
        if (!first && (prior >> j & 1)) {
            reused++;
            return;
        }
        auto check = [&](u p) {
            u a = r.from[p], t = r.rank[p], v = s.a[p] & address;
            if (t)
                assert((s.a[r.pos[a + t - 1]] & address) < v);
            if (t + 1 < r.size[p])
                assert((s.a[r.pos[a + t + 1]] & address) > v);
        };
        if (first) {
            for (u q = 0; q < r.n; q++) {
                Hinge h(r, q, split);
                if (h.rank)
                    continue;
                u slack = 0;
                for (u z = 0; z < h.length; z++) {
                    u t = h.slot(z), value = get(16 * line + t);
                    if (value != ~0u) {
                        assert(h.orient(value, d.n) >= z + slack);
                        slack = h.orient(value, d.n) - z;
                        prior |= 1u << t;
                        commits++;
                    }
                    s.a[t] = (s.a[t] & ~address) | h.orient(slack + z, d.n);
                }
            }
            for (u q = 0; q < r.n; q++)
                check(q);
            half(line, 0, s, i);
            half(line, 8, s, i);
        } else {
            Hinge h(r, j, split);
            u end = h.rank, slack = 0;
            u update[16]{};
            while (end < h.length && !(prior >> h.slot(end) & 1)) {
                u t = h.slot(end), got = get(16 * line + t);
                if (got != ~0u) {
                    assert(h.orient(got, d.n) >= end + slack);
                    slack = h.orient(got, d.n) - end;
                    prior |= 1u << t;
                    commits++;
                } else
                    assert(end > h.rank);
                u v = h.orient(slack + end, d.n);
                assert(h.orient(s.a[t] & address, d.n) <= slack + end);
                update[end] = (s.a[t] & ~address) | v;
                end++;
            }
            for (u z = end; z-- > h.rank;) {
                u t = h.slot(z);
                s.a[t] = update[z];
                check(t);
                charge(i);
                final[line].a[t] = s.a[t];
                scalars++;
            }
        }
    }
    wide run() {
        for (u i = 0; i < d.m; i++) {
            ensure(schedule.profile[i], i);
            u where = x.link.id[d.cursor[i]], line = where / 16, j = where & 15;
            auto f = a.fields[i];
            assert(copies >= f.admit);
            if (f.ordered && !a.reaches.empty())
                ordered(i, line, j, f.first);
            else if (f.ordered) {
                Slot s = f.first ? x.bare[line] : final[line];
                auto &r = x.rules[x.order[line]];
                u y = get(where);
                assert(y != ~0u);
                u units = r.add(s, j, y, known[line], [&](u p, u field) {
                    if (f.first)
                        return;
                    charge(i);
                    final[line].a[p] = field;
                    scalars++;
                });
                if (f.first) {
                    half(line, 0, s, i);
                    half(line, 8, s, i);
                } else
                    assert(units == f.extra);
                known[line] |= 1u << j;
                commits++;
            } else if (f.first) {
                Slot s = x.bare[line];
                advance(line, 0, s);
                advance(line, 8, s);
                half(line, 0, s, i);
                half(line, 8, s, i);
            } else if (!(known[line] >> j & 1)) {
                Slot s = final[line];
                advance(line, j & 8, s);
                half(line, j & 8, s, i);
                repairs++;
            } else
                reused++;
            assert(known[line] >> j & 1);
        }
        while (readpos < d.m)
            observe();
        assert(received == payload.output && count != 4 && known == x.active);
        assert(copies == d.active && commits == d.m);
        assert(repairs + scalars == schedule.updates &&
               paid == 4 * d.active + schedule.updates);
        for (u j = 0; j < x.k; j++)
            assert(lanes[(d.m + j) % x.k] == x.link.id[d.cursor[j % d.m]]);
        for (u i : d.first) {
            u line = d.cursor[i] / 16;
            assert(!std::memcmp(&final[line], &x.link.table[line], 64));
        }
        u crc = ~0u;
        for (b v : received)
            crc = feed(crc, v);
        assert(~crc == d.expected);
        return room::consume(received);
    }
};
} // namespace settlement

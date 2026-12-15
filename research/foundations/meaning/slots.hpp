#pragma once
#include "clearance.hpp"
#include <deque>
namespace events {
using namespace settlement;

inline bool hidden(const Slot &s) {
    return (s.header() & 255) >= 248;
}

// The recipient's local representative. No powered assignment.
inline u name(const Slot &s, u x) {
    if (!hidden(s))
        return x;
    reorder::Hidden g;
    g.unpack(s.header(), s);
    u j = x % 16;
    // Mono and bin rows have unused padded slots at zero. Any path
    // starting there is irrelevant. Only genuine native links enter here.
    assert(j < g.k);
    u i = 0;
    while (g.offset[i + 1] <= j)
        ++i;
    u a = g.offset[i];
    for (u b = a + 1; b < g.offset[i + 1]; b++)
        if ((s.a[b] & address) < (s.a[a] & address))
            a = b;
    return x - j + a;
}
inline void put(Slot &s, u j, u value) {
    assert(value <= address);
    s.a[j] = (s.a[j] & ~address) | value;
}
// Distance from U depends only on the count above this native value.
inline Slot frame(const Slot &native) {
    Slot t = native;
    reorder::Hidden g;
    g.unpack(t.header(), t);
    for (u i = 0; i < g.t; i++) {
        u a = g.offset[i], e = g.offset[i + 1];
        for (u j = a; j < e; j++) {
            u rank = 0;
            for (u z = a; z < e; z++)
                rank += (native.a[z] & address) < (native.a[j] & address);
            put(t, j, rank ? address + 1 - (e - a) + rank : 0);
        }
        assert(reorder::Hidden::rank(t, a, e) == reorder::Hidden::rank(native, a, e));
    }
    return t;
}
inline u count(const Slot &s) {
    u t = s.header() & 255;
    assert(t < 248);
    if (t <= 152 || reorder::Bin11::key(t) >= 0)
        return 16;
    assert(t <= 242);
    return (t - 153) % 15 + 1;
}

// Reserve exactly issue[i]-1 for every non-first visit to a hidden line.
// All other ticks, including the other ticks of a gap, retain output priority.
struct Clock2 {
    V<u> free;
    u booked = 0, displaced = 0, peak = 0, finish = 0, aliases = 0, changed = 0, conflict = 0;
    Clock2(const Delivery &d, const Demand &a, u k, const Clock &clock) : free(d.m) {
        u time = 0, cursor = 0, pending = 0, slots = 0;
        auto until = [&](u to) {
            assert(to >= time);
            u out = std::min(to - time, pending);
            pending -= out;
            slots += to - time - out;
            time = to;
        };
        auto release = [&]() {
            until(clock.retire[cursor]);
            pending += a.bytes[cursor + 1] - a.bytes[cursor];
            peak = std::max(peak, pending);
            ++cursor;
        };
        V<u> latest(d.n, d.m);
        for (u i = 0; i < d.m; i++) {
            u x = d.cursor[i], y = x / 16;
            if (hidden(d.s[y])) {
                auto v = name(d.s[y], x);
                u &before = latest[v];
                if (before < d.m) {
                    aliases++;
                    auto trg = [&](u q) {
                        u w = d.cursor[(q + k) % d.m];
                        return name(d.s[w / 16], w);
                    };
                    if (trg(i) != trg(before)) {
                        changed++;
                        conflict += clock.free[i] == clock.free[before];
                    }
                }
                before = i;
                if (!d.fresh[i]) {
                    u at = clock.issue[i] - 1;
                    assert(i && at >= clock.issue[i - 1]);
                    while (cursor < d.m && clock.retire[cursor] <= at)
                        release();
                    until(at);
                    displaced += pending > 0;
                    booked++;
                    time++;
                }
            }
            while (cursor < d.m && clock.retire[cursor] <= clock.issue[i])
                release();
            until(clock.issue[i]);
            free[i] = slots;
            assert(slots <= clock.free[i]);
        }
        while (cursor < d.m)
            release();
        finish = time + pending;
        assert(finish == booked + slots + a.bytes.back());
        assert(peak >= clock.pending && finish >= clock.finish);
        if (!booked)
            assert(free == clock.free && peak == clock.pending && finish == clock.finish);
    }
};
inline void demands(Instance &a, const Delivery &d, u k) {
    V<u> rank(d.s.size());
    for (u j = 0; j < d.active; j++)
        rank[d.cursor[d.first[j]] / 16] = j + 1;
    u need = 0;
    for (u i = 0; i < d.m; i++) {
        auto &f = a.fields[i];
        u x = d.cursor[i];
        f.lineHalf = x / 8;
        f.first = d.fresh[i];
        f.ordered = hidden(d.s[x / 16]);
        // Include the target to learn the incoming physical name.
        for (u j = 0; j <= k; j++)
            f.required = std::max(f.required, rank[d.cursor[(i + j) % d.m] / 16]);
        need = std::max(need, f.required);
        f.admit = need;
    }
}
} // namespace events

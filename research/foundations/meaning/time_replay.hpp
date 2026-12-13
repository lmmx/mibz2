#pragma once
#include "slots.hpp"
namespace events {

// Auditor only. No plan, future name or answer returned.
struct Auditor {
    const Delivery &d;
    const Demand &a;
    const Instance &problem;
    const Clock2 &clock;
    u k, total, lead;
    Bytes out{};
    u last = 256, count = 0;
    void builder(u i, u x, bool first, bool ordered, u sources) const {
        assert(x == d.cursor[i] && first == bool(d.fresh[i]));
        auto f = problem.fields[i];
        assert(f.ordered == ordered && f.first == first && sources >= f.admit);
    }
    void copy(u q, u row) const { assert(q < d.active && row == d.cursor[d.first[q]] / 16); }
    u target(u i) const {
        auto x = d.cursor[i % d.m];
        return name(d.s[x / 16], x);
    }
    void see(u i, u x, u successor, Unit word, bool reserved) {
        auto v = d.cursor[i];
        assert(reserved == (!d.fresh[i] && hidden(d.s[v / 16])));
        assert(x == target(i) && successor == target(i + k));
        auto old = reorder::decode(d.s[v / 16], v % 16);
        assert(word.d == old.d && word.high(word.d) == old.high(word.d));
        for (u j = 0; j < word.d; j++) {
            auto val = b(word.word >> 16);
            word.word <<= 8;
            if (count == 4) {
                out.insert(out.end(), val, b(last));
                count = 0;
                last = 256;
            } else {
                out.push_back(val);
                count = val == last ? count + 1 : 1;
                last = val;
            }
        }
        assert(out.size() == a.begin[i] + a.amount[i]);
    }
    wide complete(u paid, u booked, u copied, u repairs) const {
        assert(booked == clock.booked && copied == d.active && repairs == total);
        assert(paid == 4 * d.active + total && !problem.available.empty());
        assert(count != 4 && out == a.output);
        u crc = ~0u;
        for (b v : out)
            crc = feed(crc, v);
        assert(~crc == d.expected);
        return room::consume(out);
    }
};

struct Ticket {
    u i, x, y;
};
// Controller state, arithmetic, native reads and availability of native
// lines on demand remain grants. Auditing access is isolated in Auditor.
struct Replay {
    u n, primary, m, k, lead;
    const V<Slot> &supply;
    const V<u> &free;
    const V<u> *profile;
    Auditor &audit;
    V<Slot> source, final;
    Bytes admitted, filled;
    std::deque<Ticket> pending{};
    u copies = 0, repairs = 0, booked = 0, peak = 0, advanced = 0, readpos = 0, paid = 0;
    u chase = 0, steps = 0, queries = 0;
    u lanes[4]{};
    u capacity = ~0u, elapsed = 0;
    Replay(u n, u primary, u m, u k, u lead, const V<Slot> &s, const V<u> &ticks,
           const V<u> *profile, Auditor &a)
        : n(n), primary(primary), m(m), k(k), lead(lead), supply(s), free(ticks),
          profile(profile), audit(a), source(s.size()), final(s.size()), admitted(s.size()),
          filled(s.size()) {
        assert(n + 15 <= address + 1 && k <= 4);
    }
    // A reserved ticket executes just before its issue. Ordinary work is
    // always complete to that point, even if no other store slot intervenes.
    void observe() {
        u i = readpos++;
        auto &x = lanes[i % k];
        bool reserve = !pending.empty() && pending.front().i == i;
        if (reserve) {
            auto w = pending.front();
            pending.pop_front();
            assert(x == w.x);
            put(final[w.x / 16], w.x % 16, w.y);
            booked++;
        }
        assert(x < n && filled[x / 16]);
        const auto &v = final[x / 16];
        u y = v.a[x % 16] & 0x3fffffff;
        auto ans = reorder::decode(v, x % 16);
        audit.see(i, x, y, ans, reserve);
        x = y;
    }
    void charge(u due) {
        while (readpos < m && elapsed >= lead + free[readpos])
            observe();
        assert(due >= readpos && elapsed < lead + free[due]);
        advanced = std::max(advanced, due - readpos);
        paid++;
        elapsed++;
    }
    void drain() {
        elapsed = std::max(elapsed, lead + free[readpos]);
        observe();
    }
    void push(Ticket w) {
        assert(readpos <= w.i);
        if (!capacity) {
            assert(pending.empty());
            while (readpos < w.i)
                drain();
            pending.push_back(w);
            drain();
            assert(pending.empty());
            return;
        }
        while (pending.size() >= capacity)
            drain();
        pending.push_back(w);
        peak = std::max(peak, u(pending.size()));
        assert(readpos <= w.i && elapsed <= lead + free[w.i]);
    }
    void ensure(u x, u due) {
        assert(x < n);
        u line = x / 16;
        if (admitted[line])
            return;
        audit.copy(copies, line);
        for (u h : {0, 8}) {
            charge(due);
            std::memcpy(source[line].a + h, supply[line].a + h, 32);
        }
        admitted[line] = 1;
        copies++;
    }
    u next(u x) {
        assert(x < n && admitted[x / 16]);
        steps++;
        u y = source[x / 16].a[x % 16] & 0x3fffffff;
        assert(y < n);
        return y;
    }
    u representative(u x) const {
        assert(x < n && admitted[x / 16]);
        return name(source[x / 16], x);
    }
    u get(u x) {
        queries++;
        for (u h = 0; h < k; h++) {
            if (!admitted[x / 16])
                return address;
            x = next(x);
        }
        if (!admitted[x / 16])
            return address;
        return representative(x);
    }
    void half(u line, u h, const Slot &s, u i) {
        charge(i);
        std::memcpy(final[line].a + h, s.a + h, 32);
    }
    void ordinary(Slot &s, u line, u h, u extent, bool fresh) {
        for (u j = h; j < std::min(extent, h + 8); j++) {
            u x = line * 16 + j;
            if (x >= n || (!fresh && (s.a[j] & address) != address))
                continue;
            put(s, j, get(x));
        }
    }
    wide run() {
        // The rolling window is v_i,...,v_{i+k}. Admission ahead of it
        // (optional profile) discovers each next line from the last one.
        u w[5] = {primary};
        for (u j = 0; j <= k; j++) {
            if (j)
                w[j] = next(w[j - 1]);
            ensure(w[j], 0);
            if (j < k)
                lanes[j] = representative(w[j]);
        }
        u frontier = w[k];
        for (u i = 0; i < m; i++) {
            if (i) {
                for (u j = 0; j < k; j++)
                    w[j] = w[j + 1];
                w[k] = next(w[k - 1]);
                ensure(w[k], i);
            }
            if (profile) {
                while (copies < (*profile)[i]) {
                    frontier = next(frontier);
                    chase++;
                    ensure(frontier, i);
                }
                assert(copies == (*profile)[i]);
            }
            u x = w[0], line = x / 16, j = x % 16;
            bool first = !filled[line], ordered = hidden(source[line]);
            audit.builder(i, x, first, ordered, copies);
            if (ordered) {
                u location = representative(x), y = representative(w[k]);
                if (!first) {
                    push({i, location, y});
                    continue;
                }
                Slot s = frame(source[line]);
                put(s, location % 16, y);
                half(line, 0, s, i);
                half(line, 8, s, i);
            } else {
                auto extent = count(source[line]);
                assert(j < extent);
                if (first) {
                    Slot s = source[line];
                    for (u h : {0, 8}) {
                        ordinary(s, line, h, extent, true);
                        half(line, h, s, i);
                    }
                } else if ((final[line].a[j] & address) == address) {
                    Slot s = final[line];
                    ordinary(s, line, j & 8, extent, false);
                    half(line, j & 8, s, i);
                    repairs++;
                }
                assert((final[line].a[j] & address) == representative(w[k]));
            }
            filled[line] = 1;
        }
        while (readpos < m)
            observe();
        assert(pending.empty());
        for (u j = 0; j < k; j++)
            assert(lanes[(m + j) % k] == audit.target(j));
        return audit.complete(paid, booked, copies, repairs);
    }
};
} // namespace events

#pragma once
// Linux, on the trusted comparison program only. One fixed set of views
// reused across every block, power and trial. No low-address requirement.
#include "slots.hpp"
#include "writer.hpp"
#include <sys/mman.h>
#include <unistd.h>
namespace windows {
using namespace events;
constexpr u page = 1024, mainSize = 576 * page, span = 28 * page, full = mainSize + 16 * span;
static_assert(full == address + 1 && sizeof(Slot) == 64);
struct Arena {
    static constexpr size_t bytes = size_t(full) * sizeof(u);
    Slot *s;
    Arena() {
        assert(sysconf(_SC_PAGESIZE) == 4096);
        int fd = memfd_create("mibz2_private_test", MFD_CLOEXEC);
        assert(fd >= 0 && ftruncate(fd, mainSize * 4) == 0);
        void *start = mmap(nullptr, bytes, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        assert(start != MAP_FAILED);
        auto at = [&](u offset, u n) {
            assert(offset + n <= full && offset % page == 0 && n % page == 0);
            void *p = static_cast<unsigned char *>(start) + 4 * offset;
            // Replace only the subregions of this object's new reservation.
            auto out = mmap(p, n * 4, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_FIXED, fd, 0);
            assert(out == p);
        };
        at(0, mainSize);
        for (u j = 0; j < 16; j++)
            at(mainSize + j * span, span);
        assert(close(fd) == 0);
        s = static_cast<Slot *>(start);
        // Write in the base pages, then check all views before the test.
        auto q = reinterpret_cast<volatile u *>(s);
        for (u i = 0; i < span; i++)
            q[i] = i * 519427u + 11;
        for (u j = 0; j < 16; j++)
            for (u i = 0; i < span; i++)
                assert(q[mainSize + j * span + i] == i * 519427u + 11);
    }
    ~Arena() { assert(munmap(s, bytes) == 0); }
    Arena(const Arena &) = delete;
    Arena &operator=(const Arena &) = delete;
};
inline u project(u x) {
    assert(x < full);
    return x < mainSize ? x : (x - mainSize) % span;
}

template <u K> struct Write {
    const V<Slot> &s;
    u n, primary;
    Bytes selected;
    V<u> place;
    Starts<K> initial{}, logical{};
    u focus = 0, physical = 0, marked = 0;
    Write(const V<Slot> &s, u n, u primary)
        : s(s), n(n), primary(primary), selected(s.size()), place(s.size(), ~0u) {}
    // No use of the hidden visit order, live mask or digit binding.
    u step(u x) const {
        assert(x < n);
        u y = s[x / 16].a[x % 16] & 0x3fffffff;
        assert(y < n);
        return y;
    }
    u power(u x) const {
        for (u j = 0; j < K; j++)
            x = step(x);
        return x;
    }
    u where(u x) const {
        assert(x < n && place[x / 16] != ~0u);
        return place[x / 16] * 16 + x % 16;
    }
    void scan() {
        // Empty rows are entirely zero. A genuinely active all-zero
        // row must be primary or reachable from a nonzero row. A
        // padded position on a header-only row points to zero.
        selected[primary / 16] = selected[0] = 1;
        for (u i = 0; i < s.size(); i++) {
            auto &v = s[i];
            u present = 0;
            for (u w : v.a)
                present |= w;
            if (!present)
                continue;
            selected[i] |= 1;
            if (hidden(v)) {
                reorder::Hidden g;
                g.unpack(v.header(), v);
                for (u j = 0; j < g.k; j++)
                    selected[step(i * 16 + j) / 16] |= 1;
                for (u h = 0; h < g.t; h++) {
                    u a = g.offset[h], e = g.offset[h + 1];
                    if (e - a <= 1)
                        continue;
                    for (u j = a; j < e; j++)
                        selected[power(i * 16 + j) / 16] |= 2;
                }
            } else {
                u end = std::min(count(v), n - i * 16);
                for (u j = 0; j < end; j++)
                    selected[step(i * 16 + j) / 16] |= 1;
            }
        }
        for (u i = 0; i < s.size(); i++)
            if (selected[i] & 2)
                place[i] = focus++;
        physical = focus;
        for (u i = 0; i < s.size(); i++)
            if (selected[i] == 1)
                place[i] = physical++;
        assert(focus * 16 <= span && physical * 16 <= mainSize);
        u y = primary;
        for (u i = 0; i < K; i++) {
            logical[i] = y;
            initial[i] = where(y);
            y = step(y);
        }
    }
    void write(Slot *out) {
        for (u i = 0; i < s.size(); i++) {
            if (!selected[i])
                continue;
            Slot v = s[i];
            if (hidden(v)) {
                reorder::Hidden g;
                g.unpack(v.header(), v);
                for (u h = 0; h < g.t; h++) {
                    u a = g.offset[h], e = g.offset[h + 1];
                    for (u j = a; j < e; j++) {
                        u dst = power(16 * i + j);
                        u encoded = where(dst);
                        if (e - a > 1) {
                            // Here the native program supplies the digit. Its
                            // ordinals could as well come straight from a payload.
                            u rank = 0;
                            for (u r = a; r < e; r++)
                                rank += (s[i].a[r] & address) < (s[i].a[j] & address);
                            assert(encoded < span);
                            encoded += mainSize + rank * span;
                            for (u q = 0; q < K; q++)
                                if (logical[q] == dst)
                                    initial[q] = encoded;
                            marked++;
                        }
                        put(v, j, encoded);
                    }
                    assert(reorder::Hidden::rank(v, a, e) == reorder::Hidden::rank(s[i], a, e));
                }
            } else {
                u end = std::min(count(v), n - i * 16);
                for (u j = 0; j < end; j++)
                    put(v, j, where(power(16 * i + j)));
            }
            out[place[i]] = v;
        }
    }
};
struct Stats {
    u base = 0, live = 0, pages = 0, extra = 0, alias = 0, initial = 0, logical = 0;
};
// Counters are distinct pages and lines consulted by actual requests,
// not translation misses or delays. The cursor is for independent auditing.
template <u K> Stats verify(const Write<K> &w, const Slot *s, const Delivery &d) {
    Stats r;
    Bytes a(full / page), p(full / page), v(full / page), seen(full / 16), t(full / 16),
        taken(full);
    auto x = w.initial;
    for (u q : x)
        r.initial += q >= mainSize;
    for (u i = 0; i < d.m; i++) {
        u old = d.cursor[i], y = x[i % K], z = project(y);
        assert(z == w.where(old) && !taken[y]++);
        if (!seen[z / 16]++)
            r.live++;
        if (!t[y / 16]++)
            r.logical++;
        a[old / page] = 1;
        p[z / page] = v[y / page] = 1;
        const auto &row = s[y / 16];
        assert(!std::memcmp(&row, s + z / 16, 64));
        auto got = reorder::decode(row, y % 16);
        auto ref = reorder::decode(d.s[old / 16], old % 16);
        assert(got.d == ref.d && got.high(got.d) == ref.high(ref.d));
        x[i % K] = row.a[y % 16] & 0x3fffffff;
        r.alias += y >= mainSize;
    }
    r.base = std::count(a.begin(), a.end(), 1);
    r.pages = std::count(p.begin(), p.end(), 1);
    r.extra = std::count(v.begin(), v.end(), 1);
    assert(r.alias == w.marked && r.live == d.active);
    for (u j = 0; j < K; j++)
        assert(x[(d.m + j) % K] == w.initial[j]);
    return r;
}
} // namespace windows

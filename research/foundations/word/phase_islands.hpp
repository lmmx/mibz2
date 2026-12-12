#pragma once
#include "phase.hpp"
namespace islands {
using namespace phase;
// Position 0 is the first bit. Word positions increase towards less
// significant source bits in Input. Use the opposite order internally.
inline U flip(U x) {
    auto swap_pairs = [](U z, int b, U m) { return ((z & m) << b) | ((z >> b) & m); };
    x = __builtin_bswap64(x);
    x = swap_pairs(x, 4, 0x0f0f0f0f0f0f0f0fULL);
    x = swap_pairs(x, 2, 0x3333333333333333ULL);
    return swap_pairs(x, 1, 0x5555555555555555ULL);
}
inline U mask(int z) {
    assert(0 <= z && z <= 64);
    return z == 64 ? ~U(0) : ((U(1) << z) - 1);
}
struct Stats {
    I blocks = 0, bits = 0, cells = 0, coarse = 0, all = 0, family = 0, kept = 0, tables = 0,
      profile = 0, checks = 0, intact = 0, extended = 0, stalled = 0, arcs = 0, universal = 0,
      queries = 0;
};
struct Point {
    int x, y;
    bool operator==(const Point &) const = default;
};
inline bool active(const Table &t) {
    if (t.lengths[0] + t.lengths[1] != 3)
        return false;
    for (int i : {0, 1})
        if (t.codes[i] != (t.lengths[i] == 1 ? 0 : 2))
            return false;
    return t.complete();
}
inline U slice(const Input &a, int p) {
    U x;
    memcpy(&x, a.v.data() + (p >> 3), 8);
    return flip(__builtin_bswap64(x) << (p & 7));
}
inline vector<Point> locate(const Input &a, int start, int end, Stats &st) {
    vector<Point> v;
    for (int p = start; p + 20 <= end; p += 32) {
        st.cells++;
        U x = slice(a, p);
        U ok = ~(x & (x >> 1));
        U two = ok & (ok >> 1), four = two & (two >> 2), eight = four & (four >> 4),
          sixteen = eight & (eight >> 8);
        U r = sixteen & ((two & (ok >> 2)) >> 16);
        for (U y = r & ~x & mask(min(32, end - p - 19)); y; y &= y - 1) {
            st.coarse++;
            int q = p + countr_zero(y);
            U z = slice(a, q);
            int d = min(39, end - q);
            int k = min(d, countr_zero(z & (z >> 1)));
            U zeros = (~z) & mask(k);
            // A zero at k is impossible at a double one.
            if (popcount(zeros) < 20)
                continue;
            for (int i = 0; i < 19; i++)
                zeros &= zeros - 1;
            v.push_back({q, q + countr_zero(zeros)});
        }
    }
    st.all += v.size();
    return v;
}
inline vector<Point> scalar(const Input &a, int start, int end) {
    vector<Point> v;
    deque<int> last;
    bool b = false;
    for (int i = start; i < end; i++) {
        if (a.peek(i, 1)) {
            if (b)
                last.clear();
            b = true;
        } else {
            b = false;
            last.push_back(i);
            if (last.size() == 20) {
                v.push_back({last.front(), i});
                last.pop_front();
            }
        }
    }
    return v;
}
struct Guard {
    Point z;
    U exception; // bit d-1, for a start d positions before z.x
    int tested;
    bool open;
    bool hit(int start) const {
        assert(start <= z.x);
        int d = z.x - start;
        if (!d)
            return true;
        if (d > tested)
            return !open;
        return !((exception >> (d - 1)) & 1);
    }
};
inline Guard scan(const Header &h, const Table &t, Point z, Stats &stats) {
    // A start escapes this witness iff an ordinary word eats the first zero.
    // EOB is treated as an ordinary word (it would already stop a full parse).
    int d = 0;
    U bad = 0;
    for (; d < 64 && z.x - d > h.start;) {
        int a = z.x - ++d;
        int q = t.load(h.data, a);
        assert(len(q));
        int delta = d - len(q);
        // End right at x, or consume x as a digit endpoint, succeeds.
        bool ignored = delta < 0 ? code(q) >= 2 : delta && ((bad >> (delta - 1)) & 1);
        if (ignored)
            bad |= U(1) << (d - 1);
        stats.arcs++;
        if (d >= t.width && !((bad >> (d - t.width)) & mask(t.width)))
            break;
    }
    // To extend the known table, keep the full width of predecessor offsets.
    // A yet earlier start j ending at j+width cannot jump over those bits.
    bool open = z.x - d > h.start && (d < t.width || ((bad >> (d - t.width)) & mask(t.width)));
    stats.profile++;
    stats.intact += !bad;
    stats.extended += !open;
    stats.stalled += open;
    return {z, bad, d, open};
}
// A word needs a zero, unless it is uniquely the all-ones code.
inline int price(const Input &a, int i, int j, int depth) {
    int x = j - i, ones = 0;
    for (; i < j; i += 56)
        ones += popcount(slice(a, i) & mask(min(j - i, 56)));
    return x - ones + ones / depth;
}
struct Test {
    const Header &h;
    vector<Point> point;
    vector<vector<Guard>> index;
    Stats &st;
    Test(const Header &h, Stats &st, bool audit = false) : h(h), index(h.t.size()), st(st) {
        st.blocks++;
        st.bits += h.end - h.start;
        point = locate(h.data, h.start, h.end, st);
        if (audit)
            assert(point == scalar(h.data, h.start, h.end));
        size_t picked = 0;
        for (int t = 0; t < int(h.t.size()); t++)
            if (!h.t[t].lut.empty() && active(h.t[t])) {
                st.tables++;
                for (auto p : point)
                    index[t].push_back(scan(h, h.t[t], p, st));
                picked++;
            }
        if (picked) {
            st.family++;
            st.kept += point.size();
        }
    }
    struct Status {
        bool plain = false, weighted = false, address = false, complete = false;
    };
    // Query with a hypothesized start of a homogeneous selector stretch
    // covering at least u non-EOB symbols. actual_end used only for auditing.
    Status ask(int t, int begin, int u, int actual_end) {
        Status q;
        if (u < 20 || index[t].empty())
            return q;
        st.queries++;
        auto &v = index[t];
        auto it = lower_bound(v.begin(), v.end(), begin,
                              [](const Guard &g, int b) { return g.z.x < b; });
        auto &a = h.t[t];
        int far = begin + a.width * (u - 20) + 1;
        for (; it != v.end() && it->z.x <= far; ++it) {
            auto [x, y] = it->z;
            st.checks++;
            if (!it->hit(begin))
                continue;
            bool covers = actual_end > y;
            q.complete |= covers;
            q.plain |= (x - begin + 20 <= u);
            q.weighted |= (price(h.data, begin, x, a.width) + 20 <= u);
            q.address |= covers && it->exception == 0;
            if (q.weighted)
                break;
        }
        assert(!q.plain || q.weighted);
        assert(!q.weighted || q.complete);
        return q;
    }
};
} // namespace islands

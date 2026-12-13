// Independent receiver for the fixed-window boundary receipts of research/foundations/tile
// (clock_tiles.hpp, read_tiles<true>). Written from the receipt format and bzip2's own
// canonical code assignment, not from test_clock_tiles.cpp: no right-numbered tree, no
// complement, no count of open branches. Trusted checked pin only; lab research fixture.
#pragma once
#include <cstdint>
#include <cstring>
#include <cstdlib>

namespace through {
using U = uint64_t;

// bzip2 canonical code: codes of length d follow all shorter codes, ascending symbol order
// inside a length, the next code doubled between lengths. For a d-bit value v,
// symbol = perm[v + delta[d]], delta[d] = (number of shorter codes) - (first code of length d).
struct Canon {
    int32_t delta[21];
    uint16_t perm[258];
    int32_t count[21], first[21];
    void build(const uint8_t *len, int alpha) {
        int32_t num[21] = {};
        for (int s = 0; s < alpha; s++) {
            if (len[s] < 1 || len[s] > 20)
                abort();
            num[len[s]]++;
        }
        int32_t code = 0, before = 0, at[21];
        for (int d = 1; d <= 20; d++) {
            first[d] = code;
            count[d] = num[d];
            delta[d] = before - code;
            at[d] = before;
            before += num[d];
            code = (code + num[d]) << 1;
        }
        for (int s = 0; s < alpha; s++)
            perm[at[len[s]]++] = uint16_t(s);
    }
};

// Bits [pos, pos+d) MSB-first, d <= 20. Needs 8 readable bytes from pos/8.
static inline uint32_t take(const uint8_t *base, int64_t pos, int d) {
    U u;
    memcpy(&u, base + (pos >> 3), 8);
    u = __builtin_bswap64(u) << (pos & 7);
    return uint32_t(u >> (64 - d));
}

// One block. `in`..`end` are its receipts, `pos` the first entropy bit, `groups[g]` the run
// order of tables (one per coalesced selector run). Writes one symbol per word including EOB.
// Returns the number written, or -1 on any inconsistency (the caller aborts).
template <bool Checked>
static inline int64_t recover(const uint8_t *base, int64_t pos, const U *in, const U *end,
                              const Canon *canon, const int *run_book, int n_runs,
                              uint16_t *out, int64_t cap, int eob) {
    int64_t w = 0;
    int r = 0;
    int64_t group = pos; // bit at which the current receipt's mask bit 0 ends a word
    const Canon *c = &canon[run_book[0]];
    auto emit = [&](int64_t stop) -> bool {
        int d = int(stop - pos);
        if (Checked && (d < 1 || d > 20 || w >= cap))
            return false;
        uint32_t v = take(base, pos, d);
        int32_t idx = int32_t(v) + c->delta[d];
        if (Checked && (uint32_t(v - c->first[d]) >= uint32_t(c->count[d])))
            return false;
        out[w++] = c->perm[idx];
        pos = stop;
        return true;
    };
    for (const U *p = in; p != end; ++p) {
        U e = *p;
        U m = e & ((U(1) << 56) - 1);
        while (m) {
            if (!emit(group + __builtin_ctzll(m) + 1))
                return -1;
            m &= m - 1;
        }
        unsigned top = unsigned(e >> 56);
        if (!top) {
            group += 56;
            continue;
        }
        int esc = top & 63;
        if (esc && !emit(pos + esc))
            return -1;
        group = pos;
        if (top & 64) {
            if (esc && out[w - 1] == eob)
                return (p + 1 == end) ? w : -1;
            if (++r >= n_runs)
                return -1;
            c = &canon[run_book[r]];
        }
    }
    return -1;
}
} // namespace through

#pragma once
namespace through {
// One block; arguments as recover.hpp's recover, plus per-book peek tables and a position
// buffer of at least words + 72 entries. Returns words written (EOB last) or -1.
template <int Map> static inline int64_t recover2d(const uint8_t *base, int64_t start, const U *in, const U *end,
                               const Canon *canon, const Peek *peek, const int *run_book,
                               int n_runs, uint16_t *out, int64_t cap, int eob, uint32_t *pos,
                               int64_t *longs) {
    int64_t k = 0, a = 0; // pos[k] = end of word k-1 (start of word k)
    int r = 0;
    uint32_t group = uint32_t(start);
    pos[0] = uint32_t(start);
    for (const U *p = in; p != end; ++p) {
        U e = *p;
        U m = e & ((U(1) << 56) - 1);
        uint32_t g1 = group + 1;
        uint32_t *q = pos + k + 1;
        k += __builtin_popcountll(m);
        if (k + 9 >= cap)
            return -1;
        while (m) { // eight unconditional stores per round (flatten)
            for (int t = 0; t < 8; t++) {
                q[t] = g1 + __builtin_ctzll(m | (U(1) << 63));
                m &= m - 1;
            }
            q += 8;
        }
        unsigned top = unsigned(e >> 56);
        if (!top) {
            group += 56;
            continue;
        }
        int esc = top & 63;
        if (esc) {
            pos[k + 1] = pos[k] + esc;
            k++;
        }
        group = pos[k];
        if (top & 64) {
            for (int t = 1; t <= 8; t++)
                pos[k + t] = pos[k];
            const int bk = run_book[r];
            int l = 0;
            if (Map == 1) l = map_run(base, pos, a, k, peek[bk], canon[bk], out);
            if (Map == 0) { for (int64_t j = a; j < k; j++) out[j] = 0; out[k-1] = eob * (p + 1 == end); }
            if (l < 0)
                return -1;
            *longs += l;
            a = k;
            if (esc && out[k - 1] == eob)
                return (p + 1 == end) ? k : -1;
            if (++r >= n_runs)
                return -1;
        }
    }
    return -1;
}
} // namespace through

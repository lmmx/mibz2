// Lab fixture for the checked full pin only. Scanner M is research/foundations/tile
// clock_tiles.hpp read_tiles<true>, unchanged; the receiver is recover.hpp.
#include "clock_tiles.hpp"
#include "recover2.hpp"
#include <time.h>
using namespace cone;
static Book books[6];
static through::Canon canon[6];
static through::Peek peek[6];
static uint32_t positions[900200 + 128];
static int receiver = 1;
extern "C" void through_mode(int m) { receiver = m; }
static Stretch runs[18002];
static int run_book[18002];
static U result[900200];
static U timing[8];
static U mark() {
    timespec tp;
    clock_gettime(CLOCK_MONOTONIC, &tp);
    return tp.tv_sec * 1000000000ULL + tp.tv_nsec;
}
extern "C" void through_timing(int reset, U *res) {
    if (reset)
        fill_n(timing, 8, U(0));
    else
        copy_n(timing, 8, res);
}
// Returns the number of symbols written to `syms` (EOB last) and the bit after EOB in *next.
extern "C" int64_t issue_syms(const Byte *data, size_t size, int pos, const Byte *lens,
                              int alpha, int used, const uint32_t *st, int n, uint16_t *syms,
                              int64_t cap, uint64_t *next) {
    auto a = mark();
    V l(alpha);
    for (int i = 0; i < 6; i++)
        if (used >> i & 1) {
            copy_n(lens + 258 * i, alpha, l.begin());
            books[i].build(l);
            canon[i].build(lens + 258 * i, alpha);
            if (receiver == 2)
                peek[i].build(canon[i]);
        }
    for (int j = 0; j < n; j++) {
        runs[j] = {(int)st[j] & 7, (int)(st[j] >> 8) * 50};
        run_book[j] = (int)st[j] & 7;
    }
    auto b = mark();
    auto r = read_tiles<true>(data, pos, books, runs, n, result);
    auto c = mark();
    if (r.at < pos || r.at + 80 > (int64_t)size * 8 || r.finish - result > 900200)
        abort();
    int64_t longs = 0;
    int64_t w = receiver == 2
                    ? through::recover2(data, pos, result, r.finish, canon, peek, run_book, n,
                                        syms, cap, alpha - 1, positions, &longs)
                    : through::recover<true>(data, pos, result, r.finish, canon, run_book, n,
                                             syms, cap, alpha - 1);
    auto d = mark();
    if (w != r.words)
        abort();
    timing[0] += b - a;
    timing[1] += c - b;
    timing[2] += d - c;
    timing[3] += w;
    timing[4] += r.finish - result;
    timing[5] += n;
    timing[6] += longs;
    *next = (U)r.at;
    return w;
}

// Used only with the pinned trusted full file. No support for partial or corrupt input.
#include "clock_tiles.hpp"
#include <time.h>
using namespace cone;
static Book books[6];
static Stretch runs[18002];
static U result[900200], timing[6];
static int mode;
static U mark() {
    timespec tp;
    clock_gettime(CLOCK_MONOTONIC, &tp);
    return tp.tv_sec * 1000000000ULL + tp.tv_nsec;
}
extern "C" void request(int m, U *res) {
    if (m == 0)
        copy_n(timing, 6, res);
    else {
        mode = m;
        fill_n(timing, 6, U(0));
    }
}
extern "C" U issue(const Byte *data, size_t size, int pos, const Byte *lens, int alpha,
                   int mask, const uint32_t *st, int n, uint16_t *syms) {
    auto a = mark();
    V l(alpha);
    for (int i = 0; i < 6; i++)
        if (mask >> i & 1) {
            copy_n(lens + 258 * i, alpha, l.begin());
            books[i].build(l);
        }
    for (int j = 0; j < n; j++)
        runs[j] = {(int)st[j] & 7, (int)(st[j] >> 8) * 50};
    auto b = mark();
    auto r = mode == 'A' ? read_tiles<false>(data, pos, books, runs, n, result)
                         : read_tiles(data, pos, books, runs, n, result);
    asm volatile("" ::"r"(result) : "memory");
    auto c = mark();
    if (r.at < pos || r.at + 80 > (int64_t)size * 8)
        abort();
    timing[0] += b - a;
    timing[1] += c - b;
    timing[2] += r.words;
    timing[3] += r.finish - result;
    timing[4] += r.at - pos;
    timing[5] += n;
    return (U(r.at) << 32) + r.words;
}

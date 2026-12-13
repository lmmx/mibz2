// Experimental, full pin verified before use, unshared caller.
#include "pieces.hpp"
#include <time.h>
using namespace piece;
static Script books[6];
static Dictionary dict[6];
static Stretch runs[18002];
static Dir dir[900200];
static Packet packbuf[900200];
static U timing[7];
static int mode;
static U mark() {
    timespec tp;
    clock_gettime(CLOCK_MONOTONIC, &tp);
    return tp.tv_sec * 1000000000ULL + tp.tv_nsec;
}
extern "C" void request(int m, U *res) {
    if (m == 0)
        copy_n(timing, 7, res);
    else {
        mode = m;
        fill_n(timing, 7, U(0));
    }
}
extern "C" U issue(const Byte *data, size_t size, int pos, const Byte *lens, int alpha,
                   int mask, const uint32_t *st, int n, uint16_t *syms, const Byte *seq) {
    auto a = mark();
    V l(alpha);
    for (int g = 0; g < 6; g++)
        if (mask >> g & 1) {
            copy_n(lens + 258 * g, alpha, l.begin());
            books[g].build(l);
        }
    for (int j = 0; j < n; ++j)
        runs[j] = {(int)st[j] & 7, (int)(st[j] >> 8) * 50};
    auto b = mark();
    auto r = scan(data, pos, books, runs, n, packbuf, dir);
    asm volatile("" ::"r"(packbuf), "r"(dir) : "memory");
    auto c = mark();
    if (r.at < pos || r.at + 80 > (int64_t)size * 8 || r.words > 900100)
        abort();
    for (int g = 0; g < 6; g++)
        if (mask >> g & 1)
            dict[g].build(books[g].m);
    auto d = mark();
    int got = spell(packbuf, dir, r.cuts, dict, syms);
    if (got != r.words)
        abort();
    auto e = mark();

    timing[0] += b - a;
    timing[1] += c - b;
    timing[2] += d - c;
    timing[3] += e - d;
    timing[4] += got;
    timing[5] += r.packets;
    timing[6] += r.cuts;
    return (U(r.at) << 32) + got;
}

// Single caller on the trusted complete pin only.
#include "early.hpp"
#include <time.h>
using namespace ticket;
static Program books[6];
static Book old[6];
static Stretch runs[18002];
static U result[900200], timing[6];
static Packet output[900200];
static Dir dir[900200];
static int mode;
static U mark() {
    timespec tp;
    clock_gettime(CLOCK_MONOTONIC, &tp);
    return tp.tv_sec * 1000000000ULL + tp.tv_nsec;
}
extern "C" void request(int m, U *res) {
    if (!m)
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
    for (int g = 0; g < 6; g++)
        if (mask >> g & 1) {
            copy_n(lens + 258 * g, alpha, l.begin());
            if (mode == 'M')
                old[g].build(l);
            else if (mode == 'P' || mode == 'Q')
                books[g].build<false>(l);
            else
                books[g].build<true>(l);
        }
    for (int j = 0; j < n; j++)
        runs[j] = {(int)st[j] & 7, (int)(st[j] >> 8) * 50};
    auto b = mark();
    Span r;
    if (mode == 'M') {
        auto x = read_tiles(data, pos, old, runs, n, result);
        r = {x.at, x.words, int(x.finish - result), n};
    } else
        r = mode == 'Q' || mode == 'S' ? early::scan(data, pos, books, runs, n, output, dir)
            : mode == 'P'              ? scan<false>(data, pos, books, runs, n, output, dir)
                                       : scan<true>(data, pos, books, runs, n, output, dir);
    asm volatile("" ::"r"(result), "r"(output), "r"(dir) : "memory");
    auto c = mark();
    if (r.at < pos || r.at + 80 > (int64_t)size * 8)
        abort();
    timing[0] += b - a;
    timing[1] += c - b;
    timing[2] += r.words;
    timing[3] += r.packets;
    timing[4] += r.at - pos;
    timing[5] += r.runs;
    return (U(r.at) << 32) + r.words;
}

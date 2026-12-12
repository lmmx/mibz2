#include "letter.hpp"
#include <time.h>
using namespace arrive;
static Book books[6];
static Alphabet letters[6];
static Stretch runs[18002];
static U result[900200], timing[8];
static Byte raw[900200];
static int mode;
static U mark() {
    timespec tp;
    clock_gettime(CLOCK_MONOTONIC, &tp);
    return tp.tv_sec * 1000000000ULL + tp.tv_nsec;
}
extern "C" void request(int m, U *res) {
    if (!m) copy_n(timing, 8, res);
    else {
        mode = m;
        fill_n(timing, 8, U(0));
    }
}
extern "C" U issue(const Byte *data, size_t size, int pos, const Byte *lens, int alpha,
                   int mask, const uint32_t *st, int n, uint16_t *syms) {
    U a = mark();
    V l(alpha);
    for (int i = 0; i < 6; i++) if (mask >> i & 1) {
        copy_n(lens + 258 * i, alpha, l.begin());
        books[i].build(l);
    }
    for (int j = 0; j < n; j++)
        runs[j] = {(int)st[j] & 7, (int)(st[j] >> 8) * 50};
    U b = mark();
    auto r = read_tiles(data, pos, books, runs, n, result);
    asm volatile("" ::"r"(result) : "memory");
    U c = mark();
    if (r.at < pos || r.at + 80 > (int64_t)size * 8) abort();
    U d = c, e = c;
    if (mode != 'M') {
        for (int i = 0; i < 6; i++)
            if (mask >> i & 1) letters[i].build(lens + 258 * i, alpha, mode != 'D');
        d = mark();
        Byte *y;
        switch(mode) {
#define VAR(ch) case ch: y = recover<ch>(data,pos,letters,runs,result,r.finish,raw);break
           VAR('D');
           VAR('H');
           VAR('B');
           default: abort();
#undef VAR
        }
        if (y != raw+r.words) abort();
        e = mark();
        copy_n(raw, r.words, syms);
    } else syms[0] = r.words, syms[1] = r.words >> 16;
    asm volatile("" ::"r"(syms) : "memory");
    U f = mark();
    timing[0] += b - a;
    timing[1] += c - b;
    timing[2] += d - c;
    timing[3] += e - d;
    timing[4] += f - e;
    timing[5] += r.words;
    timing[6] += r.finish - result;
    timing[7] += n;
    return (U(r.at) << 32) + U(mode == 'M' ? 2 : r.words);
}

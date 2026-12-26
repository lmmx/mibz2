// Ten workers of the direct route on an i9-10900K-shaped cache. After #3936's sim.c (same model: private 32 KiB/8 L1d and
// 256 KiB/4 L2, one shared inclusive 20 MiB/16 L3, 64-byte lines, write-back, write-allocate, no prefetch, page-hashed sets),
// with scratch regions that can live on the block's own unwritten output.
//   replay TRACE:LO:HI ...            one filter.c record file a worker, and its destination's range (hex)
// env HOST  lo:hi:off[,...] (hex)     region lo..hi lives at (start of this block's output) + off
//     MAP   lo:hi:to[,...]  (hex)     region lo..hi lives at `to`, as in sim.c
//     NOOUT 1                         output never enters a cache (the ceiling of anything that removes its displacement)
//     POL   0 LRU (default), 1 the L3 victim is random among all ways but the most recent
//     L3MB  (default 20)   STAG records between worker starts (default 200000)   WARM blocks (default 3)
//     LAG   n                         a hosted region lives on the output of the block n places later (default 0: its own)
//     GLOB  1                         output addresses are the call's own: a block takes the next place in one output
//                                     when its first line is written, so neighbours in time share pages and extents (HOST is then unavailable)
//     HUGE  log2 of lines a first touch of the output clears (6: a 4 KiB page, the default; 15: 2 MiB). Needs GLOB.
// First touch of a page fills its 64 lines dirty with no DRAM read, as the kernel's clear does.
// Printed per block of output, over the time in which every worker is warm: lines read from DRAM for scratch and for output,
// lines written back, L3 hits, pages first touched.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static int POL; static uint64_t rs = 88172645463325252ull;
typedef struct { int l3, sets, ways; uint64_t *tag; uint32_t *age; uint8_t *d; uint32_t clk; } C;
static C mk(size_t bytes, int ways, int l3) { C c = { l3, (int)(bytes / 64 / ways), ways, 0, 0, 0, 0 }; size_t n = (size_t)c.sets * ways; c.tag = calloc(n, 8); c.age = calloc(n, 4); c.d = calloc(n, 1); return c; }
static inline uint64_t mix(uint64_t x) { x ^= x >> 31; x *= 0x9e3779b97f4a7c15ull; return x ^ x >> 29; }
static inline int set_of(C *c, uint64_t l) { return (int)((mix(l >> 6) << 6 | (l & 63)) % c->sets) * c->ways; }
static inline int find(C *c, uint64_t l) { int s = set_of(c, l); for (int i = s; i < s + c->ways; i++) if (c->tag[i] == l + 1) return i; return -1; }
static void ins(C *c, uint64_t l, int d, uint64_t *vl, int *vd) {
    int s = set_of(c, l), v = s;
    for (int i = s; i < s + c->ways; i++) { if (!c->tag[i]) { v = i; break; } if ((int32_t)(c->age[i] - c->age[v]) < 0) v = i; }
    if (c->l3 && POL && c->tag[v]) { int m = s; for (int i = s; i < s + c->ways; i++) if ((int32_t)(c->age[i] - c->age[m]) > 0) m = i;
        do { rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17; v = s + (int)(rs % c->ways); } while (v == m); }
    *vl = c->tag[v]; *vd = c->d[v]; c->tag[v] = l + 1; c->d[v] = d; c->age[v] = ++c->clk;
}
static int drop(C *c, uint64_t l) { int i = find(c, l); if (i < 0) return 0; int d = c->d[i]; c->tag[i] = 0; c->d[i] = 0; return 1 + d; }
#define MAXW 12
static C L1[MAXW], L2[MAXW], L3; static int W; static uint64_t wb;
#define SHARED 63ull
static void l3in(uint64_t l) { uint64_t v; int vd; ins(&L3, l, 0, &v, &vd); if (v) { int w = (int)((v - 1) >> 58), e = w + 1; if (w == SHARED) w = 0, e = W; for (; w < e; w++) { vd |= drop(&L1[w], v - 1) == 2; vd |= drop(&L2[w], v - 1) == 2; } wb += vd; } }
static void down(int w, int lv, uint64_t v) { int i = -1; if (lv < 2 && (i = find(&L2[w], v)) >= 0) { L2[w].d[i] = 1; return; } if ((i = find(&L3, v)) >= 0) L3.d[i] = 1; else wb++; }
static int acc(int w, uint64_t l, int d) { // 0 L1, 1 L2, 2 L3, 3 DRAM
    uint64_t v; int vd, i = find(&L1[w], l), lv = 0;
    if (i >= 0) { L1[w].age[i] = ++L1[w].clk; L1[w].d[i] |= d; return 0; }
    if ((i = find(&L2[w], l)) >= 0) { L2[w].age[i] = ++L2[w].clk; lv = 1; }
    else { if ((i = find(&L3, l)) >= 0) { L3.age[i] = ++L3.clk; lv = 2; } else { lv = 3; l3in(l); } ins(&L2[w], l, 0, &v, &vd); if (v && vd) down(w, 2, v - 1); }
    ins(&L1[w], l, d, &v, &vd); if (v && vd) down(w, 1, v - 1); return lv;
}
typedef struct { FILE *f; uint64_t lo, hi, front, base, out0; uint64_t buf[4096]; int n, at; uint64_t quiet; uint64_t c[2][4], pages, blk, slot[2]; int fresh_; } K;
static uint8_t *seen[MAXW], *big; static uint64_t mp[32][3], ho[32][3]; static int nm, nh;
static int regs(char *p, uint64_t (*t)[3]) { int n = 0; for (; p && *p; n++) for (int j = 0; j < 3; j++) { t[n][j] = strtoull(p, &p, 16) >> 6; if (*p) p++; } return n; }
static uint64_t ev(const char *n, uint64_t d) { char *e = getenv(n); return e ? strtoull(e, 0, 10) : d; }
int main(int ac, char **av) {
    W = ac - 1; static K k[MAXW]; POL = (int)ev("POL", 0); int noout = (int)ev("NOOUT", 0), glob = (int)ev("GLOB", 0), hs = (int)ev("HUGE", 6); uint64_t stag = ev("STAG", 200000), lag = ev("LAG", 0); double warm = ev("WARM", 3) * 900000.0;
    nm = regs(getenv("MAP"), mp); nh = regs(getenv("HOST"), ho); L3 = mk((size_t)ev("L3MB", 20) << 20, 16, 1);
    for (int i = 0; i < W; i++) { char *s = strdup(av[i + 1]), *p = strtok(s, ":"); k[i].f = fopen(p, "rb"); if (!k[i].f) return 2;
        k[i].lo = strtoull(strtok(0, ":"), 0, 16) >> 6; k[i].hi = strtoull(strtok(0, ":"), 0, 16) >> 6; k[i].front = k[i].base = k[i].lo; k[i].fresh_ = 1;
        L1[i] = mk(32 << 10, 8, 0); L2[i] = mk(256 << 10, 4, 0); seen[i] = calloc(1 << 24, 1); }
    big = calloc(1 << 26, 1); uint64_t zeroed = 0, place = 0;
    uint64_t t = 0, w0 = 0; int all = 0, end = 0;
    while (!end) { t++;
        for (int i = 0; i < W; i++) { K *x = &k[i]; if (t < (uint64_t)i * stag) continue;
            if (x->at == x->n) { x->n = (int)fread(x->buf, 8, 4096, x->f); x->at = 0; if (!x->n) { end = 1; break; } }
            uint64_t r = x->buf[x->at++], l = r >> 2; int d = r & 1, o = l >= x->lo && l < x->hi, host = 0;
            if (o) { if (d && l > x->front) x->front = l; x->quiet = 0; if (noout) continue; }
            else { if (++x->quiet == 50000) x->base = x->front, x->fresh_ = 1; // a plan is under way: this block's output starts here
                for (int j = 0; j < nh; j++) if (l >= ho[j][0] && l < ho[j][1]) { l = x->base + lag * 14100 + (l - ho[j][0]) + ho[j][2]; host = 1; break; }
                if (!host) for (int j = 0; j < nm; j++) if (l >= mp[j][0] && l < mp[j][1]) { l = l - mp[j][0] + mp[j][2]; break; } }
            if (o && glob) { // 14062 lines a block
                uint64_t g, e; if (x->fresh_) x->fresh_ = 0, x->slot[0] = place++, x->slot[1] = l; g = x->slot[0] * 14064 + 8 + l - x->slot[1]; e = g >> hs; if (e >> 26) return 3;
                if (!big[e]) { big[e] = 1; zeroed++; for (uint64_t j = 0; j < 1ull << hs; j++) acc(i, ((e << hs) + j) | SHARED << 58, 1); }
                // another core may own the line: its private copies go, as a store's ownership request does
                for (int w = 0; w < W; w++) if (w != i && (drop(&L1[w], g | SHARED << 58) == 2) | (drop(&L2[w], g | SHARED << 58) == 2)) { int q = find(&L3, g | SHARED << 58); if (q >= 0) L3.d[q] = 1; }
                x->c[1][acc(i, g | SHARED << 58, d)]++; continue; }
            uint64_t key = (uint64_t)i << 58, pg = l >> 6; uint32_t h = (uint32_t)(mix(pg) & ((1 << 24) - 1));
            if (!seen[i][h]) { seen[i][h] = 1; x->pages++; for (int j = 0; j < 64; j++) acc(i, ((pg << 6) + j) | key, 1); }
            int lv = acc(i, l | key, d); x->c[o][lv]++; }
        if (!all) { all = 1; for (int i = 0; i < W; i++) if ((k[i].front - k[i].lo) * 64.0 < warm) all = 0;
            if (all) { w0 = wb; for (int i = 0; i < W; i++) { k[i].out0 = k[i].front; k[i].pages = 0; memset(k[i].c, 0, sizeof k[i].c); } } } }
    uint64_t s[2][4] = {{0}}, pages = 0; double b = 0;
    for (int i = 0; i < W; i++) { b += (k[i].front - k[i].out0) * 64.0 / 900000; pages += k[i].pages; for (int o = 0; o < 2; o++) for (int j = 0; j < 4; j++) s[o][j] += k[i].c[o][j]; }
    printf("W %d POL %d blocks %.1f | scratch: L2 %.0f L3 %.0f DRAM %.0f | output: L2 %.0f L3 %.0f DRAM %.0f | written back %.0f | pages %.0f | extents %.0f\n", W, POL, b, s[0][1] / b, s[0][2] / b, s[0][3] / b, s[1][1] / b, s[1][2] / b, s[1][3] / b, (wb - w0) / b, pages / b, (double)zeroed);
    return 0;
}

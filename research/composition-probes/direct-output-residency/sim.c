// Ten workers of the shipped direct route on an i9-10900K-shaped cache: private 32 KiB/8 L1d and
// 256 KiB/4 L2, one shared inclusive 20 MiB/16 L3, 64 B lines, LRU, write-back, write-allocate,
// no prefetch. Input: one filter.c record file a worker, and its DST range.
//   sim MODE WARM_BLOCKS file:lo:hi ...
// MODE bit 0: retire = a worker's finished output lines leave every level once its write front is
//             TILE bytes past them (written back, nothing charged to a later stage).
//      bit 1: nooutput = output never enters the caches at all (the ceiling).
// First touch of a page anywhere fills its 64 lines dirty, as the kernel's clear does.
// env Q (default 8): retire only Q of every 8 tiles of 32 KiB. env POL: 0 LRU (default),
//   1 the L3 victim is random among all ways but the most recent, a pessimistic non-LRU L3.
// env L3MB (default 20). env STAG: records between worker starts (default 200000).
// env MAP lo:hi:to[,...] (hex bytes): replay an overlay, region lo..hi living at `to`.
// Counts are taken per worker after its own WARM_BLOCKS * 900,000 output bytes.
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#define TILE (64u << 10)
static int Q = 8, POL = 0; static uint64_t rs = 88172645463325252ull;
typedef struct { int l3, sets, ways; uint64_t *tag; uint32_t *age; uint8_t *d; uint32_t clk; } C;
static C mk(size_t bytes, int ways) {
    C c = { 0, (int)(bytes / 64 / ways), ways, 0, 0, 0, 0 };
    size_t n = (size_t)c.sets * ways;
    c.tag = calloc(n, 8); c.age = calloc(n, 4); c.d = calloc(n, 1); return c;
}
static inline uint64_t mix(uint64_t x) { x ^= x >> 31; x *= 0x9e3779b97f4a7c15ull; return x ^ x >> 29; }
// Physical placement: the page is hashed, the line inside it kept.
static inline int set_of(C *c, uint64_t l) { return (int)(((mix(l >> 6) << 6 | (l & 63)) & ~0ull) % c->sets); }
static int find(C *c, uint64_t l) {
    int s = set_of(c, l) * c->ways;
    for (int i = s; i < s + c->ways; i++) if (c->tag[i] == l + 1) return i;
    return -1;
}
static int ins(C *c, uint64_t l, int d, uint64_t *vl, int *vd) {
    int s = set_of(c, l) * c->ways, v = s;
    for (int i = s; i < s + c->ways; i++) {
        if (!c->tag[i]) { v = i; break; }
        if ((int32_t)(c->age[i] - c->age[v]) < 0) v = i;
    }
    if (c->l3 && POL == 1 && c->tag[v]) {
        int mru = s; for (int i = s; i < s + c->ways; i++) if ((int32_t)(c->age[i] - c->age[mru]) > 0) mru = i;
        do { rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17; v = s + (int)(rs % c->ways); } while (v == mru);
    }
    *vl = c->tag[v]; *vd = c->d[v];
    c->tag[v] = l + 1; c->d[v] = d; c->age[v] = ++c->clk; return v;
}
static int drop(C *c, uint64_t l) { int i = find(c, l); if (i < 0) return 0; int d = c->d[i]; c->tag[i] = 0; c->d[i] = 0; return 1 + d; }
#define MAXW 12
static C L1[MAXW], L2[MAXW], L3; static int W;
static uint64_t wb, rd;
static void l3in(uint64_t l, int d) {
    uint64_t v; int vd; ins(&L3, l, d, &v, &vd);
    if (v) { for (int w = 0; w < W; w++) { int a = drop(&L1[w], v - 1), b = drop(&L2[w], v - 1); vd |= a == 2 || b == 2; } wb += vd; }
}
static void l2in(int w, uint64_t l) {
    uint64_t v; int vd; ins(&L2[w], l, 0, &v, &vd);
    if (v && vd) { int i = find(&L3, v - 1); if (i >= 0) L3.d[i] = 1; else wb++; }
}
static void l1in(int w, uint64_t l, int d) {
    uint64_t v; int vd; ins(&L1[w], l, d, &v, &vd);
    if (v && vd) { int i = find(&L2[w], v - 1); if (i >= 0) L2[w].d[i] = 1; else { i = find(&L3, v - 1); if (i >= 0) L3.d[i] = 1; else wb++; } }
}
// 0 L1, 1 L2, 2 L3, 3 DRAM
static int acc(int w, uint64_t l, int d, int zero) {
    int i = find(&L1[w], l);
    if (i >= 0) { L1[w].age[i] = ++L1[w].clk; L1[w].d[i] |= d; return 0; }
    int lv = 1; i = find(&L2[w], l);
    if (i >= 0) L2[w].age[i] = ++L2[w].clk;
    else { lv = 2; i = find(&L3, l); if (i >= 0) L3.age[i] = ++L3.clk; else { lv = 3; if (!zero) rd++; l3in(l, 0); } l2in(w, l); }
    l1in(w, l, d); return lv;
}
static void retire(uint64_t l) {
    int d = 0; for (int w = 0; w < W; w++) d |= drop(&L1[w], l) == 2 || drop(&L2[w], l) == 2;
    int e = drop(&L3, l); if (d || e == 2) wb++;
}
typedef struct { FILE *f; uint64_t lo, hi, front, out; uint64_t buf[4096]; int n, at, on; uint64_t c[2][4], k; } Wk;
static uint8_t *seen[MAXW]; static uint64_t mp[16][3]; static int nm; static uint64_t STAG = 200000;
int main(int ac, char **av) {
    int mode = atoi(av[1]); double warm = atof(av[2]) * 900000; W = ac - 3;
    static Wk k[MAXW]; if (getenv("Q")) Q = atoi(getenv("Q")); if (getenv("POL")) POL = atoi(getenv("POL"));
    L3 = mk((size_t)(getenv("L3MB") ? atoi(getenv("L3MB")) : 20) << 20, 16); L3.l3 = 1;
    for (int i = 0; i < W; i++) {
        char *s = strdup(av[i + 3]); char *p = strtok(s, ":"); k[i].f = fopen(p, "rb"); if (!k[i].f) return 2;
        k[i].lo = strtoull(strtok(0, ":"), 0, 16) >> 6; k[i].hi = strtoull(strtok(0, ":"), 0, 16) >> 6; k[i].front = k[i].lo; k[i].on = 1;
        L1[i] = mk(32 << 10, 8); L2[i] = mk(256 << 10, 4); seen[i] = calloc(1 << 24, 1);
        // stagger: worker i starts i/W of a block (about 900 k records) later
        k[i].k = 0;
    }
    if (getenv("STAG")) STAG = strtoull(getenv("STAG"), 0, 10);
    if (getenv("MAP")) for (char *p = getenv("MAP"); *p; nm++) { for (int j = 0; j < 3; j++) { mp[nm][j] = strtoull(p, &p, 16) >> 6; if (*p) p++; } }
    int live = W; uint64_t t = 0; double blocks = 0; uint64_t r0 = 0, w0 = 0; int all = 0;
    while (live == W) {
        t++;
        for (int i = 0; i < W; i++) {
            Wk *x = &k[i]; if (t < (uint64_t)i * STAG) continue;
            if (x->at == x->n) { x->n = fread(x->buf, 8, 4096, x->f); x->at = 0; if (!x->n) { live--; break; } }
            uint64_t r = x->buf[x->at++]; uint64_t l = r >> 2; int d = r & 1; int o = l >= x->lo && l < x->hi;
            if (o && (mode & 2)) { if (d && l > x->front) x->front = l; continue; }
            for (int j = 0; j < nm; j++) if (l >= mp[j][0] && l < mp[j][1]) { l = l - mp[j][0] + mp[j][2]; break; }
            uint64_t pg = l >> 6; uint32_t h = (uint32_t)(mix(pg) & ((1 << 24) - 1));
            uint64_t key = (uint64_t)i << 58;
            if (!seen[i][h]) { seen[i][h] = 1; for (int j = 0; j < 64; j++) acc(i, ((pg << 6) + j) | key, 1, 1); }
            int lv = acc(i, l | key, d, 0);
            if ((x->front - x->lo) * 64.0 >= warm) x->c[o][lv]++;
            if (o && d && l > x->front) {
                uint64_t a = x->front; x->front = l;
                if (mode & 1) for (uint64_t q = a; q < l; q++) if (q >= x->lo + TILE / 64 && (int)((q >> 9) & 7) < Q) retire((q - TILE / 64) | key);
            }
        }
        if (!all) { all = 1; for (int i = 0; i < W; i++) if ((k[i].front - k[i].lo) * 64.0 < warm) all = 0; if (all) { r0 = rd; w0 = wb; for (int i = 0; i < W; i++) { k[i].out = k[i].front; memset(k[i].c, 0, sizeof k[i].c); } } }
    }
    uint64_t s[2][4] = {{0}};
    for (int i = 0; i < W; i++) { blocks += (k[i].front - k[i].out) * 64.0 / 900000; for (int o = 0; o < 2; o++) for (int j = 0; j < 4; j++) s[o][j] += k[i].c[o][j]; }
    printf("mode %d Q %d POL %d W %d blocks %.1f | per block: other L2 %.0f L3 %.0f DRAM %.0f | output L2 %.0f L3 %.0f DRAM %.0f | DRAM read %.0f write %.0f lines\n",
        mode, Q, POL, W, blocks, s[0][1] / blocks, s[0][2] / blocks, s[0][3] / blocks, s[1][1] / blocks, s[1][2] / blocks, s[1][3] / blocks, (rd - r0) / blocks, (wb - w0) / blocks);
    return 0;
}

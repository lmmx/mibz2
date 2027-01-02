// The direct route's pool, replayed block by block on an i9-10900K-shaped cache. The caches are replay.c's (private 32 KiB/8
// and 256 KiB/4, one inclusive 20 MiB/16 L3, no prefetch). New here: who does what, when, and in which buffer. Workers
// follow `Pool::take` in src/placed/contiguous.rs, the one with the least simulated time moves next, a program travels in its
// own buffer between the worker that plans it and the one that spells it, and every block has its place in one output.
//   pool BLOCKS.u32 BLOCKS.idx      from blocks.py
// env W workers (10)   N blocks measured (120)   WARM blocks before (60)   POL 0 LRU, 1 random L3 victim   L3MB (20)
//     WIN   plans ahead of the front (4 * W, shipped)      FREE  0 last in first out (shipped), 1 first in first out
//     EARLY 1: a block's length is published when its chase starts, and a worker whose block has its place spells it itself
//     HOST  1: the links live on the block's own output, 16 KiB in     NOOUT 1: output never enters a cache
//     HUGE  log2 lines a first touch clears (6)   FAR 1: a large clear ends at the touched page, as clear_huge_page does
//     PB,FB cycles a record in a plan and a finish, before memory. Defaults put a plan at 0.80 ms and a finish at 0.55.
// Time only orders events: L2 4, L3 8, another core's dirty copy 20, DRAM 25 cycles, a fault 5308 (a large one 170 more a page).
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
static int POL; // 0 LRU, 1 random but the most recent, 2 QLRU_H11_M1_R0_U0, 3 QLRU_H11_MR161_R0_U0
 static uint64_t rs = 88172645463325252ull;
typedef struct { int l3, sets, ways; uint64_t *tag; uint32_t *age; uint8_t *d; uint32_t clk; } C;
static void norm(C *c, int s) { uint32_t m = 0; for (int i = s; i < s + c->ways; i++) if (c->tag[i] && c->age[i] > m) m = c->age[i]; if (m < 3) for (int i = s; i < s + c->ways; i++) c->age[i] += 3 - m; }
static inline void hit3(C *c, int i) { if (POL < 2) { c->age[i] = ++c->clk; return; } c->age[i] = c->age[i] >= 2 ? 1 : 0; norm(c, i - i % c->ways); }
static C mk(size_t bytes, int ways, int l3) { C c = { l3, (int)(bytes / 64 / ways), ways, 0, 0, 0, 0 }; size_t n = (size_t)c.sets * ways; c.tag = calloc(n, 8); c.age = calloc(n, 4); c.d = calloc(n, 1); return c; }
static inline uint64_t mix(uint64_t x) { x ^= x >> 31; x *= 0x9e3779b97f4a7c15ull; return x ^ x >> 29; }
static uint64_t hseed;
static inline int set_of(C *c, uint64_t l) { return (int)((mix(l >> 6 ^ hseed) << 6 | (l & 63)) % c->sets) * c->ways; }
static inline int find(C *c, uint64_t l) { int s = set_of(c, l); for (int i = s; i < s + c->ways; i++) if (c->tag[i] == l + 1) return i; return -1; }
static void ins(C *c, uint64_t l, int d, uint64_t *vl, int *vd) {
    int s = set_of(c, l), v = s;
    if (c->l3 && POL >= 2) { v = -1; for (int i = s; i < s + c->ways && v < 0; i++) if (!c->tag[i]) v = i; for (int i = s; i < s + c->ways && v < 0; i++) if (c->age[i] >= 3) v = i; if (v < 0) abort(); *vl = c->tag[v]; *vd = c->d[v]; c->tag[v] = l + 1; c->d[v] = d; c->age[v] = 1; if (POL == 3) { rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17; if (rs >> 20 & 15) c->age[v] = 3; } norm(c, s); return; }
    for (int i = s; i < s + c->ways; i++) { if (!c->tag[i]) { v = i; break; } if ((int32_t)(c->age[i] - c->age[v]) < 0) v = i; }
    if (c->l3 && POL == 1 && c->tag[v]) { int m = s; for (int i = s; i < s + c->ways; i++) if ((int32_t)(c->age[i] - c->age[m]) > 0) m = i;
        do { rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17; v = s + (int)(rs % c->ways); } while (v == m); }
    *vl = c->tag[v]; *vd = c->d[v]; c->tag[v] = l + 1; c->d[v] = d; c->age[v] = ++c->clk;
}
static int drop(C *c, uint64_t l) { int i = find(c, l); if (i < 0) return 0; int d = c->d[i]; c->tag[i] = 0; c->d[i] = 0; return 1 + d; }
#define MAXW 20
#define SHARED 63ull
static C L1[MAXW], L2[MAXW], L3; static int W, NC, core[MAXW]; static uint64_t wb;
static void l3in(uint64_t l) { uint64_t v; int vd; ins(&L3, l, 0, &v, &vd); if (v) { int w = (int)((v - 1) >> 58), e; if (w == SHARED) w = 0, e = NC; else w = core[w], e = w + 1; for (; w < e; w++) { vd |= drop(&L1[w], v - 1) == 2; vd |= drop(&L2[w], v - 1) == 2; } wb += vd; } }
static void down(int w, int lv, uint64_t v) { int i = -1; if (lv < 2 && (i = find(&L2[w], v)) >= 0) { L2[w].d[i] = 1; return; } if ((i = find(&L3, v)) >= 0) L3.d[i] = 1; else wb++; }
// price: one forward or backward stream a 4 KiB page, 32 pages a core, seen from L1 misses. kind of the last L1 miss: 2 in a followed stream, 1 its pair just came from DRAM, 0 neither
typedef struct { uint64_t pg; int last, dir, run; uint32_t clk; } ST; static ST pt[MAXW][32]; static uint32_t pck; static int kind, PF; static uint64_t lastdram[MAXW][8]; static int ldi[MAXW]; static uint64_t pfd, pfl3; static int gon; static uint64_t pfc[16]; static int gcl;
static void pfins(int w, uint64_t t) {
    if (find(&L2[w], t) >= 0) return; if ((t >> 58) == SHARED) for (int o = 0; o < NC; o++) if (o != w) { int q = find(&L2[o], t); if (q >= 0 && L2[o].d[q]) return; q = find(&L1[o], t); if (q >= 0 && L1[o].d[q]) return; }
    uint64_t v; int vd, i; if ((i = find(&L3, t)) >= 0) { hit3(&L3, i); pfl3 += gon; } else { l3in(t); pfd += gon; pfc[gcl] += gon; } ins(&L2[w], t, 0, &v, &vd); if (v && vd) down(w, 2, v - 1); }
static void stream(int w, uint64_t l) {
    uint64_t pg = l >> 6; int y = l & 63; ST *e = 0, *old = &pt[w][0]; for (int i = 0; i < 32; i++) { if (pt[w][i].pg == pg + 1) { e = &pt[w][i]; break; } if ((int32_t)(pt[w][i].clk - old->clk) < 0) old = &pt[w][i]; }
    kind = 0; if (!e) { *old = (ST){ pg + 1, y, 0, 0, ++pck }; } else { int dl = y - e->last, dr = dl > 0 ? 1 : -1; if (dl) { if (dl * dr <= 2 && (e->run == 0 || dr == e->dir)) { if (e->run >= 2) kind = 2; e->run++; e->dir = dr; } else { e->run = dl * dr <= 2; e->dir = dr; } e->last = y; } e->clk = ++pck; }
    if (!kind) for (int i = 0; i < 8; i++) if (lastdram[w][i] == (l ^ 1) + 1) kind = 1;
    if (PF && e && e->run >= 2) for (int k = 1; k <= PF; k++) { int t = y + e->dir * k; if (t < 0 || t > 63) break; pfins(w, (l & ~63ull) | t); }
    if (PF && find(&L2[w], l) < 0 && find(&L3, l) < 0) pfins(w, l ^ 1);
}
static int acc(int w, uint64_t l, int d) { // 0 L1, 1 L2, 2 L3, 3 DRAM
    uint64_t v; int vd, i = find(&L1[w], l), lv = 0;
    if (i >= 0) { L1[w].age[i] = ++L1[w].clk; L1[w].d[i] |= d; return 0; }
    stream(w, l);
    if ((i = find(&L2[w], l)) >= 0) { L2[w].age[i] = ++L2[w].clk; lv = 1; }
    else { if ((i = find(&L3, l)) >= 0) { hit3(&L3, i); lv = 2; } else { lv = 3; l3in(l); lastdram[w][ldi[w]++ & 7] = l + 1; } ins(&L2[w], l, 0, &v, &vd); if (v && vd) down(w, 2, v - 1); }
    ins(&L1[w], l, d, &v, &vd); if (v && vd) down(w, 1, v - 1); return lv;
}
// A line that more than one core may hold: 4 when another core's dirty copy had to be fetched.
static int shr(int w, uint64_t l, int d) {
    int i = find(&L1[w], l); if (i >= 0 && (!d || L1[w].d[i])) return acc(w, l, d);
    int hit = 0; for (int o = 0; o < NC; o++) if (o != w) for (int j = 0; j < 2; j++) { C *c = j ? &L2[o] : &L1[o]; int q = find(c, l); if (q < 0) continue;
        if (c->d[q]) { hit = 1; c->d[q] = 0; int z = find(&L3, l); if (z >= 0) L3.d[z] = 1; } if (d) c->tag[q] = 0; }
    int lv = acc(w, l, d); return hit ? 4 : lv;
}
static uint64_t ev(const char *n, uint64_t d) { char *e = getenv(n); return e ? strtoull(e, 0, 10) : d; }
enum { PRIV, EDGES, TAPE, DICT, OUT, INPUT, LL, PROG, CLS };
static const char *NAME[] = { "own scratch", "links", "tape", "dictionary", "output", "input", "ll", "page list" };
typedef struct { uint64_t at, plan, fin, len, full, swap; } B;
typedef struct { int job, blk, buf, dict; uint64_t at, end; double t; } K; // job 0 idle, 1 plan, 2 finish
#define BLK 14064
static uint8_t *big, *seen;
static uint64_t c[2][CLS][5], kd[CLS][3], kh[CLS][3];
static int hs, far_, noout; static uint64_t fresh, pages;
static double touch(int w, uint64_t l) { // first touch of an output page: the kernel clears it
    uint64_t e = l >> hs; if (big[e]) return 0; big[e] = 1; fresh++; uint64_t n = 1ull << (hs - 6), p = (l >> 6) & (n - 1);
    for (uint64_t k = 0; k < n; k++) { uint64_t q = k; if (far_) { // from the far end inwards, the touched page last
            uint64_t left = p, right = n - 1 - p, both = left < right ? left : right, far1 = n - 1 - 2 * both;
            if (k < far1) q = left < right ? n - 1 - k : k; else if (k == n - 1) q = p; else { uint64_t r = (k - far1) / 2, base = p - both; q = (k - far1) & 1 ? p + both - r : base + r; } }
        if (!noout) for (int j = 0; j < 64; j++) shr(core[w], (((e << (hs - 6)) + q) << 6 | j) | SHARED << 58, 1); }
    return hs == 6 ? 5308 : 4500 + 1400.0 * n; }
static uint64_t flushed, flushwb;
static void flush(int w, uint64_t l) { int d = 0; d |= drop(&L1[w], l) == 2; d |= drop(&L2[w], l) == 2; int i = find(&L3, l); if (i >= 0) { d |= L3.d[i]; L3.tag[i] = 0; L3.d[i] = 0; } flushed++; if (d) wb++, flushwb++; }
// units: 1 symbols, 2 queues, 3 strips, 4 links, 5 decoder heap (pieces 1, 2)
#define NU 6
static inline int unit(int cl, uint64_t l, uint64_t *o) { if (cl == EDGES) { *o = l; return 4; } if (cl != PRIV) return 0; int q = (int)(l >> 14), y = (int)(l & 16383); if (q == 40) { *o = y; return 2; } if (q == 41) { *o = y; return 3; } if (q == 42) { *o = y; return 1; } if (q > 0) return 0;
    if (q == 3 && y >= 15000) { *o = y - 15000; return 1; } if (q == 4 && y < 8192) { *o = 1384 + y; return 1; } if (q == 4) { *o = y - 8192; return 2; } if (q == 5) { *o = 8192 + y; return 2; } if (q == 6) { *o = y; return 3; } if (q == 1 || q == 2) { *o = l - 16384; return 5; } return 0; }
static int fr[NU][4096], nfr[NU], made[NU]; static uint64_t cu[NU][5];
#define GET(u, jb) do { if (small && !b[jb].full) { if (nsf) u = sf[--nsf]; else { u = nbuf++; bd[u] = ndict++; pre[u] = npre++; } } else if (nfree) { if (fifo) { u = fre[0]; memmove(fre, fre + 1, --nfree * sizeof *fre); } else u = fre[--nfree]; } else { u = nbuf++; bd[u] = ndict++; pre[u] = npre++; } live++; if (on && live > maxlive) maxlive = live; } while (0)
int main(int ac, char **av) {
    if (ac < 4) return 1;
    W = (int)ev("W", 10); int N = (int)ev("N", 120), warm = (int)ev("WARM", 60), win = (int)ev("WIN", 4 * W), fifo = (int)ev("FREE", 0), early = (int)ev("EARLY", 0), host = (int)ev("HOST", 0), T = N + warm + 3 * W + win;
    POL = (int)ev("POL", 0); hs = (int)ev("HUGE", 6); far_ = (int)ev("FAR", 0); noout = (int)ev("NOOUT", 0); double pb = getenv("PB") ? atof(getenv("PB")) : 1.88, fb = getenv("FB") ? atof(getenv("FB")) : 2.78;
    FILE *f = fopen(av[1], "rb"); if (!f) return 2; fseek(f, 0, SEEK_END); uint32_t *r = mmap(0, ftell(f), PROT_READ, MAP_SHARED, fileno(f), 0); if (r == MAP_FAILED) return 2; fclose(f); // shared by every arm running
    static B b[4096]; int nb = 0; f = fopen(av[2], "r"); while (fscanf(f, "%lu %lu %lu %lu %lu %lu", &b[nb].at, &b[nb].plan, &b[nb].fin, &b[nb].len, &b[nb].full, &b[nb].swap) == 6) nb++; fclose(f);
    // av[3]: the call's own order of blocks, one job number a line
    int *seq = malloc(4 << 20), ns = 0; f = fopen(av[3], "r"); if (!f) return 5; while (fscanf(f, "%d", seq + ns) == 1) ns++; fclose(f);
    T = 3 * T; if (ev("SHUF", 0)) { uint64_t z = ev("SHUF", 0) * 0x9e3779b97f4a7c15ull; for (int i = ns - 1; i > 0; i--) { z ^= z << 13; z ^= z >> 7; z ^= z << 17; int j = (int)(z % (i + 1)), y = seq[i]; seq[i] = seq[j]; seq[j] = y; } }
    int from = (int)ev("FROM", 0), notiny = (int)ev("NOTINY", 0); if (notiny) { int q = 0; for (int i = 0; i < ns; i++) if (b[seq[i]].full) seq[q++] = seq[i]; ns = q; }
    #define JOB(i) seq[((i) + from) % ns]
    uint64_t *base_ = calloc(T + 1, 8), at_ = 64; for (int i = 0; i < T; i++) { base_[i] = at_ / 64; at_ += b[JOB(i)].full ? 900000 : 17; }
    double sp[MAXW], spread = getenv("SPREAD") ? atof(getenv("SPREAD")) : 0, smt = getenv("SMT") ? atof(getenv("SMT")) : 1.6, pause = getenv("PAUSE") ? atof(getenv("PAUSE")) * 4.89e6 : 0, every = (getenv("EVERY") ? atof(getenv("EVERY")) : 20) * 4.89e6, nextp = 0; int ht = (int)ev("HT", 0), pw = 0;
    NC = W - ht; for (int i = 0; i < W; i++) { core[i] = i < 2 * ht ? i / 2 : i - ht; sp[i] = (W > 1 ? 1 + spread * ((i * 3) % W) / (W - 1) : 1) * (i < 2 * ht ? smt : 1); }
    L3 = mk((size_t)ev("L3MB", 20) << 20, 16, 1); for (int i = 0; i < W; i++) L1[i] = mk(32 << 10, 8, 0), L2[i] = mk(256 << 10, 4, 0);
    uint64_t back = 0; int rel = getenv("REL") != 0, stage = (int)ev("STAGE", 0), late = (int)ev("LATE", 0), hold = (int)ev("HOLD", 0), stk = (int)ev("STK", 0), cap = (int)ev("CAP", 0); uint64_t lag = ev("LAG", 0); double fc = (double)ev("FC", 6); static int role[MAXW]; uint64_t *F = calloc(T + 1, 8), *M = calloc(T + 1, 8);
    static int64_t la[4096][NU]; if (stage) for (int i = 0; i < nb; i++) { for (int u = 0; u < NU; u++) la[i][u] = -1; for (uint64_t z = 0; z < b[i].plan; z++) { uint32_t v = r[b[i].at + z]; uint64_t o; int u = unit(v >> 29, v & 0xfffffff, &o); if (u) la[i][u] = hold ? (int64_t)b[i].plan - 1 : (int64_t)z; } }
    if (getenv("REL")) { FILE *f = fopen(getenv("REL"), "r"); int got = 0; if (!f) return 2; for (int i = 0; i < nb; i++) { int nc = (int)ev("COLS", 12); long v[16]; for (int j = 0; j < nc; j++) if (fscanf(f, "%ld", v + j) != 1) return 3; if (v[1] >= 0) la[i][2] = v[1], got++; if (v[3] >= 0) la[i][3] = v[3]; if (v[5] >= 0) la[i][4] = (int64_t)b[i].plan - 1; if (nc == 16 && v[7] >= 0) la[i][1] = v[7]; } fclose(f); fprintf(stderr, "real return points for %d blocks\n", got); }
    static int slot[MAXW][NU]; for (int i = 0; i < MAXW; i++) for (int u = 0; u < NU; u++) slot[i][u] = -1; uint64_t acq = 0;
    big = calloc(1 << 24, 1); seen = calloc(1 << 26, 1);
    int small = (int)ev("SMALLBUF", 0), nsf = 0, *sf = calloc(T + 1, 4); static K k[MAXW]; int full = 0, next = 0, front = 0, placed = 0, done = 0, nbuf = 0, ndict = W, nfree = 0; int *st = calloc(T + 1, 4), *own = calloc(T + 1, 4), *bufof = calloc(T + 1, 4), *known = calloc(T + 1, 4), *fre = calloc(T + 1, 4), *bd = calloc(T + 1, 4), *pre = calloc(T + 1, 4), ll[MAXW]; int npre = W; for (int i = 0; i < W; i++) ll[i] = i;
    int lim = (int)ev("LIM", 0), ownl = (int)ev("OWN", 0), shift = (int)ev("SHIFT", 0); hseed = ev("HSEED", 0); PF = (int)ev("PF", 0); double jit = getenv("JIT") ? atof(getenv("JIT")) : 0; if (lim && lim < T) T = lim; else if (lim) return 9;
    double *when = calloc(T + 1, 8); for (int i = 0; i < W; i++) k[i].dict = i; // st 1 planned and waiting, 2 being spelled
    uint64_t w0 = 0, cross = 0, parked = 0, takes = 0; int on = lim != 0, live = 0, maxlive = 0; double t0 = 0, tp = 0, tf = 0, idle = 0; int np = 0, nf = 0;
    while (lim ? done < lim : full < N + warm) {
        int w = 0; for (int i = 1; i < W; i++) if (k[i].t < k[w].t) w = i;
        K *x = &k[w];
        if (pause && on && x->t > nextp && w == pw) { if (nextp) x->t += pause; nextp = x->t - (nextp ? pause : 0) + every; pw = (pw + 3) % W; continue; }
        if (!x->job) { // Pool::take
            int i = front;
            if (early) while (placed < T && known[placed]) placed++; else placed = front;
            // with early lengths, any placed and planned block may be spelled; shipped, only the front one
            int j = -1; if (early) { for (int q = front; q < placed; q++) if (st[q] == 1) { j = q; break; } } else if (st[i] == 1) j = i;
            int hb = 0; if (stk && role[w] == 1 && next < T && next - front < win) { for (int q = front; q < next && st[q] == 1; q++) hb += b[JOB(q)].full; hb = hb < stk; }
            if (j >= 0 && when[j] <= x->t && !(hb && b[JOB(j)].full)) { if (b[JOB(j)].full) role[w] = 2; x->job = 2; x->blk = j; x->buf = bufof[j]; st[j] = 2; while (front < T && st[front] == 2) front++; x->at = b[JOB(j)].plan; x->end = x->at + b[JOB(j)].fin; if (on) { cross += own[j] != w; nf++; tf -= x->t; } continue; }
            if (next < T && next - i < win) { int q = next++; int u = -1; if (!(late && b[JOB(q)].full)) { GET(u, JOB(q)); } if (b[JOB(q)].full) role[w] = 1;
                if (on) parked += live, takes++; x->job = 1; x->blk = q; x->buf = u; x->at = 0; x->end = b[JOB(q)].plan; own[q] = w; bufof[q] = u; if (on) np++, tp -= x->t; continue; }
            double m = 1e300; for (int o = 0; o < W; o++) if (o != w && k[o].job && k[o].t < m) m = k[o].t; if (m == 1e300) return 4; if (on) idle += m + 1 - x->t; x->t = m + 1; continue; // wait for the next event
        }
        B *g = &b[JOB(x->blk)]; uint32_t *p = r + g->at; double t = x->t, base = (x->job == 1 ? pb : fb) * (jit ? 1 + jit * ((mix(x->blk * 2 + x->job + hseed * 7 + 12345) & 1023) / 1023.0 - .5) : 1); gon = on;
        for (int z = 0; z < 256 && x->at < x->end; z++, x->at++) {
            uint32_t v = p[x->at]; int cl = v >> 29; gcl = cl; int d = v >> 28 & 1, lv; uint64_t l = v & 0xfffffff; t += base * sp[w];
            if (rel && stage && !ownl && x->job == 1) for (int u = 1; u < 5; u++) if (slot[w][u] >= 0 && (int64_t)x->at == la[JOB(x->blk)][u]) { fr[u][nfr[u]++] = slot[w][u]; slot[w][u] = -1; back++; }
            if (x->job == 1 && early && x->at == g->len) known[x->blk] = 1;
            if (x->buf < 0 && (cl == TAPE || cl == PROG)) { GET(x->buf, JOB(x->blk)); bufof[x->blk] = x->buf; }
            uint64_t o = 0; int u = stage && x->job == 1 ? unit(cl, l, &o) : 0; if (u && !(stage >> u & 1)) u = 0;
            if (u) { if (ownl) slot[w][u] = w; else if (slot[w][u] < 0) { slot[w][u] = nfr[u] ? fr[u][--nfr[u]] : made[u]++; acq += on; } o += shift * (u * 7 + slot[w][u] * 13);
                l = o | SHARED << 58 | (uint64_t)((1 << 20) + (u << 12) + slot[w][u]) << 32; uint64_t h = mix(l >> 6) & ((1 << 26) - 1); if (!seen[h]) { seen[h] = 1; pages++; t += 5308 * sp[w]; for (int j = 0; j < 64; j++) shr(core[w], (l & ~63ull) | j, 1); }
                lv = shr(core[w], l, d); cu[u][lv] += on; if ((int64_t)x->at == la[JOB(x->blk)][u] && !rel && !ownl) { fr[u][nfr[u]++] = slot[w][u]; slot[w][u] = -1; } }
            else if (cl == OUT || (cl == EDGES && host)) { l += base_[x->blk] + (cl == EDGES ? 256 : 0); t += touch(w, l) * sp[w]; if (noout && cl == OUT) continue; lv = shr(core[w], l | SHARED << 58, d);
                if (lag && cl == OUT) { uint64_t *f_ = &F[x->blk], *m_ = &M[x->blk]; if (!*m_) *f_ = *m_ = l; if (l > *m_) *m_ = l; while (*m_ - *f_ > lag) flush(core[w], (*f_)++ | SHARED << 58), t += fc; } }
            else if (cl == INPUT) lv = shr(core[w], (l + ((uint64_t)x->blk << 14)) | SHARED << 58 | 1ull << 56, d);
            else { uint64_t key; int sh = cl == TAPE || cl == DICT || cl == LL || cl == PROG; if (cl == TAPE || cl == LL) key = SHARED << 58 | (uint64_t)(16384 + (cl == TAPE ? pre[x->buf] : ll[w])) << 32; else if (cl == PROG) key = SHARED << 58 | (uint64_t)(64 + x->buf) << 32; else if (cl == DICT) key = SHARED << 58 | (uint64_t)(8192 + (x->job == 1 && g->full ? x->dict : bd[x->buf])) << 32; else key = (uint64_t)w << 58;
                l |= key; uint64_t h = mix(l >> 6) & ((1 << 26) - 1); if (!seen[h]) { seen[h] = 1; pages++; t += 5308 * sp[w]; for (int j = 0; j < 64; j++) sh ? shr(core[w], (l & ~63ull) | j, 1) : acc(core[w], (l & ~63ull) | j, 1); }
                lv = sh ? shr(core[w], l, d) : acc(core[w], l, d); }
            t += (lv == 0 ? 0 : lv == 1 ? 4 : lv == 2 ? 8 : lv == 3 ? 25 : 20) * sp[w]; c[x->job - 1][cl][lv]++; if (lv == 3) kd[cl][kind]++; if (lv == 2) kh[cl][kind]++;
        }
        x->t = t;
        if (x->at < x->end) continue;
        if (lag && x->job == 2) while (F[x->blk] < M[x->blk]) flush(core[w], F[x->blk]++ | SHARED << 58), t += fc; x->t = t;
        for (int u = 0; u < NU; u++) if (slot[w][u] >= 0 && !ownl) { fr[u][nfr[u]++] = slot[w][u]; slot[w][u] = -1; }
        if (x->job == 1 && x->buf < 0) { GET(x->buf, JOB(x->blk)); bufof[x->blk] = x->buf; }
        if (x->job == 1) { int s = x->dict; if (g->full) { x->dict = bd[x->buf]; bd[x->buf] = s; } if (g->swap) { s = ll[w]; ll[w] = pre[x->buf]; pre[x->buf] = s; } if (early && !g->full) known[x->blk] = 1; st[x->blk] = 1; when[x->blk] = t; if (on) tp += t; x->job = 0;
            if (early) { while (placed < T && known[placed]) placed++; if (x->blk < placed) { int j = x->blk; x->job = 2; st[j] = 2; while (front < T && st[front] == 2) front++; x->at = g->plan; x->end = x->at + g->fin; if (on) nf++, tf -= t; } } }
        else { if (small && !g->full) sf[nsf++] = x->buf; else fre[nfree++] = x->buf; live--; done++; full += g->full; x->job = 0; if (on) tf += t;
            if (!on && full == warm) { on = 1; w0 = wb; memset(c, 0, sizeof c); memset(kd, 0, sizeof kd); memset(kh, 0, sizeof kh); t0 = t; pages = fresh = 0; tp = tf = idle = 0; np = nf = 0; for (int i = 0; i < W; i++) if (k[i].job) *(k[i].job == 1 ? &tp : &tf) -= k[i].t, *(k[i].job == 1 ? &np : &nf) += 1; } }
    }
    double e = 0; for (int i = 0; i < W; i++) { if (k[i].t > e) e = k[i].t; if (k[i].job) *(k[i].job == 1 ? &tp : &tf) += k[i].t; }
    double dram = 0, l3 = 0; for (int j = 0; j < 2; j++) for (int q = 0; q < CLS; q++) if (q != OUT && q != INPUT) dram += c[j][q][3], l3 += c[j][q][2];
    printf("in %.0f pages %.0f | W %d win %d | scratch: DRAM %.0f L3 %.0f | output: L2 %.0f L3 %.0f DRAM %.0f | other core %.0f | written back %.0f | spelled elsewhere %.0f%% | programs alive %.1f mean %d most, %d made | plan %.2f finish %.2f ms, idle %.1f%%, %.3f ms a block\n", (double)(c[0][INPUT][3]) / N, (double)pages / N, W, win, dram / N, l3 / N, (double)c[1][OUT][1] / N, (double)c[1][OUT][2] / N, (double)c[1][OUT][3] / N,
        (double)(c[0][TAPE][4] + c[1][TAPE][4] + c[0][DICT][4] + c[1][DICT][4] + c[1][OUT][4] + c[0][EDGES][4]) / N, (double)(wb - w0) / N, 100.0 * cross / (nf ? nf : 1), (double)parked / (takes ? takes : 1), maxlive, nbuf, tp / N / 4.89e6, tf / N / 4.89e6, 100 * idle / ((e - t0) * W), (e - t0) / N / 4.89e6);
    { double a[3] = {0}, h[3] = {0}; for (int q = 0; q < CLS; q++) if (q != OUT && q != INPUT) for (int i = 0; i < 3; i++) a[i] += kd[q][i], h[i] += kh[q][i]; double pp = 0; for (int q = 0; q < CLS; q++) if (q != OUT && q != INPUT) pp += pfc[q]; printf("    KIND dram alone %.0f pair %.0f stream %.0f | l3 alone %.0f pair %.0f stream %.0f | own other-core %.0f | prefetched scratch DRAM %.0f all %.0f L3 %.0f | wall %.3f ms\n", a[0]/N, a[1]/N, a[2]/N, h[0]/N, h[1]/N, h[2]/N, (double)c[0][PRIV][4]/N, pp/N, (double)pfd/N, (double)pfl3/N, (e - t0)/4.89e6); if (ev("DETAIL", 0)) for (int q = 0; q < CLS; q++) printf("    kind %-12s dram %5.0f %5.0f %5.0f\n", NAME[q], (double)kd[q][0]/N, (double)kd[q][1]/N, (double)kd[q][2]/N); }
    if (stage || lag) printf("    returned %.1f acq %.1f made syms %d queues %d strips %d links %d heap %d | flushed %.0f dirty %.0f\n", (double)back / N, (double)acq / N, made[1], made[2], made[3], made[4], made[5], (double)flushed / N, (double)flushwb / N);
    if (ev("DETAIL", 0)) for (int q = 0; q < CLS; q++) printf("    %-12s plan L3 %6.0f DRAM %6.0f other %6.0f | finish L3 %6.0f DRAM %6.0f other %6.0f\n", NAME[q], (double)c[0][q][2] / N, (double)c[0][q][3] / N, (double)c[0][q][4] / N, (double)c[1][q][2] / N, (double)c[1][q][3] / N, (double)c[1][q][4] / N);
    return 0;
}

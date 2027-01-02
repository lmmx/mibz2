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
#define MAXW 20
#define SHARED 63ull
static C L1[MAXW], L2[MAXW], L3; static int W; static uint64_t wb;
static void l3in(uint64_t l) { uint64_t v; int vd; ins(&L3, l, 0, &v, &vd); if (v) { int w = (int)((v - 1) >> 58), e = w + 1; if (w == SHARED) w = 0, e = W; for (; w < e; w++) { vd |= drop(&L1[w], v - 1) == 2; vd |= drop(&L2[w], v - 1) == 2; } wb += vd; } }
static void down(int w, int lv, uint64_t v) { int i = -1; if (lv < 2 && (i = find(&L2[w], v)) >= 0) { L2[w].d[i] = 1; return; } if ((i = find(&L3, v)) >= 0) L3.d[i] = 1; else wb++; }
static int acc(int w, uint64_t l, int d) { // 0 L1, 1 L2, 2 L3, 3 DRAM
    uint64_t v; int vd, i = find(&L1[w], l), lv = 0;
    if (i >= 0) { L1[w].age[i] = ++L1[w].clk; L1[w].d[i] |= d; return 0; }
    if ((i = find(&L2[w], l)) >= 0) { L2[w].age[i] = ++L2[w].clk; lv = 1; }
    else { if ((i = find(&L3, l)) >= 0) { L3.age[i] = ++L3.clk; lv = 2; } else { lv = 3; l3in(l); } ins(&L2[w], l, 0, &v, &vd); if (v && vd) down(w, 2, v - 1); }
    ins(&L1[w], l, d, &v, &vd); if (v && vd) down(w, 1, v - 1); return lv;
}
// A line that more than one core may hold: 4 when another core's dirty copy had to be fetched.
static int shr(int w, uint64_t l, int d) {
    int i = find(&L1[w], l); if (i >= 0 && (!d || L1[w].d[i])) return acc(w, l, d);
    int hit = 0; for (int o = 0; o < W; o++) if (o != w) for (int j = 0; j < 2; j++) { C *c = j ? &L2[o] : &L1[o]; int q = find(c, l); if (q < 0) continue;
        if (c->d[q]) { hit = 1; c->d[q] = 0; int z = find(&L3, l); if (z >= 0) L3.d[z] = 1; } if (d) c->tag[q] = 0; }
    int lv = acc(w, l, d); return hit ? 4 : lv;
}
static uint64_t ev(const char *n, uint64_t d) { char *e = getenv(n); return e ? strtoull(e, 0, 10) : d; }
enum { PRIV, EDGES, TAPE, DICT, OUT, CLS };
static const char *NAME[] = { "own scratch", "links", "tape", "dictionary", "output" };
typedef struct { uint64_t at, plan, fin, len; } B;
typedef struct { int job, blk, buf, dict; uint64_t at, end; double t; int nc, cp, held; uint64_t ce[4]; double tc, w0; } K; // job 0 idle, 1 plan, 2 finish
#define BLK 14064
static uint8_t *big, *seen;
static uint64_t c[2][CLS][5];
static int hs, far_, noout; static uint64_t fresh, pages;
static uint64_t late; static double touch(int w, uint64_t l) { // first touch of an output page: the kernel clears it
    uint64_t e = l >> hs; if (big[e]) return 0; late++; big[e] = 1; fresh++; uint64_t n = 1ull << (hs - 6), p = (l >> 6) & (n - 1);
    for (uint64_t k = 0; k < n; k++) { uint64_t q = k; if (far_) { // from the far end inwards, the touched page last
            uint64_t left = p, right = n - 1 - p, both = left < right ? left : right, far1 = n - 1 - 2 * both;
            if (k < far1) q = left < right ? n - 1 - k : k; else if (k == n - 1) q = p; else { uint64_t r = (k - far1) / 2, base = p - both; q = (k - far1) & 1 ? p + both - r : base + r; } }
        if (!noout) for (int j = 0; j < 64; j++) shr(w, (((e << (hs - 6)) + q) << 6 | j) | SHARED << 58, 1); }
    return hs == 6 ? 5308 : 4500 + 1400.0 * n; }
// CLR us an extent: the clear takes time, in 64 steps, from the far end to the base. RULE 1: arm R of owned-huge-first-touch, 2: arm O.
// RULE 3: arm R, but each hand-out clears AHEAD extents beyond the block's own, its clears before its waits.
static int ahead; static double *rdy; static uint64_t high; static double clr; static int rule;
static uint64_t nahead; static uint64_t nclear, nwait, npark, inflight, maxfl; static double waitc, maxwait, clearc;
static void clearstep(int w, uint64_t e, int cp) { if (!noout) for (int p = 511 - 8 * cp, z = 0; z < 8; z++, p--) for (int j = 0; j < 64; j++) shr(w, ((e << 9) + (uint64_t)p) << 6 | j | SHARED << 58, 1); }
int main(int ac, char **av) {
    if (ac < 3) return 1;
    W = (int)ev("W", 10); int N = (int)ev("N", 120), warm = (int)ev("WARM", 60), win = (int)ev("WIN", 4 * W), fifo = (int)ev("FREE", 0), endc = (int)ev("END", 0), early = (int)ev("EARLY", 0), host = (int)ev("HOST", 0), T = N + warm + (endc ? 0 : 3 * W + win);
    POL = (int)ev("POL", 0); hs = (int)ev("HUGE", 6); far_ = (int)ev("FAR", 0); noout = (int)ev("NOOUT", 0); double pb = getenv("PB") ? atof(getenv("PB")) : 1.88, fb = getenv("FB") ? atof(getenv("FB")) : 2.78;
    FILE *f = fopen(av[1], "rb"); if (!f) return 2; fseek(f, 0, SEEK_END); uint32_t *r = mmap(0, ftell(f), PROT_READ, MAP_SHARED, fileno(f), 0); if (r == MAP_FAILED) return 2; fclose(f); // shared by every arm running
    static B b[4096]; int nb = 0; f = fopen(av[2], "r"); while (fscanf(f, "%lu %lu %lu %lu", &b[nb].at, &b[nb].plan, &b[nb].fin, &b[nb].len) == 4) nb++; fclose(f);
    L3 = mk((size_t)ev("L3MB", 20) << 20, 16, 1); for (int i = 0; i < W; i++) L1[i] = mk(32 << 10, 8, 0), L2[i] = mk(256 << 10, 4, 0);
    clr = (double)ev("CLR", 0) * 4890.0; rule = (int)ev("RULE", clr > 0 ? 1 : 0); if (clr > 0) hs = 15; ahead = rule == 3 ? (int)ev("AHEAD", 1) : 0; rdy = malloc(8 << 16); for (int i = 0; i < 1 << 16; i++) rdy[i] = 1e300;
    big = calloc(1 << 24, 1); seen = calloc(1 << 26, 1);
    static K k[MAXW]; int next = 0, front = 0, placed = 0, done = 0, nbuf = 0, ndict = W, nfree = 0; int *st = calloc(T + 1, 4), *own = calloc(T + 1, 4), *bufof = calloc(T + 1, 4), *known = calloc(T + 1, 4), *fre = calloc(T + 1, 4), *bd = calloc(T + 1, 4);
    double *when = calloc(T + 1, 8); for (int i = 0; i < W; i++) k[i].dict = i; // st 1 planned and waiting, 2 being spelled
    uint64_t w0 = 0, cross = 0, parked = 0, takes = 0; int on = 0, live = 0, maxlive = 0; double t0 = 0, tp = 0, tf = 0, idle = 0; int np = 0, nf = 0;
    while (done < N + warm) {
        int w = 0; for (int i = 1; i < W; i++) if (k[i].t < k[w].t) w = i;
        K *x = &k[w];
        if (!x->job) { // Pool::take
            int i = front;
            if (early) while (placed < T && known[placed]) placed++; else placed = front;
            // with early lengths, any placed and planned block may be spelled; shipped, only the front one
            int j = -1; if (early) { for (int q = front; q < placed; q++) if (st[q] == 1) { j = q; break; } } else if (st[i] == 1) j = i;
            int park = 0;
            if (j >= 0 && when[j] <= x->t && clr > 0 && rule != 2) { uint64_t e0 = (uint64_t)j * BLK >> 15, eb = ((uint64_t)j * BLK + BLK - 2) >> 15; if (rule == 5 && eb < high && rdy[eb] > x->t && next < T && next - front < win) park = 1; if (e0 < high && rdy[e0] > x->t && next < T && next - front < win) { park = 1; if (on) npark++; } if ((rule == 4 || rule == 5) && e0 < high && rdy[e0] > x->t && high <= e0 + 1 && high <= ((uint64_t)T * BLK - 2) >> 15) { x->job = 3; x->ce[0] = high++; x->cp = 0; continue; } }
            if (j >= 0 && when[j] <= x->t && !park) {
                if (clr > 0) { uint64_t e0 = (uint64_t)j * BLK >> 15, e1 = ((uint64_t)j * BLK + BLK - 2) >> 15; x->nc = x->cp = 0; x->held = e0 < high; x->w0 = x->t; uint64_t le = endc ? ((uint64_t)T * BLK - 2) >> 15 : ~0ull >> 1, eN = e1 + ahead < le ? e1 + ahead : le; for (uint64_t e = e0 > high ? e0 : high; e <= eN; e++) x->ce[x->nc++] = e; if (ahead || (rule == 4 || rule == 5)) x->held = 1; if (eN + 1 > high) high = eN + 1; } x->job = 2; x->blk = j; x->buf = bufof[j]; st[j] = 2; while (front < T && st[front] == 2) front++; x->at = b[j % nb].plan; x->end = x->at + b[j % nb].fin; if (on) { cross += own[j] != w; nf++; tf -= x->t; } continue; }
            if (next < T && next - i < win) { int q = next++; int u; if (nfree) { if (fifo) { u = fre[0]; memmove(fre, fre + 1, --nfree * sizeof *fre); } else u = fre[--nfree]; } else { u = nbuf++; bd[u] = ndict++; }
                live++; if (on && live > maxlive) maxlive = live; if (on) parked += live, takes++; x->job = 1; x->blk = q; x->buf = u; x->at = 0; x->end = b[q % nb].plan; own[q] = w; bufof[q] = u; if (on) np++, tp -= x->t; continue; }
            double m = 1e300; for (int o = 0; o < W; o++) if (o != w && k[o].job && k[o].t < m) m = k[o].t; if (m == 1e300) return 4; if (on) idle += m + 1 - x->t; x->t = m + 1; continue; // wait for the next event
        }
        if (x->job == 3) { if (!x->cp) { inflight++; if (on && inflight > maxfl) maxfl = inflight; if (on) nclear++, clearc += clr, nahead++; } clearstep(w, x->ce[0], x->cp); x->t += clr / 64; if (++x->cp == 64) { rdy[x->ce[0]] = x->t; big[x->ce[0]] = 1; inflight--; x->cp = 0; x->job = 0; } continue; }
        if (x->job == 2 && clr > 0) {
            uint64_t e0 = (uint64_t)x->blk * BLK >> 15, e1 = ((uint64_t)x->blk * BLK + BLK - 2) >> 15; if ((ahead || (rule == 4 || rule == 5)) && !x->nc && rdy[e1] > rdy[e0]) e0 = e1;
            if (x->held && !((ahead || (rule == 4 || rule == 5)) && x->nc)) { // the first extent is another worker's
                if (rdy[e0] <= x->t) { double d = x->t - x->w0; if (d > 0 && on) { nwait++; waitc += d; if (d > maxwait) maxwait = d; } x->held = 0; }
                else if (rdy[e0] < 1e299) { x->t = rdy[e0]; continue; }
                else { double m = 1e300; for (int o = 0; o < W; o++) if (o != w && k[o].job && k[o].t < m && k[o].t > x->t) m = k[o].t; x->t = m == 1e300 ? x->t + 100 : m; continue; } }
            if (x->nc) { if (!x->cp) { inflight++; if (on && inflight > maxfl) maxfl = inflight; if (on) nclear++, clearc += clr; }
                clearstep(w, x->ce[0], x->cp); x->t += clr / 64;
                if (++x->cp == 64) { rdy[x->ce[0]] = x->t; for (int q = 0; q < 1; q++) big[x->ce[0]] = 1; inflight--; x->cp = 0; if (ahead || rule == 5 || rule == 4) x->w0 = x->t; x->nc--; for (int q = 0; q < x->nc; q++) x->ce[q] = x->ce[q + 1]; }
                continue; } }
        B *g = &b[x->blk % nb]; uint32_t *p = r + g->at; double t = x->t, base = x->job == 1 ? pb : fb;
        for (int z = 0; z < 256 && x->at < x->end; z++, x->at++) {
            uint32_t v = p[x->at]; int cl = v >> 29, d = v >> 28 & 1, lv; uint64_t l = v & 0xfffffff; t += base;
            if (x->job == 1 && early && x->at == g->len) known[x->blk] = 1;
            if (cl == OUT || (cl == EDGES && host)) { l += (uint64_t)x->blk * BLK + (cl == EDGES ? 256 : 0); t += touch(w, l); if (noout && cl == OUT) continue; lv = shr(w, l | SHARED << 58, d); }
            else { uint64_t key; int sh = cl == TAPE || cl == DICT; if (cl == TAPE) key = SHARED << 58 | (uint64_t)(64 + x->buf) << 32; else if (cl == DICT) key = SHARED << 58 | (uint64_t)(8192 + (x->job == 1 ? x->dict : bd[x->buf])) << 32; else key = (uint64_t)w << 58;
                l |= key; uint64_t h = mix(l >> 6) & ((1 << 26) - 1); if (!seen[h]) { seen[h] = 1; pages++; t += 5308; for (int j = 0; j < 64; j++) sh ? shr(w, (l & ~63ull) | j, 1) : acc(w, (l & ~63ull) | j, 1); }
                lv = sh ? shr(w, l, d) : acc(w, l, d); }
            t += lv == 0 ? 0 : lv == 1 ? 4 : lv == 2 ? 8 : lv == 3 ? 25 : 20; c[x->job - 1][cl][lv]++;
        }
        x->t = t;
        if (x->at < x->end) continue;
        if (x->job == 1) { int s = x->dict; x->dict = bd[x->buf]; bd[x->buf] = s; st[x->blk] = 1; when[x->blk] = t; if (on) tp += t; x->job = 0;
            if (early) { while (placed < T && known[placed]) placed++; if (x->blk < placed) { int j = x->blk; x->job = 2; st[j] = 2; while (front < T && st[front] == 2) front++; x->at = g->plan; x->end = x->at + g->fin; if (on) nf++, tf -= t; } } }
        else { fre[nfree++] = x->buf; live--; done++; x->job = 0; if (on) tf += t;
            if (done == warm) { on = 1; w0 = wb; memset(c, 0, sizeof c); t0 = t; pages = fresh = 0; tp = tf = idle = 0; np = nf = 0; nahead = nclear = nwait = npark = maxfl = 0; waitc = maxwait = clearc = 0; late = 0; for (int i = 0; i < W; i++) if (k[i].job && k[i].job != 3) *(k[i].job == 1 ? &tp : &tf) -= k[i].t, *(k[i].job == 1 ? &np : &nf) += 1; } }
    }
    double e = 0; for (int i = 0; i < W; i++) { if (k[i].t > e) e = k[i].t; if (k[i].job && k[i].job != 3) *(k[i].job == 1 ? &tp : &tf) += k[i].t; }
    double dram = 0, l3 = 0; for (int j = 0; j < 2; j++) for (int q = 0; q < OUT; q++) dram += c[j][q][3], l3 += c[j][q][2];
    printf("W %d win %d | scratch: DRAM %.0f L3 %.0f | output: L2 %.0f L3 %.0f DRAM %.0f | other core %.0f | written back %.0f | spelled elsewhere %.0f%% | programs alive %.1f mean %d most, %d made | plan %.2f finish %.2f ms, idle %.1f%%, %.3f ms a block\n", W, win, dram / N, l3 / N, (double)c[1][OUT][1] / N, (double)c[1][OUT][2] / N, (double)c[1][OUT][3] / N,
        (double)(c[0][TAPE][4] + c[1][TAPE][4] + c[0][DICT][4] + c[1][DICT][4] + c[1][OUT][4] + c[0][EDGES][4]) / N, (double)(wb - w0) / N, 100.0 * cross / (nf ? nf : 1), (double)parked / (takes ? takes : 1), maxlive, nbuf, tp / np / 4.89e6, tf / nf / 4.89e6, 100 * idle / ((e - t0) * W), (e - t0) / N / 4.89e6);
    if (clr > 0) printf("    CLR %.0f us: clears %lu (%.3f a block), core-ms a call: clear %.1f wait %.2f idle %.2f | waits %lu longest %.0f us, finishes passed over %lu, clears at once %lu, ahead %lu, unowned touches %lu | per 932 blocks %.2f ms\n", clr / 4890, nclear, (double)nclear / N, clearc / N * 932 / 4.89e6, waitc / N * 932 / 4.89e6, idle / N * 932 / 4.89e6, nwait, maxwait / 4890, npark, maxfl, nahead, late, (e - t0) / N / 4.89e6 * 932);
    else printf("    idle core-ms a call %.2f | per 932 blocks %.2f ms\n", idle / N * 932 / 4.89e6, (e - t0) / N / 4.89e6 * 932);
    if (ev("DETAIL", 0)) for (int q = 0; q < CLS; q++) printf("    %-12s plan L3 %6.0f DRAM %6.0f other %6.0f | finish L3 %6.0f DRAM %6.0f other %6.0f\n", NAME[q], (double)c[0][q][2] / N, (double)c[0][q][3] / N, (double)c[0][q][4] / N, (double)c[1][q][2] / N, (double)c[1][q][3] / N, (double)c[1][q][4] / N);
    return 0;
}

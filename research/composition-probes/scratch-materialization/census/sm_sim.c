// Size-scaled 10-worker inclusive-L3 cache model calibrated to 54b17ed5's stage.c & PR #4114.
// Models exact per-block active byte footprints from census.jsonl across the real 431-block
// Wikidata order x4 (1,724 blocks, including 198 short blocks) + 2 shuffles, AND c06 distinct.
// Policies: 0 = LRU, 1 = random-but-MRU (closest match to #4114's 1.421 GB reads), 2 = QLRU.
// NOTE: This is an analytical rank/sizing model calibrated to stage.c and #4114 — NOT a
// substitute for real Valgrind callgrind/lackey traces (which we run separately on actual binaries).
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct { int l3, sets, ways; uint64_t *tag; uint32_t *age; uint8_t *d; uint32_t clk; } C;
static int POL = 1;
static uint64_t rs = 88172645463325252ull;

static void norm(C *c, int s) {
    uint32_t m = 0;
    for (int i = s; i < s + c->ways; i++) if (c->tag[i] && c->age[i] > m) m = c->age[i];
    if (m < 3) for (int i = s; i < s + c->ways; i++) c->age[i] += 3 - m;
}
static inline void hit3(C *c, int i) {
    if (POL < 2) { c->age[i] = ++c->clk; return; }
    c->age[i] = c->age[i] >= 2 ? 1 : 0;
    norm(c, i - i % c->ways);
}
static C mk(size_t bytes, int ways, int l3) {
    C c = { l3, (int)(bytes / 64 / ways), ways, 0, 0, 0, 0 };
    size_t n = (size_t)c.sets * ways;
    c.tag = calloc(n, 8); c.age = calloc(n, 4); c.d = calloc(n, 1);
    return c;
}
static inline uint64_t mix(uint64_t x) { x ^= x >> 31; x *= 0x9e3779b97f4a7c15ull; return x ^ (x >> 29); }
static inline int set_of(C *c, uint64_t l) { uint64_t h = mix(l >> 6) << 6 | (l & 63); return (int)(((unsigned __int128)h * (unsigned __int128)c->sets) >> 64) * c->ways; }
static inline int find(C *c, uint64_t l) {
    int s = set_of(c, l);
    for (int i = s; i < s + c->ways; i++) if (c->tag[i] == l + 1) return i;
    return -1;
}
static void ins(C *c, uint64_t l, int d, uint64_t *vl, int *vd) {
    int s = set_of(c, l), v = s;
    if (c->l3 && POL == 2) {
        v = -1;
        for (int i = s; i < s + c->ways && v < 0; i++) if (!c->tag[i]) v = i;
        for (int i = s; i < s + c->ways && v < 0; i++) if (c->age[i] >= 3) v = i;
        *vl = c->tag[v]; *vd = c->d[v];
        c->tag[v] = l + 1; c->d[v] = d; c->age[v] = 1;
        norm(c, s); return;
    }
    for (int i = s; i < s + c->ways; i++) {
        if (!c->tag[i]) { v = i; break; }
        if ((int32_t)(c->age[i] - c->age[v]) < 0) v = i;
    }
    if (c->l3 && POL == 1 && c->tag[v]) {
        int m = s;
        for (int i = s; i < s + c->ways; i++) if ((int32_t)(c->age[i] - c->age[m]) > 0) m = i;
        do { rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17; v = s + (int)(rs % c->ways); } while (v == m);
    }
    *vl = c->tag[v]; *vd = c->d[v];
    c->tag[v] = l + 1; c->d[v] = d; c->age[v] = ++c->clk;
}

#define MAXW 16
static C L3;
static uint64_t dram_r, l3_h;
static uint64_t dram_cls[8]; // 0=syms+bms, 1=queues, 2=flat, 3=edges, 4=tape, 5=dict, 6=out, 7=strips/other

static inline void touch(int cl, uint64_t line, int dirty) {
    int i = find(&L3, line);
    if (i >= 0) { hit3(&L3, i); if (dirty) L3.d[i] = 1; l3_h++; return; }
    uint64_t vl; int vd;
    ins(&L3, line, dirty, &vl, &vd);
    dram_r++;
    dram_cls[cl]++;
}

// Per-block active line counts (from census.jsonl)
typedef struct {
    int full;
    int n_out, syms_l, bm_l, q_l, flat_l, edges_l, strips_l, tape_l, dict_l, pages_l;
} Blk;

// Worker + pool model matching Pool::take (W=10, window=40, LIFO free list)
typedef struct { int job, blk, buf, dict; double t; } Wk;

static int run_one(Blk *blks, int nb, int *seq, int total, int pol, int shuf_seed, int warm,
                   double *out_dram_full, double out_cls[8], int *out_max_buf, int *out_max_live) {
    POL = pol;
    rs = 88172645463325252ull ^ (uint64_t)shuf_seed * 0x9e3779b97f4a7c15ull;
    free(L3.tag); free(L3.age); free(L3.d);
    L3 = mk(20 << 20, 16, 1);
    dram_r = l3_h = 0; memset(dram_cls, 0, sizeof dram_cls);

    int *order = malloc(total * sizeof(int));
    for (int i = 0; i < total; i++) order[i] = seq[i];
    if (shuf_seed) {
        uint64_t s = 0xdeadbeefull + shuf_seed;
        for (int i = total - 1; i > 0; i--) {
            s ^= s << 13; s ^= s >> 7; s ^= s << 17;
            int j = (int)(s % (i + 1));
            int tmp = order[i]; order[i] = order[j]; order[j] = tmp;
        }
    }

    int W = 10, win = 40;
    Wk wk[MAXW]; memset(wk, 0, sizeof wk);
    int *st = calloc(total, 4); // 0=unplanned, 1=waiting finish, 2=finishing/done
    int *bufof = calloc(total, 4);
    int *fre = calloc(total + 64, 4); int nfree = 0;
    int *bd = calloc(total + 64, 4);
    int *pre = calloc(total + 64, 4);
    for (int i = 0; i < W; i++) wk[i].dict = i;
    int nbuf = 0, next = 0, front = 0, done = 0, live = 0, maxlive = 0, full_done = 0;
    int on = 0;
    double plan_ms = 0.73, fin_ms = 0.55;
    // unique address spaces per class (shifted high bits)
    // worker-local: w<<32 | cl<<24 | line
    // buffer-owned: 1<<48 | buf<<24 | cl<<20 | line
    // output:       2<<48 | blk<<20 | line
    uint64_t full_cnt = 0;
    uint64_t base_r = 0, base_cls[8] = {0};

    while (done < total) {
        int w = 0;
        for (int i = 1; i < W; i++) if (wk[i].t < wk[w].t) w = i;
        Wk *x = &wk[w];
        if (x->job == 1) {
            // Plan finished -> enter waiting state
            int bi = order[x->blk];
            Blk *g = &blks[bi];
            if (g->full) { int s = x->dict; x->dict = bd[x->buf]; bd[x->buf] = s; }
            st[x->blk] = 1;
            x->job = 0;
        } else if (x->job == 2) {
            int bi = order[x->blk];
            Blk *g = &blks[bi];
            fre[nfree++] = x->buf;
            live--; done++;
            if (on && g->full) full_cnt++;
            if (!on && g->full && ++full_done >= warm) {
                on = 1; base_r = dram_r; memcpy(base_cls, dram_cls, sizeof dram_cls);
            }
            x->job = 0;
        }
        // Take next job: ready finish at front first, else plan within window
        int fpick = -1;
        for (int j = front; j < next; j++) if (st[j] == 1) { fpick = j; break; }
        if (fpick >= 0) {
            x->job = 2; x->blk = fpick; x->buf = bufof[fpick]; st[fpick] = 2;
            while (front < next && st[front] == 2) front++;
            int bi = order[fpick]; Blk *g = &blks[bi];
            if (g->full) {
                x->t += fin_ms;
                // Finish touches: tape (read), dict (read), pages (read), output (write 1x)
                int ml = g->tape_l, dl = g->dict_l, ol = g->n_out, pl = g->pages_l;
                int steps = ml > ol ? ml : ol; if (steps < 1) steps = 1;
                for (int k = 0; k < pl; k++) touch(7, (1ull<<48)|((uint64_t)x->buf<<24)|(7ull<<20)|k, 0);
                // Interleaved streaming finish (tile CRC keeps output hot in L1/L2)
                for (int k = 0; k < ml; k++) {
                    touch(4, (1ull<<48)|((uint64_t)x->buf<<24)|(4ull<<20)|k, 0);
                    if ((k & 3) == 0 && dl > 0) {
                        int dline = (int)((mix((uint64_t)k + bi*131) ) % dl);
                        touch(5, (1ull<<48)|((uint64_t)bd[x->buf]<<24)|(5ull<<20)|dline, 0);
                    }
                    int ok = (int)((int64_t)k * ol / ml);
                    touch(6, (2ull<<48)|((uint64_t)x->blk<<20)|ok, 1);
                }
                /* output already written once in loop above */
            } else {
                x->t += 0.005;
                touch(6, (2ull<<48)|((uint64_t)x->blk<<20)|0, 1);
            }
            continue;
        }
        if (next < total && next - front < win) {
            int j = next++;
            int b = nfree ? fre[--nfree] : nbuf++;
            bufof[j] = b; live++; if (live > maxlive) maxlive = live;
            x->job = 1; x->blk = j; x->buf = b;
            int bi = order[j]; Blk *g = &blks[bi];
            if (g->full) {
                x->t += plan_ms;
                uint64_t wb = (uint64_t)w << 32;
                // Stage 1: syms + bitmaps + strips + queues
                for (int k = 0; k < g->syms_l; k++) touch(0, wb|(0ull<<24)|k, 1);
                for (int k = 0; k < g->bm_l; k++) touch(0, wb|(8ull<<24)|k, 1);
                for (int k = 0; k < g->strips_l; k++) touch(7, wb|(7ull<<24)|k, 1);
                for (int k = 0; k < g->q_l; k++) touch(1, wb|(1ull<<24)|k, 1);
                // Stage 2: copy strips->edges, build nodes, FlatSlice elim
                for (int k = 0; k < g->strips_l; k++) touch(7, wb|(7ull<<24)|k, 0);
                for (int k = 0; k < g->edges_l; k++) touch(3, wb|(3ull<<24)|k, 1);
                for (int k = 0; k < g->flat_l; k++) touch(2, wb|(2ull<<24)|k, 1);
                // Stage 3: seal dict (into worker's x->dict) + wire (read queues, write edges)
                for (int k = 0; k < g->dict_l; k++) touch(5, (1ull<<48)|((uint64_t)x->dict<<24)|(5ull<<20)|k, 1);
                for (int k = 0; k < g->q_l; k++) touch(1, wb|(1ull<<24)|k, 0);
                // Stage 4: chase_pages (read edges scattered, write tape in buf)
                for (int k = 0; k < g->edges_l; k++) {
                    int ek = (int)(mix((uint64_t)k + bi*997) % g->edges_l);
                    touch(3, wb|(3ull<<24)|ek, 0);
                    if ((k & 3) == 0 && g->tape_l > 0)
                        touch(4, (1ull<<48)|((uint64_t)b<<24)|(4ull<<20)|(k % g->tape_l), 1);
                }
                for (int k = 0; k < g->tape_l; k++) touch(4, (1ull<<48)|((uint64_t)b<<24)|(4ull<<20)|k, 1);
                for (int k = 0; k < g->pages_l; k++) touch(7, (1ull<<48)|((uint64_t)b<<24)|(7ull<<20)|k, 1);
            } else {
                x->t += 0.005;
                touch(0, ((uint64_t)w<<32)|(0ull<<24)|0, 1);
            }
            continue;
        }
        // idle wait for earliest busy worker
        double m = 1e300;
        for (int o = 0; o < W; o++) if (o != w && wk[o].job && wk[o].t < m) m = wk[o].t;
        if (m == 1e300) break;
        x->t = m + 1e-6;
    }
    if (!full_cnt) full_cnt = 1;
    // Subtract output (class 6) to report scratch DRAM refetches per full block
    double scratch_r = 0;
    for (int c = 0; c < 8; c++) {
        out_cls[c] = (double)(dram_cls[c] - base_cls[c]) / full_cnt;
        if (c != 6) scratch_r += out_cls[c];
    }
    *out_dram_full = scratch_r;
    *out_max_buf = nbuf;
    *out_max_live = maxlive;
    free(order); free(st); free(bufof); free(fre); free(bd); free(pre);
    return 0;
}

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: sm_sim BLOCKS.txt [REPEAT]\n"); return 2; }
    FILE *f = fopen(argv[1], "r");
    if (!f) { perror(argv[1]); return 2; }
    int rep = argc >= 3 ? atoi(argv[2]) : 4;
    int cap = 2048, nb = 0;
    Blk *blks = malloc(cap * sizeof(Blk));
    int v[11];
    while (fscanf(f, "%d %d %d %d %d %d %d %d %d %d %d",
                  &v[0],&v[1],&v[2],&v[3],&v[4],&v[5],&v[6],&v[7],&v[8],&v[9],&v[10]) == 11) {
        if (nb == cap) { cap *= 2; blks = realloc(blks, cap * sizeof(Blk)); }
        blks[nb++] = (Blk){v[0],v[1],v[2],v[3],v[4],v[5],v[6],v[7],v[8],v[9],v[10]};
    }
    fclose(f);
    int total = nb * rep;
    int *seq = malloc(total * sizeof(int));
    for (int i = 0; i < total; i++) seq[i] = i % nb;
    int warm = 60;
    const char *pnames[3] = {"LRU", "RAND", "QLRU"};
    for (int pol = 0; pol < 3; pol++) {
        for (int sh = 0; sh < (pol == 1 ? 3 : 1); sh++) {
            double dr, cls[8]; int mb, ml;
            run_one(blks, nb, seq, total, pol, sh, warm, &dr, cls, &mb, &ml);
            printf("%-4s shuf=%d scratch_DRAM=%7.0f (syms=%.0f q=%.0f flat=%.0f edge=%.0f tape=%.0f dict=%.0f out=%.0f strip=%.0f) bufs=%d maxlive=%d\n",
                   pnames[pol], sh, dr, cls[0], cls[1], cls[2], cls[3], cls[4], cls[5], cls[6], cls[7], mb, ml); fflush(stdout);
        }
    }
    free(seq); free(blks);
    return 0;
}

/*
 * Calibrated 10-worker i9-10900K inclusive L3 cache simulator for active
 * scratch-materialization arms on real Wikidata x4 block geometry (from census.tsv).
 *
 * Models:
 *   - 10 cores, 32 KiB 8-way L1d, 256 KiB 8-way L2, 20 MiB 16-way inclusive L3 (64 B lines)
 *   - Pool::take scheduling: window 40, LIFO Buffer reuse, short blocks occupy a Buffer slot
 *   - Exact per-block line counts from census.tsv (all 431 blocks x4 = 1,724 blocks, or distinct)
 *   - Replacement policies: POL=0 LRU, POL=1 Random, POL=2 QLRU (Skylake-style)
 *   - Orders: SHUF=0 file order, SHUF=1/2 seeded Fisher-Yates shuffles
 *   - Modes:
 *       ship          baseline (u16 512B tape, slots16 dict, separate queues/tape, strips copy)
 *       tag128_256    M1: tag128 byte tape, 256B pages (fill kept)
 *       tag128_512    M1: tag128 byte tape, 512B pages (fill kept)
 *       d1d2          M2+M3: elide 0..256 + inline8 dict (u16 tape kept)
 *       tag128_d2     M1+M2+M3: tag128-biased 256B + D1+D2
 *       m5            M5: eliminate r.strips -> edges[..3*ns] duplicate copy
 *       tag128_d2_m5  M1+M2+M3+M5
 *       frame_pool    2 KiB shared LIFO frame pool for queues + u16 tape (reference baseline!)
 *       fp_tag128_d2  2 KiB shared frame pool + tag128-biased + D1+D2 (overlap test!)
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAXW 16
#define MAXB 4096
#define SHARED_TAG 63ULL

static int POL = 0;
static uint64_t rng_s = 0x9e3779b97f4a7c15ULL;
static inline uint64_t xrng(void) {
    uint64_t x = rng_s;
    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
    return rng_s = x;
}
static inline uint64_t mix64(uint64_t x) {
    x ^= x >> 31; x *= 0x9e3779b97f4a7c15ULL; return x ^ (x >> 29);
}

typedef struct { int l3, sets, ways; uint64_t *tag; uint32_t *age; uint8_t *d; uint32_t clk; } Cache;

static Cache mk_cache(size_t bytes, int ways, int l3) {
    Cache c = { l3, (int)(bytes / 64 / ways), ways, NULL, NULL, NULL, 0 };
    size_t n = (size_t)c.sets * ways;
    c.tag = calloc(n, 8);
    c.age = calloc(n, 4);
    c.d = calloc(n, 1);
    return c;
}
static void free_cache(Cache *c) { free(c->tag); free(c->age); free(c->d); }

static void norm_qlru(Cache *c, int s) {
    uint32_t m = 0;
    for (int i = s; i < s + c->ways; i++) if (c->tag[i] && c->age[i] > m) m = c->age[i];
    if (m < 3) for (int i = s; i < s + c->ways; i++) c->age[i] += 3 - m;
}
static inline int set_idx(Cache *c, uint64_t l) {
    return (int)(mix64(l) % (uint64_t)c->sets) * c->ways;
}
static inline int find_line(Cache *c, uint64_t l) {
    int s = set_idx(c, l);
    for (int i = s; i < s + c->ways; i++) if (c->tag[i] == l + 1) return i;
    return -1;
}
static int drop_line(Cache *c, uint64_t l) {
    int i = find_line(c, l);
    if (i < 0) return 0;
    int d = c->d[i];
    c->tag[i] = 0; c->d[i] = 0;
    return 1 + d;
}
static void ins_line(Cache *c, uint64_t l, int d, uint64_t *vl, int *vd) {
    int s = set_idx(c, l), v = s;
    if (c->l3 && POL == 2) {
        v = -1;
        for (int i = s; i < s + c->ways && v < 0; i++) if (!c->tag[i]) v = i;
        for (int i = s; i < s + c->ways && v < 0; i++) if (c->age[i] >= 3) v = i;
        if (v < 0) v = s;
        *vl = c->tag[v]; *vd = c->d[v];
        c->tag[v] = l + 1; c->d[v] = (uint8_t)d; c->age[v] = 1;
        norm_qlru(c, s);
        return;
    }
    for (int i = s; i < s + c->ways; i++) {
        if (!c->tag[i]) { v = i; break; }
        if ((int32_t)(c->age[i] - c->age[v]) < 0) v = i;
    }
    if (c->l3 && POL == 1 && c->tag[v]) {
        int m = s;
        for (int i = s; i < s + c->ways; i++) if ((int32_t)(c->age[i] - c->age[m]) > 0) m = i;
        do { v = s + (int)(xrng() % (uint64_t)c->ways); } while (v == m);
    }
    *vl = c->tag[v]; *vd = c->d[v];
    c->tag[v] = l + 1; c->d[v] = (uint8_t)d; c->age[v] = ++c->clk;
}

static Cache L1[MAXW], L2[MAXW], L3;
static int NW = 10;
static uint64_t dram_r = 0, dram_w = 0, l3_hits = 0, l2_hits = 0;
static uint64_t r_tape = 0, r_dict = 0, r_links = 0, r_own = 0, r_out = 0;

enum { C_OWN = 0, C_LINKS = 1, C_TAPE = 2, C_DICT = 3, C_OUT = 4 };
static uint64_t *r_cls[5] = { &r_own, &r_links, &r_tape, &r_dict, &r_out };

static void l3_insert(uint64_t l) {
    uint64_t v; int vd;
    ins_line(&L3, l, 0, &v, &vd);
    if (v) {
        uint64_t raw = v - 1;
        int owner = (int)(raw >> 58);
        if (owner == (int)SHARED_TAG) {
            for (int w = 0; w < NW; w++) {
                vd |= drop_line(&L1[w], raw) == 2;
                vd |= drop_line(&L2[w], raw) == 2;
            }
        } else if (owner < NW) {
            vd |= drop_line(&L1[owner], raw) == 2;
            vd |= drop_line(&L2[owner], raw) == 2;
        }
        if (vd) dram_w++;
    }
}
static void wb_down(int w, int from_lv, uint64_t l) {
    int i;
    if (from_lv < 2 && (i = find_line(&L2[w], l)) >= 0) { L2[w].d[i] = 1; return; }
    if ((i = find_line(&L3, l)) >= 0) L3.d[i] = 1;
    else dram_w++;
}
/* cls: 0 own, 1 links, 2 tape, 3 dict, 4 out; claim=1 means rep stosb (unread RFO) */
static void access(int w, uint64_t l, int dirty, int cls, int claim, int count_on) {
    uint64_t v; int vd, i;
    if ((i = find_line(&L1[w], l)) >= 0) {
        L1[w].age[i] = ++L1[w].clk;
        L1[w].d[i] |= (uint8_t)dirty;
        return;
    }
    if ((i = find_line(&L2[w], l)) >= 0) {
        L2[w].age[i] = ++L2[w].clk;
        if (count_on) l2_hits++;
        ins_line(&L1[w], l, dirty, &v, &vd);
        if (v && vd) wb_down(w, 1, v - 1);
        return;
    }
    if ((i = find_line(&L3, l)) >= 0) {
        if (POL == 2) { L3.age[i] = L3.age[i] >= 2 ? 1 : 0; norm_qlru(&L3, i - i % L3.ways); }
        else L3.age[i] = ++L3.clk;
        if (count_on) l3_hits++;
    } else {
        if (count_on) {
            if (!claim) { dram_r++; *r_cls[cls] += 1; }
        }
        l3_insert(l);
    }
    ins_line(&L2[w], l, 0, &v, &vd);
    if (v && vd) wb_down(w, 2, v - 1);
    ins_line(&L1[w], l, dirty, &v, &vd);
    if (v && vd) wb_down(w, 1, v - 1);
}

typedef struct {
    int prog;
    int out_lines, m_lines, ns_lines, nodes_lines;
    int q_lines, flat_lines, strips_lines, lit_lines;
    int tape_u16_lines, tape_t128_256_lines, tape_t128_512_lines;
    int dict_d0_lines, dict_d1_lines, dict_d2_lines;
    int seg_lines;
    double plan_ms, fin_ms;
} Blk;

static Blk blks[MAXB];
static int nblks = 0;

static void load_tsv(const char *path) {
    FILE *f = fopen(path, "r");
    if (!f) { perror(path); exit(1); }
    char line[4096];
    if (!fgets(line, sizeof line, f)) exit(1);
    while (fgets(line, sizeof line, f)) {
        char *cols[100]; int nc = 0;
        char *p = line;
        while (p && nc < 100) {
            cols[nc++] = p;
            char *t = strchr(p, '\t');
            if (t) { *t = 0; p = t + 1; } else break;
        }
        if (nc < 86 || strcmp(cols[0], "wikidata") != 0) continue;
        Blk *b = &blks[nblks++];
        memset(b, 0, sizeof *b);
        b->prog = (strcmp(cols[1], "prog") == 0);
        int out_len = atoi(cols[3]);
        int m = atoi(cols[4]);
        int ns = atoi(cols[5]);
        int num_pages = atoi(cols[8]);
        int vocab = atoi(cols[26]);
        int long_len = atoi(cols[29]);
        int gt8_bytes = atoi(cols[41]);
        int nodes_used = atoi(cols[51]);
        int flat_stop = atoi(cols[53]);
        int rle_tape_off = atoi(cols[56]);
        int strips_len = atoi(cols[58]);
        int lit_cap = atoi(cols[67]);
        int one_cap = atoi(cols[68]);
        int tape_tag128 = atoi(cols[81]);
        b->out_lines = (out_len + 63) / 64;
        if (b->out_lines < 1) b->out_lines = 1;
        if (b->prog) {
            b->m_lines = (m * 4 + 63) / 64;
            b->ns_lines = (ns * 4 + 63) / 64;
            b->nodes_lines = (nodes_used * 16 + 63) / 64;
            b->q_lines = (rle_tape_off + 63) / 64;
            b->flat_lines = (flat_stop + 63) / 64;
            b->strips_lines = (strips_len * 4 + 63) / 64;
            b->lit_lines = ((lit_cap + one_cap) * 8 + 63) / 64;
            b->tape_u16_lines = num_pages * 8; /* 512 B = 8 lines */
            b->tape_t128_256_lines = (tape_tag128 + 96 * 128 + 63) / 64;
            b->tape_t128_512_lines = (tape_tag128 + 96 * 256 + 63) / 64;
            b->dict_d0_lines = (vocab * 17 + long_len + 63) / 64;
            b->dict_d1_lines = ((vocab - 256) * 17 + long_len + 63) / 64;
            b->dict_d2_lines = ((vocab - 256) * 9 + long_len + gt8_bytes + 63) / 64;
            b->seg_lines = 16; /* segments + next_page */
            b->plan_ms = 0.72 * (m / 114000.0);
            if (b->plan_ms < 0.35) b->plan_ms = 0.35;
            b->fin_ms = 0.55 * (out_len / 900000.0);
            if (b->fin_ms < 0.15) b->fin_ms = 0.15;
        } else {
            b->plan_ms = 0.005;
            b->fin_ms = 0.003;
        }
    }
    fclose(f);
}

/* Address space partitioning (high bits [63:58] = owner core for private lines, SHARED_TAG for shared) */
static inline uint64_t addr_priv(int w, uint64_t region, uint64_t off) {
    return ((uint64_t)w << 58) | (region << 32) | off;
}
static inline uint64_t addr_buf(uint64_t kind, uint64_t buf_id, uint64_t off) {
    return (SHARED_TAG << 58) | (kind << 32) | (buf_id << 20) | off;
}
static inline uint64_t addr_frame(uint64_t frame_id, uint64_t line_in_frame) {
    return (SHARED_TAG << 58) | (9ULL << 32) | (frame_id << 5) | line_in_frame;
}

typedef struct { int job, buf; double t_end; int is_fin; uint64_t out_base; int frames[1024]; int nf; int qframes[512]; int nq; } Slot;

static int frame_pool[65536];
static int nfp = 0, fp_made = 0;
static int fp_get(void) { return nfp > 0 ? frame_pool[--nfp] : fp_made++; }
static void fp_put(int id) { if (nfp < 65536) frame_pool[nfp++] = id; }

int main(int ac, char **av) {
    if (ac < 3) { fprintf(stderr, "usage: sim_l3_cal CENSUS.tsv MODE [POL] [SHUF]\n"); return 1; }
    load_tsv(av[1]);
    const char *mode = av[2];
    POL = ac > 3 ? atoi(av[3]) : 0;
    int shuf = ac > 4 ? atoi(av[4]) : 0;
    int use_t128 = (strstr(mode, "tag128") != NULL);
    int use_512 = (strstr(mode, "512") != NULL);
    int use_d1d2 = (strstr(mode, "d2") != NULL || strstr(mode, "d1d2") != NULL);
    int use_m5 = (strstr(mode, "m5") != NULL);
    int use_fp = (strcmp(mode, "frame_pool") == 0 || strncmp(mode, "fp_", 3) == 0);
    int no_fill = (strstr(mode, "nofill") != NULL);

    int total = nblks * 4; /* x4 = 1,724 blocks */
    int *seq = malloc(sizeof(int) * total);
    for (int i = 0; i < total; i++) seq[i] = i % nblks;
    if (shuf) {
        rng_s = 0x123456789abcdefULL * (uint64_t)shuf;
        for (int i = total - 1; i > 0; i--) {
            int j = (int)(xrng() % (uint64_t)(i + 1));
            int t = seq[i]; seq[i] = seq[j]; seq[j] = t;
        }
    }

    for (int w = 0; w < NW; w++) {
        L1[w] = mk_cache(32 * 1024, 8, 0);
        L2[w] = mk_cache(256 * 1024, 8, 0);
    }
    L3 = mk_cache(20 * 1024 * 1024, 16, 1);

    /* Pool state */
    int win = 40;
    int next_j = 0, front_j = 0;
    int free_buf[256], nfree = 0, nbuf_made = 0;
    static int pend_buf[2048]; static uint64_t pend_out[2048]; static int pend_f[2048][1024]; static int pend_nf[2048];
    static uint8_t pend_ready[2048]; memset(pend_ready, 0, sizeof pend_ready);
    uint64_t out_cursor = 0;
    Slot wk[MAXW];
    for (int w = 0; w < NW; w++) { wk[w].job = -1; wk[w].t_end = 0.0; wk[w].is_fin = 0; wk[w].nf = 0; wk[w].nq = 0; }
    int live_bufs = 0, max_live_bufs = 0;
    double sum_live_bufs = 0; int cnt_live = 0;
    int prog_cnt = 0;
    int max_fp_live = 0, fp_live = 0;

    int warm_end = total / 4; /* measure last 3x (1,293 blocks) */
    uint64_t tape_lines_tot = 0, dict_lines_tot = 0;

    /* Run event-driven simulation */
    while (front_j < total || next_j < total) {
        /* pick earliest idle/finished worker */
        int bw = 0; double bt = wk[0].t_end;
        for (int w = 1; w < NW; w++) if (wk[w].t_end < bt) { bt = wk[w].t_end; bw = w; }
        /* complete previous job on bw */
        if (wk[bw].job >= 0) {
            int j = wk[bw].job;
            if (!wk[bw].is_fin) {
                pend_buf[j] = wk[bw].buf;
                pend_ready[j] = 1;
                pend_nf[j] = wk[bw].nf;
                if (use_fp) memcpy(pend_f[j], wk[bw].frames, sizeof(int) * (size_t)wk[bw].nf);
            } else {
                free_buf[nfree++] = wk[bw].buf;
                live_bufs--;
                if (use_fp) {
                    for (int k = 0; k < wk[bw].nf; k++) fp_put(wk[bw].frames[k]);
                    fp_live -= wk[bw].nf;
                }
            }
            wk[bw].job = -1;
        }
        /* assign new job: ready finish has precedence */
        int count_on = (front_j >= warm_end);
        if (front_j < total && pend_ready[front_j]) {
            int j = front_j++;
            Blk *b = &blks[seq[j]];
            int buf = pend_buf[j];
            uint64_t ob = pend_out[j];
            if (b->prog) {
                int tl = use_t128 ? (use_512 ? b->tape_t128_512_lines : b->tape_t128_256_lines) : b->tape_u16_lines;
                int dl = use_d1d2 ? b->dict_d2_lines : b->dict_d0_lines;
                /* Finish reads tape, reads dict, writes output (fresh 4K page cleared unread!), reads output for CRC */
                if (use_fp) {
                    int nf = pend_nf[j];
                    for (int f = 0; f < nf; f++) {
                        int fid = pend_f[j][f];
                        for (int q = 0; q < 32; q++) access(bw, addr_frame((uint64_t)fid, (uint64_t)q), 0, C_TAPE, 0, count_on);
                    }
                    memcpy(wk[bw].frames, pend_f[j], sizeof(int) * (size_t)nf);
                    wk[bw].nf = nf;
                } else {
                    for (int i = 0; i < tl; i++) access(bw, addr_buf(1, (uint64_t)buf, (uint64_t)i), 0, C_TAPE, 0, count_on);
                }
                for (int i = 0; i < dl; i++) access(bw, addr_buf(2, (uint64_t)buf, (uint64_t)i), 0, C_DICT, 0, count_on);
                for (int i = 0; i < b->seg_lines; i++) access(bw, addr_buf(3, (uint64_t)buf, (uint64_t)i), 0, C_TAPE, 0, count_on);
                for (int i = 0; i < b->out_lines; i++) {
                    /* kernel clears 4K page once (first line in 4K page claims all 64 lines unread) */
                    if ((i & 63) == 0) {
                        for (int k = 0; k < 64 && i + k < b->out_lines; k++)
                            access(bw, (SHARED_TAG << 58) | (5ULL << 32) | (ob + (uint64_t)(i + k)), 1, C_OUT, 1, count_on);
                    }
                    access(bw, (SHARED_TAG << 58) | (5ULL << 32) | (ob + (uint64_t)i), 1, C_OUT, 0, count_on);
                    if ((i & 511) == 511) { /* 32 KiB CRC readback */
                        for (int k = i - 511; k <= i; k++)
                            access(bw, (SHARED_TAG << 58) | (5ULL << 32) | (ob + (uint64_t)k), 0, C_OUT, 0, count_on);
                    }
                }
            } else {
                for (int i = 0; i < b->out_lines; i++)
                    access(bw, (SHARED_TAG << 58) | (5ULL << 32) | (ob + (uint64_t)i), 1, C_OUT, (i & 63) == 0, count_on);
            }
            wk[bw].job = j; wk[bw].buf = buf; wk[bw].is_fin = 1;
            wk[bw].t_end = bt + b->fin_ms;
            if (!use_fp) wk[bw].nf = 0;
        } else if (next_j < total && next_j - front_j < win) {
            int j = next_j++;
            Blk *b = &blks[seq[j]];
            int buf = nfree > 0 ? free_buf[--nfree] : nbuf_made++;
            pend_out[j] = out_cursor; out_cursor += (uint64_t)b->out_lines + 1;
            live_bufs++;
            if (count_on) {
                sum_live_bufs += live_bufs; cnt_live++;
                if (live_bufs > max_live_bufs) max_live_bufs = live_bufs;
            }
            wk[bw].nf = 0;
            if (b->prog) {
                if (count_on) prog_cnt++;
                int tl = use_t128 ? (use_512 ? b->tape_t128_512_lines : b->tape_t128_256_lines) : b->tape_u16_lines;
                int dl = use_d1d2 ? b->dict_d2_lines : b->dict_d0_lines;
                if (count_on) { tape_lines_tot += (uint64_t)tl; dict_lines_tot += (uint64_t)dl; }
                /* 1. Front ranks: lit+one, queues (write), strips (write) */
                for (int i = 0; i < b->lit_lines; i++) access(bw, addr_priv(bw, 1, (uint64_t)i), 1, C_OWN, 0, count_on);
                int qf = (b->q_lines + 31) / 32;
                if (use_fp) {
                    for (int f = 0; f < qf; f++) {
                        int fid = fp_get(); wk[bw].qframes[f] = fid;
                        for (int q = 0; q < 32; q++) access(bw, addr_frame((uint64_t)fid, (uint64_t)q), 1, C_OWN, 0, count_on);
                    }
                    fp_live += qf; if (fp_live > max_fp_live) max_fp_live = fp_live;
                } else {
                    for (int i = 0; i < b->q_lines; i++) access(bw, addr_priv(bw, 2, (uint64_t)i), 1, C_OWN, 0, count_on);
                }
                for (int i = 0; i < b->strips_lines; i++) access(bw, addr_priv(bw, 3, (uint64_t)i), 1, C_OWN, 0, count_on);
                /* 2. M5: copy strips into edges[..3*ns] unless disabled */
                if (!use_m5) {
                    for (int i = 0; i < b->strips_lines; i++) access(bw, addr_priv(bw, 3, (uint64_t)i), 0, C_OWN, 0, count_on);
                    for (int i = 0; i < b->strips_lines; i++) access(bw, addr_priv(bw, 4, (uint64_t)i), 1, C_LINKS, 0, count_on);
                }
                /* 3. Nodes + FlatSlice + dict build */
                for (int i = 0; i < b->nodes_lines; i++) access(bw, addr_priv(bw, 4, (uint64_t)(b->strips_lines + i)), 1, C_LINKS, 0, count_on);
                for (int i = 0; i < b->flat_lines; i++) access(bw, addr_priv(bw, 5, (uint64_t)i), 1, C_OWN, 0, count_on);
                for (int i = 0; i < dl; i++) access(bw, addr_buf(2, (uint64_t)buf, (uint64_t)i), 1, C_DICT, 0, count_on);
                /* 4. Wire: read queues, write links */
                if (use_fp) {
                    for (int f = 0; f < qf; f++) {
                        int fid = wk[bw].qframes[f];
                        for (int q = 0; q < 32; q++) access(bw, addr_frame((uint64_t)fid, (uint64_t)q), 0, C_OWN, 0, count_on);
                    }
                    /* Return queue frames immediately to pool BEFORE tape allocation! */
                    for (int f = 0; f < qf; f++) fp_put(wk[bw].qframes[f]);
                    fp_live -= qf;
                } else {
                    for (int i = 0; i < b->q_lines; i++) access(bw, addr_priv(bw, 2, (uint64_t)i), 0, C_OWN, 0, count_on);
                }
                for (int i = 0; i < b->m_lines; i++) access(bw, addr_priv(bw, 4, (uint64_t)i), 1, C_LINKS, 0, count_on);
                /* 5. Chase: scattered reads over links (~m_lines), writes tape */
                for (int i = 0; i < b->m_lines; i++) {
                    uint64_t rline = mix64((uint64_t)i ^ (uint64_t)j) % (uint64_t)(b->m_lines ? b->m_lines : 1);
                    access(bw, addr_priv(bw, 4, rline), 0, C_LINKS, 0, count_on);
                }
                if (use_fp) {
                    int tf = (tl + 31) / 32;
                    for (int f = 0; f < tf; f++) {
                        int fid = fp_get(); wk[bw].frames[f] = fid;
                        for (int q = 0; q < 32; q++) access(bw, addr_frame((uint64_t)fid, (uint64_t)q), 1, C_TAPE, 0, count_on);
                    }
                    wk[bw].nf = tf;
                    fp_live += tf; if (fp_live > max_fp_live) max_fp_live = fp_live;
                } else {
                    /* First touch on tape buffer: rep stosb claims lines unread unless no_fill */
                    int claim_tape = !no_fill;
                    for (int i = 0; i < tl; i++) access(bw, addr_buf(1, (uint64_t)buf, (uint64_t)i), 1, C_TAPE, claim_tape, count_on);
                }
                for (int i = 0; i < b->seg_lines; i++) access(bw, addr_buf(3, (uint64_t)buf, (uint64_t)i), 1, C_TAPE, 0, count_on);
            }
            wk[bw].job = j; wk[bw].buf = buf; wk[bw].is_fin = 0;
            wk[bw].t_end = bt + b->plan_ms;
        } else {
            /* wait for next running worker */
            double nt = 1e30;
            for (int w = 0; w < NW; w++) if (wk[w].job >= 0 && wk[w].t_end < nt) nt = wk[w].t_end;
            if (nt > 1e29) break;
            wk[bw].t_end = nt;
        }
    }

    double inv = prog_cnt ? 1.0 / prog_cnt : 1.0;
    printf("%-14s POL=%d SHUF=%d  prog=%d  DRAM_R=%7.0f/blk (tape %5.0f dict %4.0f links %5.0f own %5.0f out %4.0f)  "
           "DRAM_W=%7.0f/blk  live_bufs=%.1f (max %d)  tape_sz=%.0f  dict_sz=%.0f  fp_max=%d\n",
           mode, POL, shuf, prog_cnt,
           dram_r * inv, r_tape * inv, r_dict * inv, r_links * inv, r_own * inv, r_out * inv,
           dram_w * inv, sum_live_bufs / (cnt_live ? cnt_live : 1), max_live_bufs,
           tape_lines_tot * inv, dict_lines_tot * inv, max_fp_live);
    for (int w = 0; w < NW; w++) { free_cache(&L1[w]); free_cache(&L2[w]); }
    free_cache(&L3);
    free(seq);
    return 0;
}

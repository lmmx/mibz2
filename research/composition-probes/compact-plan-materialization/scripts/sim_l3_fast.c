/*
 * Fast exact 10-worker i9-10900K 20 MiB 16-way inclusive-L3 simulator.
 * Since L3 is inclusive of L1/L2, DRAM reads/writes depend solely on L3 residency
 * and dirty bits (plus rep stosb claim flags calibrated to PR #4114 / A2).
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAXW 16
#define MAXB 4096
#define L3_SETS 20480
#define L3_WAYS 16

static int POL = 0; /* 0=LRU, 1=Random (non-MRU), 2=QLRU */
static uint64_t rng_s = 0x9e3779b97f4a7c15ULL;
static inline uint64_t xrng(void) {
    uint64_t x = rng_s;
    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
    return rng_s = x;
}
static inline uint64_t mix64(uint64_t x) {
    x ^= x >> 31; x *= 0x9e3779b97f4a7c15ULL; return x ^ (x >> 29);
}

static uint64_t l3_tag[L3_SETS * L3_WAYS];
static uint32_t l3_age[L3_SETS * L3_WAYS];
static uint8_t  l3_dir[L3_SETS * L3_WAYS];
static uint32_t l3_clk = 1;

static uint64_t dram_r = 0, dram_w = 0, l3_hits = 0;
enum { C_OWN = 0, C_LINKS = 1, C_TAPE = 2, C_DICT = 3, C_OUT = 4 };
static uint64_t r_cls[5], w_cls[5];
static uint64_t tot_cls[5];

static inline void access_l3(uint64_t l, int dirty, int cls, int claim, int count_on) {
    uint64_t h = mix64(l);
    int s = (int)(((uint64_t)(uint32_t)h * (uint64_t)L3_SETS) >> 32) * L3_WAYS;
    uint64_t want = l + 1;
    if (count_on) tot_cls[cls]++;
    for (int i = s; i < s + L3_WAYS; i++) {
        if (l3_tag[i] == want) {
            if (dirty) l3_dir[i] = 1;
            if (POL == 2) {
                l3_age[i] = l3_age[i] >= 2 ? 1 : 0;
                uint32_t mx = 0;
                for (int j = s; j < s + L3_WAYS; j++) if (l3_tag[j] && l3_age[j] > mx) mx = l3_age[j];
                if (mx < 3) for (int j = s; j < s + L3_WAYS; j++) l3_age[j] += 3 - mx;
            } else {
                l3_age[i] = ++l3_clk;
            }
            if (count_on) l3_hits++;
            return;
        }
    }
    /* L3 miss */
    if (count_on && !claim) { dram_r++; r_cls[cls]++; }
    int v = -1;
    if (POL == 2) {
        for (int i = s; i < s + L3_WAYS; i++) if (!l3_tag[i]) { v = i; break; }
        if (v < 0) for (int i = s; i < s + L3_WAYS; i++) if (l3_age[i] >= 3) { v = i; break; }
        if (v < 0) v = s;
    } else {
        v = s;
        for (int i = s; i < s + L3_WAYS; i++) {
            if (!l3_tag[i]) { v = i; break; }
            if ((int32_t)(l3_age[i] - l3_age[v]) < 0) v = i;
        }
        if (POL == 1 && l3_tag[v]) {
            int mr = s;
            for (int i = s; i < s + L3_WAYS; i++) if ((int32_t)(l3_age[i] - l3_age[mr]) > 0) mr = i;
            do { v = s + (int)(xrng() % L3_WAYS); } while (v == mr);
        }
    }
    if (l3_tag[v] && l3_dir[v] && count_on) {
        dram_w++;
        int vc = (int)((l3_tag[v] - 1) >> 54) & 7;
        if (vc < 5) w_cls[vc]++;
    }
    l3_tag[v] = want;
    l3_dir[v] = (uint8_t)dirty;
    if (POL == 2) {
        l3_age[v] = 1;
        uint32_t mx = 0;
        for (int j = s; j < s + L3_WAYS; j++) if (l3_tag[j] && l3_age[j] > mx) mx = l3_age[j];
        if (mx < 3) for (int j = s; j < s + L3_WAYS; j++) l3_age[j] += 3 - mx;
    } else {
        l3_age[v] = ++l3_clk;
    }
}

typedef struct {
    int prog;
    int out_lines, m_lines, nodes_lines;
    int q_lines, flat_lines, strips_lines, lit_lines;
    int tape_u16_lines, tape_t128_256_lines, tape_t128_512_lines, tape_m8_256_lines;
    int dict_d0_lines, dict_d1_lines, dict_d2_lines;
    int seg_lines;
    double plan_ms, fin_ms;
} Blk;

static Blk blks[MAXB];
static int nblks = 0;

static void load_tsv(const char *path, const char *corpus) {
    FILE *f = fopen(path, "r");
    if (!f) { perror(path); exit(1); }
    char line[4096];
    if (!fgets(line, sizeof line, f)) exit(1);
    while (fgets(line, sizeof line, f)) {
        char *cols[100]; int nc = 0; char *p = line;
        while (p && nc < 100) {
            cols[nc++] = p;
            char *t = strchr(p, '\t');
            if (t) { *t = 0; p = t + 1; } else break;
        }
        if (nc < 86 || strcmp(cols[0], corpus) != 0) continue;
        Blk *b = &blks[nblks++];
        memset(b, 0, sizeof *b);
        b->prog = (strcmp(cols[1], "prog") == 0);
        int out_len = atoi(cols[3]);
        int m = atoi(cols[4]);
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
        int tape_mask8 = atoi(cols[80]);
        int tape_tag128 = atoi(cols[81]);
        b->out_lines = (out_len + 63) / 64;
        if (b->out_lines < 1) b->out_lines = 1;
        if (b->prog) {
            b->m_lines = (m * 4 + 63) / 64;
            b->nodes_lines = (nodes_used * 16 + 63) / 64;
            b->q_lines = (rle_tape_off + 63) / 64;
            b->flat_lines = (flat_stop + 63) / 64;
            b->strips_lines = (strips_len * 4 + 63) / 64;
            b->lit_lines = ((lit_cap + one_cap) * 8 + 63) / 64;
            b->tape_u16_lines = num_pages * 8;
            b->tape_t128_256_lines = (tape_tag128 + 96 * 128 + 63) / 64;
            b->tape_t128_512_lines = (tape_tag128 + 96 * 256 + 63) / 64;
            b->tape_m8_256_lines = (tape_mask8 + 96 * 128 + 63) / 64;
            b->dict_d0_lines = (vocab * 17 + long_len + 63) / 64;
            b->dict_d1_lines = ((vocab - 256) * 17 + long_len + 63) / 64;
            b->dict_d2_lines = ((vocab - 256) * 9 + long_len + gt8_bytes + 63) / 64;
            b->seg_lines = 16;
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

static inline uint64_t a_priv(int w, int cls, uint64_t reg, uint64_t off) {
    return ((uint64_t)cls << 54) | ((uint64_t)w << 46) | (reg << 34) | off;
}
static inline uint64_t a_buf(int cls, uint64_t kind, uint64_t buf_id, uint64_t off) {
    return ((uint64_t)cls << 54) | (15ULL << 46) | (kind << 36) | (buf_id << 20) | off;
}
static inline uint64_t a_frame(int cls, uint64_t fid, uint64_t line) {
    return ((uint64_t)cls << 54) | (14ULL << 46) | (fid << 5) | line;
}
static inline uint64_t a_out(uint64_t off) {
    return ((uint64_t)C_OUT << 54) | (13ULL << 46) | off;
}

typedef struct { int job, buf; double t_end; int is_fin; int nf; int frames[1024]; } Slot;
static int pend_buf[2048];
static uint64_t pend_out[2048];
static int pend_f[2048][1024];
static int pend_nf[2048];
static uint8_t pend_ready[2048];
static int frame_pool[65536];
static int nfp = 0, fp_made = 0;
static inline int fp_get(void) { return nfp > 0 ? frame_pool[--nfp] : fp_made++; }
static inline void fp_put(int id) { if (nfp < 65536) frame_pool[nfp++] = id; }

int main(int ac, char **av) {
    if (ac < 3) { fprintf(stderr, "usage: sim_l3_fast CENSUS.tsv MODE [POL] [SHUF] [CORPUS]\n"); return 1; }
    const char *corpus = ac > 5 ? av[5] : "wikidata";
    load_tsv(av[1], corpus);
    const char *mode = av[2];
    POL = ac > 3 ? atoi(av[3]) : 0;
    int shuf = ac > 4 ? atoi(av[4]) : 0;
    int NW = 10, win = 40;
    int use_t128 = (strstr(mode, "tag128") != NULL);
    int use_m8 = (strstr(mode, "mask8") != NULL);
    int use_512 = (strstr(mode, "512") != NULL);
    int use_d2 = (strstr(mode, "d2") != NULL || strstr(mode, "d1d2") != NULL);
    int use_d1 = (!use_d2 && strstr(mode, "d1") != NULL);
    int use_m5 = (strstr(mode, "m5") != NULL);
    int use_fp = (strncmp(mode, "fp", 2) == 0 || strcmp(mode, "frame_pool") == 0);
    int no_fill = (strstr(mode, "nofill") != NULL);

    int rep = (strcmp(corpus, "wikidata") == 0) ? 4 : 4;
    if (nblks * rep > 2048) rep = 2048 / nblks;
    int total = nblks * rep;
    int *seq = malloc(sizeof(int) * (size_t)total);
    for (int i = 0; i < total; i++) seq[i] = i % nblks;
    if (shuf) {
        rng_s = 0x123456789abcdefULL * (uint64_t)shuf;
        for (int i = total - 1; i > 0; i--) {
            int j = (int)(xrng() % (uint64_t)(i + 1));
            int t = seq[i]; seq[i] = seq[j]; seq[j] = t;
        }
    }
    int warm_end = total / 4;
    memset(l3_tag, 0, sizeof l3_tag);
    memset(l3_age, 0, sizeof l3_age);
    memset(l3_dir, 0, sizeof l3_dir);
    memset(pend_ready, 0, sizeof pend_ready);
    memset(r_cls, 0, sizeof r_cls);
    memset(w_cls, 0, sizeof w_cls);
    memset(tot_cls, 0, sizeof tot_cls);

    int next_j = 0, front_j = 0;
    int free_buf[256], nfree = 0, nbuf_made = 0;
    uint64_t out_cursor = 0;
    Slot wk[MAXW];
    int qf_buf[512];
    for (int w = 0; w < NW; w++) { wk[w].job = -1; wk[w].t_end = 0.0; wk[w].is_fin = 0; wk[w].nf = 0; }
    int live_bufs = 0, max_live_bufs = 0; double sum_live = 0; int cnt_live = 0;
    int prog_cnt = 0, fp_live = 0, fp_max = 0;
    uint64_t tape_sz_tot = 0, dict_sz_tot = 0;

    while (front_j < total) {
        int bw = 0; double bt = wk[0].t_end;
        for (int w = 1; w < NW; w++) {
            if (wk[w].t_end < bt || (wk[w].t_end == bt && wk[bw].job < 0 && wk[w].job >= 0)) {
                bt = wk[w].t_end; bw = w;
            }
        }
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
        int count_on = (front_j >= warm_end);
        if (front_j < total && pend_ready[front_j]) {
            int j = front_j++;
            Blk *b = &blks[seq[j]];
            int buf = pend_buf[j];
            uint64_t ob = pend_out[j];
            if (b->prog) {
                int tl = use_t128 ? (use_512 ? b->tape_t128_512_lines : b->tape_t128_256_lines) : (use_m8 ? b->tape_m8_256_lines : b->tape_u16_lines);
                int dl = use_d2 ? b->dict_d2_lines : (use_d1 ? b->dict_d1_lines : b->dict_d0_lines);
                if (use_fp) {
                    int nf = pend_nf[j];
                    for (int f = 0; f < nf; f++) {
                        int fid = pend_f[j][f];
                        for (int q = 0; q < 32; q++) access_l3(a_frame(C_TAPE, (uint64_t)fid, (uint64_t)q), 0, C_TAPE, 0, count_on);
                    }
                    memcpy(wk[bw].frames, pend_f[j], sizeof(int) * (size_t)nf);
                    wk[bw].nf = nf;
                } else {
                    for (int i = 0; i < tl; i++) access_l3(a_buf(C_TAPE, 1, (uint64_t)buf, (uint64_t)i), 0, C_TAPE, 0, count_on);
                }
                for (int i = 0; i < dl; i++) access_l3(a_buf(C_DICT, 2, (uint64_t)buf, (uint64_t)i), 0, C_DICT, 0, count_on);
                for (int i = 0; i < b->seg_lines; i++) access_l3(a_buf(C_TAPE, 3, (uint64_t)buf, (uint64_t)i), 0, C_TAPE, 0, count_on);
                for (int i = 0; i < b->out_lines; i++) {
                    /* Fresh 4K page is cleared unread by kernel (all 64 lines claimed), then CRC reads back. */
                    access_l3(a_out(ob + (uint64_t)i), 1, C_OUT, 1, count_on);
                    if ((i & 511) == 511) {
                        for (int k = i - 511; k <= i; k++) access_l3(a_out(ob + (uint64_t)k), 0, C_OUT, 0, count_on);
                    }
                }
            } else {
                for (int i = 0; i < b->out_lines; i++)
                    access_l3(a_out(ob + (uint64_t)i), 1, C_OUT, 1, count_on);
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
            if (count_on) { sum_live += live_bufs; cnt_live++; if (live_bufs > max_live_bufs) max_live_bufs = live_bufs; }
            wk[bw].nf = 0;
            if (b->prog) {
                if (count_on) prog_cnt++;
                int tl = use_t128 ? (use_512 ? b->tape_t128_512_lines : b->tape_t128_256_lines) : (use_m8 ? b->tape_m8_256_lines : b->tape_u16_lines);
                int dl = use_d2 ? b->dict_d2_lines : (use_d1 ? b->dict_d1_lines : b->dict_d0_lines);
                if (count_on) { tape_sz_tot += (uint64_t)tl; dict_sz_tot += (uint64_t)dl; }
                for (int i = 0; i < b->lit_lines; i++) access_l3(a_priv(bw, C_OWN, 1, (uint64_t)i), 1, C_OWN, 0, count_on);
                int qf = (b->q_lines + 31) / 32;
                if (use_fp) {
                    for (int f = 0; f < qf; f++) {
                        int fid = fp_get(); qf_buf[f] = fid;
                        for (int q = 0; q < 32; q++) access_l3(a_frame(C_OWN, (uint64_t)fid, (uint64_t)q), 1, C_OWN, 0, count_on);
                    }
                    fp_live += qf; if (fp_live > fp_max) fp_max = fp_live;
                } else {
                    for (int i = 0; i < b->q_lines; i++) access_l3(a_priv(bw, C_OWN, 2, (uint64_t)i), 1, C_OWN, 0, count_on);
                }
                for (int i = 0; i < b->strips_lines; i++) access_l3(a_priv(bw, C_OWN, 3, (uint64_t)i), 1, C_OWN, 0, count_on);
                if (!use_m5) {
                    for (int i = 0; i < b->strips_lines; i++) access_l3(a_priv(bw, C_OWN, 3, (uint64_t)i), 0, C_OWN, 0, count_on);
                    for (int i = 0; i < b->strips_lines; i++) access_l3(a_priv(bw, C_LINKS, 4, (uint64_t)i), 1, C_LINKS, 0, count_on);
                }
                for (int i = 0; i < b->nodes_lines; i++) access_l3(a_priv(bw, C_LINKS, 4, (uint64_t)(b->strips_lines + i)), 1, C_LINKS, 0, count_on);
                for (int i = 0; i < b->flat_lines; i++) access_l3(a_priv(bw, C_OWN, 5, (uint64_t)i), 1, C_OWN, 0, count_on);
                for (int i = 0; i < dl; i++) access_l3(a_buf(C_DICT, 2, (uint64_t)buf, (uint64_t)i), 1, C_DICT, 0, count_on);
                if (use_fp) {
                    for (int f = 0; f < qf; f++) {
                        int fid = qf_buf[f];
                        for (int q = 0; q < 32; q++) access_l3(a_frame(C_OWN, (uint64_t)fid, (uint64_t)q), 0, C_OWN, 0, count_on);
                    }
                    for (int f = 0; f < qf; f++) fp_put(qf_buf[f]);
                    fp_live -= qf;
                } else {
                    for (int i = 0; i < b->q_lines; i++) access_l3(a_priv(bw, C_OWN, 2, (uint64_t)i), 0, C_OWN, 0, count_on);
                }
                for (int i = 0; i < b->m_lines; i++) access_l3(a_priv(bw, C_LINKS, 4, (uint64_t)i), 1, C_LINKS, 0, count_on);
                /* Chase: random reads across links + writes to tape (rep stosb claim kept unless nofill) */
                for (int i = 0; i < b->m_lines; i++) {
                    uint64_t rl = mix64((uint64_t)i ^ ((uint64_t)j * 1315423911ULL)) % (uint64_t)(b->m_lines ? b->m_lines : 1);
                    access_l3(a_priv(bw, C_LINKS, 4, rl), 0, C_LINKS, 0, count_on);
                }
                if (use_fp) {
                    int tf = (tl + 31) / 32;
                    for (int f = 0; f < tf; f++) {
                        int fid = fp_get(); wk[bw].frames[f] = fid;
                        for (int q = 0; q < 32; q++) access_l3(a_frame(C_TAPE, (uint64_t)fid, (uint64_t)q), 1, C_TAPE, 0, count_on);
                    }
                    wk[bw].nf = tf;
                    fp_live += tf; if (fp_live > fp_max) fp_max = fp_live;
                } else {
                    /* Separate tape: rep stosb fill claims lines unread on fresh pages / overwritten buffer */
                    int claim = !no_fill;
                    for (int i = 0; i < tl; i++) access_l3(a_buf(C_TAPE, 1, (uint64_t)buf, (uint64_t)i), 1, C_TAPE, claim, count_on);
                }
                for (int i = 0; i < b->seg_lines; i++) access_l3(a_buf(C_TAPE, 3, (uint64_t)buf, (uint64_t)i), 1, C_TAPE, 0, count_on);
            }
            wk[bw].job = j; wk[bw].buf = buf; wk[bw].is_fin = 0;
            wk[bw].t_end = bt + b->plan_ms;
        } else {
            double nt = 1e30;
            for (int w = 0; w < NW; w++) if (wk[w].job >= 0 && wk[w].t_end < nt) nt = wk[w].t_end;
            if (nt > 1e29) break;
            wk[bw].t_end = nt;
        }
    }
    double inv = prog_cnt ? 1.0 / prog_cnt : 1.0;
    printf("%-14s %-8s P=%d S=%d | DRAM_R=%6.0f (tape %4.0f dict %4.0f links %4.0f own %4.0f out %4.0f) | DRAM_W=%6.0f | bufs=%.1f/%d fp=%d | tape=%.0f dict=%.0f\n",
           mode, corpus, POL, shuf,
           dram_r * inv, r_cls[C_TAPE] * inv, r_cls[C_DICT] * inv, r_cls[C_LINKS] * inv, r_cls[C_OWN] * inv, r_cls[C_OUT] * inv,
           dram_w * inv, sum_live / (cnt_live ? cnt_live : 1), max_live_bufs, fp_max,
           tape_sz_tot * inv, dict_sz_tot * inv);
    free(seq);
    return 0;
}

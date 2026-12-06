// Phase evidence for speculative bzip2 Huffman lanes: exact offline census.
//
// Usage: phase_evidence FILE.bz2 [--dmax D] [--starts S] [--every E] [--kmax K]
//
// For every block: parse the header, check every table's Kraft sum, decode the true symbol
// stream (checked against the next 48-bit magic), and accumulate per-table redundancy
// D(P||Q) with Q(s) = 2^-len(s). On every E-th block, S starts at true symbol boundaries
// (deterministic LCG, seed 20261204): decode up to K symbols under each symbol-index
// hypothesis i0+d, d in [-D, D], scoring each decoded symbol under oracle order-0 and order-1
// models (exact block frequencies, +0.5 smoothing) as log2 P(s) + len(s). Reports, at
// checkpoints, how often the true hypothesis d = 0 is strictly the best alive one.
// Registration: registration.md beside this file (frozen before measurement).
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define W 20
#define MAXA 258
#define MAXSEL 18002

static uint8_t *buf;
static uint64_t nbits;

static inline uint32_t peek(uint64_t p, int k) {  // k <= 32, zero past the end
  uint64_t v = 0;
  uint64_t byte = p >> 3;
  for (int i = 0; i < 8; i++) {
    uint64_t q = byte + i;
    v = (v << 8) | (q < (nbits >> 3) ? buf[q] : 0);
  }
  v <<= (p & 7);
  return (uint32_t)(v >> (64 - k));
}
static uint64_t pos;
static uint32_t get(int k) {
  uint32_t v = peek(pos, k);
  pos += k;
  return v;
}
static uint64_t get48(void) {
  uint64_t hi = get(24);
  return (hi << 24) | get(24);
}

typedef struct {
  uint8_t *len;   // 2^W
  uint16_t *sym;  // 2^W
} Lut;

static int build(Lut *t, const int *lens, int alpha, double *kraft) {
  // canonical code, as bzip2 assigns it; returns 0 if over-full
  uint32_t code = 0;
  uint64_t fill = 0;
  memset(t->len, 0, 1u << W);
  for (int ln = 1; ln <= W; ln++) {
    for (int s = 0; s < alpha; s++)
      if (lens[s] == ln) {
        uint64_t lo = (uint64_t)code << (W - ln), hi = (uint64_t)(code + 1) << (W - ln);
        if (hi > (1u << W)) return 0;
        memset(t->len + lo, ln, hi - lo);
        for (uint64_t i = lo; i < hi; i++) t->sym[i] = s;
        fill += hi - lo;
        code++;
      }
    code <<= 1;
  }
  *kraft = (double)fill / (double)(1u << W);
  return 1;
}

static uint64_t lcg = 20261204ull;
static uint32_t rnd(uint32_t n) {
  lcg = lcg * 6364136223846793005ull + 1442695040888963407ull;
  return (uint32_t)((lcg >> 33) % n);
}

#define NCK 9
static const int CK[NCK] = {10, 25, 50, 100, 200, 500, 1000, 2000, 5000};

int main(int argc, char **argv) {
  int dmax = 25, starts = 32, every = 4, kmax = 5000;
  for (int i = 2; i + 1 < argc; i += 2) {
    if (!strcmp(argv[i], "--dmax")) dmax = atoi(argv[i + 1]);
    if (!strcmp(argv[i], "--starts")) starts = atoi(argv[i + 1]);
    if (!strcmp(argv[i], "--every")) every = atoi(argv[i + 1]);
    if (!strcmp(argv[i], "--kmax")) kmax = atoi(argv[i + 1]);
  }
  FILE *f = fopen(argv[1], "rb");
  fseek(f, 0, SEEK_END);
  long sz = ftell(f);
  fseek(f, 0, SEEK_SET);
  buf = malloc(sz + 16);
  if (fread(buf, 1, sz, f) != (size_t)sz) return 1;
  nbits = (uint64_t)sz * 8;
  Lut lut[6];
  for (int t = 0; t < 6; t++) {
    lut[t].len = malloc(1u << W);
    lut[t].sym = malloc(2u << W);
  }
  int lens[6][MAXA];
  int sels[MAXSEL];
  int nh = 2 * dmax + 1;
  // corpus accumulators
  long nblocks = 0, ntables = 0, ncomplete = 0, nsyms = 0;
  double red_bits = 0, len_bits = 0, ent_bits = 0;
  long kraft_bad = 0;
  long unused_tables = 0, used_incomplete = 0;
  double deficit_sum = 0, deficit_max = 0, deficit_min = 1;
  long invalid_kills = 0, weak[2][NCK], differ_steps = 0, same_steps = 0;
  memset(weak, 0, sizeof weak);
  // phase experiment accumulators: [model][checkpoint]
  long ident[2][NCK], evaluated[2][NCK];
  double margin_sum[2][NCK];
  long eob_kills = 0, wrong_hyp_steps = 0, nstarts = 0;
  memset(ident, 0, sizeof ident);
  memset(evaluated, 0, sizeof evaluated);
  memset(margin_sum, 0, sizeof margin_sum);
  // per-start identification-at-k distribution (order 0): first checkpoint from which d=0 is
  // strictly best at every later checkpoint
  long first_ok[2][NCK + 1];
  memset(first_ok, 0, sizeof first_ok);

  uint16_t *syms = malloc(sizeof(uint16_t) * 1000000);
  uint64_t *bpos = malloc(sizeof(uint64_t) * 1000001);
  pos = 0;
  while (pos + 32 <= nbits) {
    if (get(24) != 0x425A68) {
      fprintf(stderr, "no stream header at %lu\n", (unsigned long)pos - 24);
      return 1;
    }
    get(8);
    for (;;) {
      uint64_t magic = get48();
      if (magic == 0x177245385090ull) {
        get(32);
        pos = (pos + 7) / 8 * 8;
        break;
      }
      if (magic != 0x314159265359ull) {
        fprintf(stderr, "bad magic at %lu\n", (unsigned long)pos - 48);
        return 1;
      }
      get(32);
      if (get(1)) return 2;
      get(24);
      uint32_t used = get(16);
      int nin = 0;
      for (int i = 0; i < 16; i++)
        if (used & (0x8000 >> i)) nin += __builtin_popcount(get(16));
      int alpha = nin + 2, eob = alpha - 1;
      int ng = get(3), nsel = get(15);
      int mtf[6] = {0, 1, 2, 3, 4, 5};
      for (int k = 0; k < nsel; k++) {
        int j = 0;
        while (get(1)) j++;
        int v = mtf[j];
        memmove(mtf + 1, mtf, j * sizeof(int));
        mtf[0] = v;
        sels[k] = v;
      }
      for (int t = 0; t < ng; t++) {
        int cur = get(5);
        for (int s = 0; s < alpha; s++) {
          while (get(1)) cur += get(1) ? -1 : 1;
          lens[t][s] = cur;
        }
        double kr;
        if (!build(&lut[t], lens[t], alpha, &kr)) return 3;
        ntables++;
        int usedt = 0;
        for (int k = 0; k < nsel; k++) usedt |= sels[k] == t;
        if (!usedt) unused_tables++;
        else if (kr != 1.0) used_incomplete++;
        if (kr == 1.0) ncomplete++;
        else {
          kraft_bad++;
          deficit_sum += 1.0 - kr;
          if (1.0 - kr > deficit_max) deficit_max = 1.0 - kr;
          if (1.0 - kr < deficit_min) deficit_min = 1.0 - kr;
        }
      }
      // true decode
      long n = 0;
      static long cnt[6][MAXA];
      static float l2p0[6][MAXA];
      memset(cnt, 0, sizeof cnt);
      for (;;) {
        int t = sels[n / 50];
        uint32_t pk = peek(pos, W);
        int l = lut[t].len[pk], s = lut[t].sym[pk];
        bpos[n] = pos;
        syms[n] = s;
        cnt[t][s]++;
        pos += l;
        n++;
        if (s == eob) break;
      }
      bpos[n] = pos;
      uint32_t nm = peek(pos, 24);
      if (nm != 0x314159 && nm != 0x177245) {
        fprintf(stderr, "block %ld: no magic after EOB\n", nblocks);
        return 4;
      }
      nsyms += n;
      // redundancy D(P||Q) per table
      for (int t = 0; t < ng; t++) {
        long N = 0;
        for (int s = 0; s < alpha; s++) N += cnt[t][s];
        for (int s = 0; s < alpha; s++) {
          if (!cnt[t][s]) continue;
          double p = (double)cnt[t][s] / N;
          red_bits += cnt[t][s] * (log2(p) + lens[t][s]);
          len_bits += (double)cnt[t][s] * lens[t][s];
          ent_bits += -cnt[t][s] * log2(p);
        }
        for (int s = 0; s < alpha; s++)
          l2p0[t][s] = (float)(log2((cnt[t][s] + 0.5) / (N + 0.5 * alpha)) + lens[t][s]);
      }
      // order-1 oracle: bigram per table over previous symbol (in decode order)
      static int c1[6][MAXA][MAXA];
      static int c1n[6][MAXA];
      memset(c1, 0, sizeof(int) * 6 * MAXA * MAXA);
      memset(c1n, 0, sizeof c1n);
      for (long i = 1; i < n; i++) {
        int t = sels[i / 50];
        c1[t][syms[i - 1]][syms[i]]++;
        c1n[t][syms[i - 1]]++;
      }
      if (nblocks % every == 0 && n > 200) {
        double *sc = malloc(sizeof(double) * nh * 2);
        for (int st = 0; st < starts; st++) {
          long i0 = rnd((uint32_t)(n - 1));
          nstarts++;
          long remain = n - i0;  // true symbols from i0 to EOB inclusive
          int kend = remain < kmax ? (int)remain : kmax;
          int best_ok[2][NCK];
          int ck_valid[NCK];
          for (int h = 0; h < nh; h++) sc[2 * h] = sc[2 * h + 1] = 0;
          // decode each hypothesis to kend symbols, recording scores at checkpoints
          static double at[2][NCK][801];
          static int alive_at[NCK][801];
          for (int h = 0; h < nh; h++) {
            long d = h - dmax;
            long idx = i0 + d;
            uint64_t p = bpos[i0];
            double s0 = 0, s1 = 0;
            int alive = idx >= 0;
            int prev = i0 > 0 ? syms[i0 - 1] : 0;  // previous true symbol (shared context)
            int ci = 0;
            for (int k = 1; k <= kend && alive; k++, idx++) {
              long g = idx / 50;
              if (g >= nsel) {
                alive = 0;
                break;
              }
              int t = sels[g];
              uint32_t pk = peek(p, W);
              int l = lut[t].len[pk], s = lut[t].sym[pk];
              if (l == 0) {
                invalid_kills++;
                alive = 0;
                break;
              }
              p += l;
              s0 += l2p0[t][s];
              double q1 = (c1[t][prev][s] + 0.5) / (c1n[t][prev] + 0.5 * alpha);
              s1 += log2(q1) + lens[t][s];
              prev = s;
              if (d != 0) {
                wrong_hyp_steps++;
                if (i0 + k - 1 < n && p - l == bpos[i0 + k - 1] && s == syms[i0 + k - 1]) same_steps++;
                else differ_steps++;
              }
              if (s == eob && k < kend) {  // premature EOB: contradiction
                if (d != 0) eob_kills++;
                alive = 0;
                break;
              }
              while (ci < NCK && CK[ci] == k) {
                at[0][ci][h] = s0;
                at[1][ci][h] = s1;
                alive_at[ci][h] = 1;
                ci++;
              }
            }
            for (; ci < NCK; ci++) alive_at[ci][h] = 0;
          }
          int h0 = dmax;
          for (int ci = 0; ci < NCK; ci++) {
            ck_valid[ci] = CK[ci] <= kend && alive_at[ci][h0];
            for (int m = 0; m < 2; m++) {
              best_ok[m][ci] = 0;
              if (!ck_valid[ci]) continue;
              double bw = -1e300;
              for (int h = 0; h < nh; h++)
                if (h != h0 && alive_at[ci][h] && at[m][ci][h] > bw) bw = at[m][ci][h];
              evaluated[m][ci]++;
              double mg = at[m][ci][h0] - bw;
              if (bw == -1e300) mg = 1e9;
              if (mg >= 0) weak[m][ci]++;
              if (mg > 0) {
                ident[m][ci]++;
                best_ok[m][ci] = 1;
              }
              margin_sum[m][ci] += mg > 1e8 ? 0 : mg;
            }
          }
          // first checkpoint from which d=0 stays strictly best (only over valid checkpoints)
          for (int m = 0; m < 2; m++) {
            int first = NCK;
            for (int ci = NCK - 1; ci >= 0; ci--) {
              if (!ck_valid[ci]) continue;
              if (best_ok[m][ci]) first = ci;
              else break;
            }
            first_ok[m][first]++;
          }
        }
        free(sc);
      }
      nblocks++;
    }
  }
  printf("blocks %ld symbols %ld tables %ld complete(Kraft=1) %ld incomplete %ld\n", nblocks,
         nsyms, ntables, ncomplete, kraft_bad);
  printf("tables referenced by no selector %ld; referenced tables with Kraft sum != 1: %ld\n",
         unused_tables, used_incomplete);
  printf("Kraft deficit of incomplete tables: mean %.3g min %.3g max %.3g\n",
         kraft_bad ? deficit_sum / kraft_bad : 0, deficit_min, deficit_max);
  printf("mean code length %.6f bits/sym; order-0 per-table entropy %.6f; redundancy "
         "D(P||Q) %.6f bits/sym\n",
         len_bits / nsyms, ent_bits / nsyms, red_bits / nsyms);
  printf("phase experiment: dmax %d (%d hypotheses), starts %ld, kmax %d, premature-EOB kills "
         "%ld over %ld wrong-hypothesis steps\n",
         dmax, nh, nstarts, kmax, eob_kills, wrong_hyp_steps);
  printf("invalid-codeword kills %ld; wrong-hypothesis steps aligned with the true path "
         "(same bit position and symbol) %ld (%.4f), differing %ld\n",
         invalid_kills, same_steps, (double)same_steps / (same_steps + differ_steps), differ_steps);
  for (int m = 0; m < 2; m++) {
    printf("order-%d oracle:\n  k      evaluated  d0-strictly-best  frac    weakly-best  mean-margin-bits\n",
           m);
    for (int ci = 0; ci < NCK; ci++)
      printf("  %-6d %-10ld %-17ld %.4f  %.4f       %.3f\n", CK[ci], evaluated[m][ci], ident[m][ci],
             evaluated[m][ci] ? (double)ident[m][ci] / evaluated[m][ci] : 0,
             evaluated[m][ci] ? (double)weak[m][ci] / evaluated[m][ci] : 0,
             evaluated[m][ci] ? margin_sum[m][ci] / evaluated[m][ci] : 0);
    printf("  stays-best-from:");
    for (int ci = 0; ci <= NCK; ci++) {
      if (ci < NCK) printf(" %d:%ld", CK[ci], first_ok[m][ci]);
      else printf(" never:%ld", first_ok[m][ci]);
    }
    printf("\n");
  }
  return 0;
}

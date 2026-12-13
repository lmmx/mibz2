// Independent recomputation of the closed-partition crossing bound
// (research/inverse-floor/uncross.md at 9988f73a), written from that note's
// statement only, without reading or linking the original implementation.
//
// Own bzip2 parser: stream -> per-block L column (after Huffman, MTF, RLE2)
// and origPtr. Each L is validated by inverting the BWT, undoing RLE1 and
// comparing the block CRC with the stored one, so the bound is computed on an
// L that is known to be the pinned stream's.
//
// For each block: LF, the lap (time = LF steps from the primary, and the
// reflected text position), gap chains (equal-letter gap x -> gap LF(x)),
// terminal weights, then the bisection relaxation of the maximum-weight
// noncrossing set of terminal chords, minimised over four origins.
//
// Usage: pinbound FILE.bz2 [orientation]   orientation: steps|text (default both)
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

using u8 = uint8_t;
using u32 = uint32_t;
using u64 = uint64_t;
using i64 = int64_t;

static void die(const char *m) {
  fprintf(stderr, "fatal: %s\n", m);
  exit(1);
}

struct Bits {
  const u8 *p;
  size_t n, bit = 0;  // bit index
  u32 get(int k) {
    u32 v = 0;
    for (int i = 0; i < k; i++) {
      if ((bit >> 3) >= n) die("eof");
      v = (v << 1) | ((p[bit >> 3] >> (7 - (bit & 7))) & 1);
      bit++;
    }
    return v;
  }
  u64 get64(int k) {
    u64 v = 0;
    for (int i = 0; i < k; i++) v = (v << 1) | get(1);
    return v;
  }
};

static u32 crctab[256];
static void crcinit() {
  for (u32 i = 0; i < 256; i++) {
    u32 c = i << 24;
    for (int k = 0; k < 8; k++) c = (c & 0x80000000u) ? (c << 1) ^ 0x04c11db7u : (c << 1);
    crctab[i] = c;
  }
}

struct Block {
  std::vector<u8> L;
  u32 orig;
  u32 crc;
};

// Decode one block body after the 48-bit magic has been consumed.
static Block read_block(Bits &b, u32 maxn) {
  Block blk;
  blk.crc = b.get(32);
  if (b.get(1)) die("randomised block");
  blk.orig = b.get(24);
  u32 used16 = b.get(16);
  std::vector<u8> seq;
  for (int i = 0; i < 16; i++)
    if (used16 & (0x8000u >> i)) {
      u32 m = b.get(16);
      for (int j = 0; j < 16; j++)
        if (m & (0x8000u >> j)) seq.push_back(u8(i * 16 + j));
    }
  if (seq.empty()) die("no symbols");
  int alpha = int(seq.size()) + 2;
  int ng = b.get(3);
  if (ng < 2 || ng > 6) die("groups");
  u32 ns = b.get(15);
  if (ns == 0) die("selectors");
  std::vector<u8> selmtf(ns);
  for (u32 i = 0; i < ns; i++) {
    int j = 0;
    while (b.get(1)) {
      j++;
      if (j >= ng) die("selector");
    }
    selmtf[i] = u8(j);
  }
  std::vector<u8> sel(ns);
  {
    u8 order[6];
    for (int i = 0; i < ng; i++) order[i] = u8(i);
    for (u32 i = 0; i < ns; i++) {
      int j = selmtf[i];
      u8 v = order[j];
      for (; j > 0; j--) order[j] = order[j - 1];
      order[0] = v;
      sel[i] = v;
    }
  }
  // canonical codes per group: (length, symbol) sorted -> decode by bit-by-bit search
  struct Table {
    int minl, maxl;
    std::vector<int> limit, base, perm;  // classic bzip2 style
  };
  std::vector<Table> tabs(ng);
  for (int g = 0; g < ng; g++) {
    std::vector<int> len(alpha);
    int cur = b.get(5);
    for (int s = 0; s < alpha; s++) {
      for (;;) {
        if (cur < 1 || cur > 20) die("code length");
        if (!b.get(1)) break;
        cur += b.get(1) ? -1 : 1;
      }
      len[s] = cur;
    }
    Table &t = tabs[g];
    t.minl = *std::min_element(len.begin(), len.end());
    t.maxl = *std::max_element(len.begin(), len.end());
    t.limit.assign(t.maxl + 2, -1);
    t.base.assign(t.maxl + 2, 0);
    for (int l = t.minl; l <= t.maxl; l++)
      for (int s = 0; s < alpha; s++)
        if (len[s] == l) t.perm.push_back(s);
    // code value of first code of length l, and index into perm
    int code = 0, idx = 0;
    for (int l = t.minl; l <= t.maxl; l++) {
      int cnt = 0;
      for (int s = 0; s < alpha; s++) cnt += len[s] == l;
      t.base[l] = idx - code;  // perm index = code + base
      code += cnt;
      idx += cnt;
      t.limit[l] = code - 1;  // largest code of length l
      code <<= 1;
    }
  }
  // decode symbols
  std::vector<u8> mtf(seq.size());
  for (size_t i = 0; i < seq.size(); i++) mtf[i] = u8(i);
  u32 run = 0, runw = 1;
  u32 gi = 0, left = 0;
  const Table *t = nullptr;
  auto flush = [&]() {
    if (run) {
      u8 c = seq[mtf[0]];
      if (blk.L.size() + run > maxn) die("block too long");
      blk.L.insert(blk.L.end(), run, c);
      run = 0;
      runw = 1;
    }
  };
  for (;;) {
    if (left == 0) {
      if (gi >= ns) die("selectors exhausted");
      t = &tabs[sel[gi++]];
      left = 50;
    }
    left--;
    int l = t->minl;
    int code = int(b.get(l));
    while (l <= t->maxl && code > t->limit[l]) {
      code = (code << 1) | int(b.get(1));
      l++;
    }
    if (l > t->maxl) die("bad code");
    int sym = t->perm[code + t->base[l]];
    if (sym <= 1) {
      run += runw << sym;
      runw <<= 1;
      if (run > maxn) die("run");
      continue;
    }
    flush();
    if (sym == alpha - 1) break;
    int j = sym - 1;
    u8 v = mtf[j];
    for (; j > 0; j--) mtf[j] = mtf[j - 1];
    mtf[0] = v;
    if (blk.L.size() >= maxn) die("block too long");
    blk.L.push_back(seq[v]);
  }
  if (blk.orig >= blk.L.size()) die("origPtr");
  return blk;
}

// LF via stable counting: LF(r) = C[L[r]] + occ(L[r], r)
static void make_lf(const std::vector<u8> &L, std::vector<u32> &lf) {
  size_t n = L.size();
  u32 C[257] = {0};
  for (u8 c : L) C[c + 1]++;
  for (int i = 1; i <= 256; i++) C[i] += C[i - 1];
  lf.resize(n);
  for (size_t r = 0; r < n; r++) lf[r] = C[L[r]]++;
}

// Inverse BWT + RLE1 decode + CRC; also checks LF is a single n-cycle from orig.
// Fills step[r] = k with r = LF^k(orig).
static bool validate(const Block &blk, const std::vector<u32> &lf, std::vector<u32> &step) {
  size_t n = blk.L.size();
  step.assign(n, UINT32_MAX);
  std::vector<u8> word(n);  // pre-RLE1 word
  u32 r = blk.orig;
  for (size_t k = 0; k < n; k++) {
    if (step[r] != UINT32_MAX) return false;  // not a single lap
    step[r] = u32(k);
    word[n - 1 - k] = blk.L[r];  // L[r] precedes rotation r
    r = lf[r];
  }
  if (r != blk.orig) return false;
  // RLE1: 4 equal bytes followed by a count byte
  u32 crc = 0xffffffffu;
  auto put = [&](u8 c) { crc = (crc << 8) ^ crctab[(crc >> 24) ^ c]; };
  size_t i = 0;
  int same = 0;
  int last = -1;
  while (i < n) {
    u8 c = word[i++];
    if (same == 4) {
      for (int k = 0; k < c; k++) put(u8(last));
      same = 0;
      last = -1;
      continue;
    }
    put(c);
    if (c == last) same++;
    else {
      same = 1;
      last = c;
    }
  }
  return ~crc == blk.crc;
}

// Fenwick tree for prefix max over reversed right-endpoint ranks.
struct Fen {
  std::vector<i64> t;
  std::vector<int> touched;
  void init(size_t n) { t.assign(n + 1, 0); }
  void upd(size_t i, i64 v) {
    for (i++; i < t.size(); i += i & (0 - i)) {
      if (t[i] < v) {
        if (t[i] == 0) touched.push_back(int(i));
        t[i] = v;
      }
    }
  }
  i64 q(size_t i) {  // max over [0,i]
    i64 m = 0;
    for (i++; i > 0; i -= i & (0 - i)) m = std::max(m, t[i]);
    return m;
  }
  void clear() {
    for (int i : touched) t[i] = 0;
    touched.clear();
  }
};

struct Chord {
  u32 a, b;  // times on the lap, a<b after origin shift
  u32 w;
};

// Relaxation for one origin: returns {mass bound, count bound}
static std::pair<i64, i64> relax(const std::vector<std::pair<u32, u32>> &ends_t,
                                 const std::vector<u32> &weight, u32 n, u32 origin, Fen &fen) {
  u64 P = 1;
  while (P < n) P <<= 1;
  // node key = (level, prefix above level)
  struct Item {
    u64 key;
    u32 l, r, w;
  };
  std::vector<Item> it;
  it.reserve(ends_t.size());
  for (size_t i = 0; i < ends_t.size(); i++) {
    u32 x = (ends_t[i].first + n - origin) % n;
    u32 y = (ends_t[i].second + n - origin) % n;
    if (x > y) std::swap(x, y);
    u64 mx = (u64)x * P / n, my = (u64)y * P / n;
    assert(mx != my);
    int lev = 63 - __builtin_clzll(mx ^ my);
    u64 prefix = mx >> (lev + 1);
    it.push_back({((u64)lev << 56) | prefix, x, y, weight[i]});
  }
  std::sort(it.begin(), it.end(), [](const Item &p, const Item &q) {
    if (p.key != q.key) return p.key < q.key;
    if (p.l != q.l) return p.l < q.l;
    return p.r > q.r;
  });
  i64 mass = 0, cnt = 0;
  // within a node: weakly decreasing r as l increases => max-weight non-increasing subsequence
  // map r to descending rank: key = n-1-r, need nondecreasing key -> prefix max over [0,key]
  for (int pass = 0; pass < 2; pass++) {
    size_t s = 0;
    while (s < it.size()) {
      size_t e = s;
      while (e < it.size() && it[e].key == it[s].key) e++;
      i64 best = 0;
      for (size_t k = s; k < e; k++) {
        u32 key = n - 1 - it[k].r;
        i64 v = fen.q(key) + (pass == 0 ? it[k].w : 1);
        fen.upd(key, v);
        best = std::max(best, v);
      }
      fen.clear();
      (pass == 0 ? mass : cnt) += best;
      s = e;
    }
  }
  return {mass, cnt};
}

int main(int argc, char **argv) {
  if (argc < 2) die("usage: pinbound FILE.bz2");
  crcinit();
  FILE *f = fopen(argv[1], "rb");
  if (!f) die("open");
  std::vector<u8> buf;
  {
    u8 tmp[1 << 16];
    size_t k;
    while ((k = fread(tmp, 1, sizeof tmp, f)) > 0) buf.insert(buf.end(), tmp, tmp + k);
    fclose(f);
  }
  Bits b{buf.data(), buf.size()};
  Fen fen;
  i64 tot_n = 0, tot_ends = 0, tot_mass[2] = {0, 0}, tot_cnt[2] = {0, 0};
  i64 big_n = 0, big_ends = 0, big_mass[2] = {0, 0}, big_cnt[2] = {0, 0};
  i64 tot_rot_mass[2][4] = {{0}}, tot_lenfree = 0;
  int nblocks = 0, nbig = 0;
  printf("block\tn\tends\tchains_total\tmass_steps\tcount_steps\tmass_text\tcount_text\tmass_by_origin_steps\n");
  while ((b.bit >> 3) < buf.size()) {
    b.bit = (b.bit + 7) & ~size_t(7);
    if ((b.bit >> 3) + 4 > buf.size()) break;
    if (b.get(8) != 'B' || b.get(8) != 'Z' || b.get(8) != 'h') die("stream magic");
    u32 lvl = b.get(8) - '0';
    if (lvl < 1 || lvl > 9) die("level");
    for (;;) {
      u64 magic = b.get64(48);
      if (magic == 0x177245385090ull) {
        b.get(32);
        break;
      }
      if (magic != 0x314159265359ull) die("block magic");
      Block blk = read_block(b, lvl * 100000);
      u32 n = u32(blk.L.size());
      std::vector<u32> lf, step;
      make_lf(blk.L, lf);
      if (!validate(blk, lf, step)) die("block CRC / single lap check failed");
      // gaps x in [0,n-2]; terminal = unequal letters
      // terminal of each gap with path compression; weight = chain length
      std::vector<u32> term(n - 1, UINT32_MAX);
      std::vector<u32> stack;
      for (u32 x = 0; x + 1 < n; x++) {
        u32 y = x;
        while (term[y] == UINT32_MAX && blk.L[y] == blk.L[y + 1]) {
          stack.push_back(y);
          y = lf[y];
          assert(y + 1 < n);  // LF(x)+1 = LF(x+1) is a rank
          if (stack.size() > n) die("cycle among gaps");
        }
        u32 t = term[y] == UINT32_MAX ? y : term[y];
        term[y] = t;
        for (u32 z : stack) term[z] = t;
        stack.clear();
      }
      std::vector<u32> wt(n - 1, 0);
      for (u32 x = 0; x + 1 < n; x++) wt[term[x]]++;
      std::vector<std::pair<u32, u32>> ch_steps, ch_text;
      std::vector<u32> weight;
      i64 chains_total = 0;
      for (u32 x = 0; x + 1 < n; x++)
        if (blk.L[x] != blk.L[x + 1]) {
          u32 s1 = step[x], s2 = step[x + 1];
          ch_steps.push_back({s1, s2});
          ch_text.push_back({(n - s1) % n, (n - s2) % n});
          weight.push_back(wt[x]);
          chains_total += wt[x];
        }
      if (chains_total != (i64)n - 1) die("chains do not cover gaps");
      fen.init(n);
      i64 bm[2], bc[2], rot[4];
      for (int o = 0; o < 2; o++) {
        auto &ch = o == 0 ? ch_steps : ch_text;
        i64 m = INT64_MAX, c = INT64_MAX;
        for (int j = 0; j < 4; j++) {
          u32 origin = u32((u64)j * n / 4);
          auto r = relax(ch, weight, n, origin, fen);
          if (o == 0) rot[j] = r.first;
          tot_rot_mass[o][j] += r.first;
          m = std::min(m, r.first);
          c = std::min(c, r.second);
        }
        bm[o] = m;
        bc[o] = c;
      }
      i64 ends = (i64)weight.size();
      printf("%d\t%u\t%lld\t%lld\t%lld\t%lld\t%lld\t%lld\t%lld,%lld,%lld,%lld\n", nblocks, n, (long long)ends,
             (long long)chains_total, (long long)bm[0], (long long)bc[0], (long long)bm[1], (long long)bc[1],
             (long long)rot[0], (long long)rot[1], (long long)rot[2], (long long)rot[3]);
      fflush(stdout);
      tot_n += n;
      tot_ends += ends;
      for (int o = 0; o < 2; o++) {
        tot_mass[o] += bm[o];
        tot_cnt[o] += bc[o];
      }
      if (n >= 65536) {
        nbig++;
        big_n += n;
        big_ends += ends;
        for (int o = 0; o < 2; o++) {
          big_mass[o] += bm[o];
          big_cnt[o] += bc[o];
        }
      }
      nblocks++;
      (void)tot_lenfree;
    }
  }
  const char *nm[2] = {"steps", "text"};
  for (int o = 0; o < 2; o++) {
    fprintf(stderr, "[%s] all %d n %lld ends %lld mass %lld count %lld intervals %lld run_locks %lld\n", nm[o],
            nblocks, (long long)tot_n, (long long)tot_ends, (long long)tot_mass[o], (long long)tot_cnt[o],
            (long long)(tot_n - tot_mass[o]), (long long)(tot_ends - tot_cnt[o]));
    fprintf(stderr, "[%s] large %d n %lld ends %lld mass %lld count %lld intervals %lld run_locks %lld\n", nm[o],
            nbig, (long long)big_n, (long long)big_ends, (long long)big_mass[o], (long long)big_cnt[o],
            (long long)(big_n - big_mass[o]), (long long)(big_ends - big_cnt[o]));
    fprintf(stderr, "[%s] free bound by rotation %lld %lld %lld %lld\n", nm[o], (long long)tot_rot_mass[o][0],
            (long long)tot_rot_mass[o][1], (long long)tot_rot_mass[o][2], (long long)tot_rot_mass[o][3]);
  }
}

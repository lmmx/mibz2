// Independent reference for "Who can discover a common word first?"
// (research/inverse-floor/convergence.md at 9988f73a).
//
// Written from the prose of convergence.md and effect.md only. It does not
// include, read or port entrant.hpp, entrantcheck.hpp or any other code from
// research/inverse-floor. Its own bzip2 front end produces the last column;
// every block is checked against its stored CRC before strips are derived.
//
// Modes:
//   ref CORPUS table          42 schedules (lanes 2..64 x strides 1..4096) + one-cut
//   ref CORPUS one            one cut per block only
//   ref random N SEED         small arbitrary exchanges, random interleavings
//
// All checks are hard failures (abort with a message).

#include <algorithm>
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <random>
#include <string>
#include <vector>

using u8 = uint8_t;
using u32 = uint32_t;
using u64 = uint64_t;
using i64 = int64_t;

[[noreturn]] static void die(const char* m) {
    fprintf(stderr, "FAIL: %s\n", m);
    exit(2);
}
#define CHECK(c, m) \
    do {            \
        if (!(c)) die(m); \
    } while (0)

// ---------------------------------------------------------------- CRC (bzip2)
static u32 crctab[256];
static void crc_init() {
    for (u32 i = 0; i < 256; i++) {
        u32 c = i << 24;
        for (int k = 0; k < 8; k++) c = (c & 0x80000000u) ? (c << 1) ^ 0x04c11db7u : (c << 1);
        crctab[i] = c;
    }
}
static inline u32 crc_upd(u32 c, u8 b) { return (c << 8) ^ crctab[(c >> 24) ^ b]; }

// ---------------------------------------------------------------- bzip2 front end
struct Bits {
    const u8* p;
    size_t n, pos = 0;  // bit position
    u32 get(int k) {
        u32 v = 0;
        for (int i = 0; i < k; i++) {
            CHECK(pos < n * 8, "bitstream overrun");
            v = (v << 1) | ((p[pos >> 3] >> (7 - (pos & 7))) & 1);
            pos++;
        }
        return v;
    }
    u64 get48() { return ((u64)get(24) << 24) | get(24); }
};

struct Block {
    std::vector<u8> L;  // last column
    u32 primary;
    u32 crc;
};

static std::vector<Block> parse(const std::vector<u8>& f) {
    std::vector<Block> out;
    Bits b{f.data(), f.size()};
    while (b.pos + 32 <= f.size() * 8) {
        if (b.get(8) != 'B' || b.get(8) != 'Z' || b.get(8) != 'h') die("stream magic");
        u32 lvl = b.get(8);
        CHECK(lvl >= '1' && lvl <= '9', "level");
        u32 maxn = (lvl - '0') * 100000;
        u32 comb = 0;
        for (;;) {
            u64 m = b.get48();
            if (m == 0x177245385090ull) {
                u32 sc = b.get(32);
                CHECK(sc == comb, "combined stream CRC");
                b.pos = (b.pos + 7) & ~(size_t)7;
                break;
            }
            CHECK(m == 0x314159265359ull, "block magic");
            Block blk;
            blk.crc = b.get(32);
            CHECK(b.get(1) == 0, "randomised block");
            blk.primary = b.get(24);
            u32 used16 = b.get(16);
            std::vector<u8> seq;
            for (int i = 0; i < 16; i++)
                if (used16 & (0x8000u >> i)) {
                    u32 w = b.get(16);
                    for (int j = 0; j < 16; j++)
                        if (w & (0x8000u >> j)) seq.push_back((u8)(i * 16 + j));
                }
            CHECK(!seq.empty(), "no symbols");
            int alpha = (int)seq.size() + 2;
            int ng = (int)b.get(3);
            CHECK(ng >= 2 && ng <= 6, "groups");
            u32 nsel = b.get(15);
            CHECK(nsel >= 1, "selectors");
            std::vector<u8> sel(nsel), mtfg(ng);
            for (int i = 0; i < ng; i++) mtfg[i] = (u8)i;
            for (u32 i = 0; i < nsel; i++) {
                int j = 0;
                while (b.get(1)) {
                    j++;
                    CHECK(j < ng, "selector mtf");
                }
                u8 v = mtfg[j];
                for (int k = j; k > 0; k--) mtfg[k] = mtfg[k - 1];
                mtfg[0] = v;
                sel[i] = v;
            }
            // code lengths and canonical decode tables
            struct T {
                int minl, maxl;
                int limit[21], base[21];
                std::vector<int> perm;
            };
            std::vector<T> tabs(ng);
            for (int g = 0; g < ng; g++) {
                std::vector<int> len(alpha);
                int c = (int)b.get(5);
                for (int s = 0; s < alpha; s++) {
                    for (;;) {
                        CHECK(c >= 1 && c <= 20, "code length");
                        if (!b.get(1)) break;
                        c += b.get(1) ? -1 : 1;
                    }
                    len[s] = c;
                }
                T& t = tabs[g];
                t.minl = 32, t.maxl = 0;
                for (int s = 0; s < alpha; s++) t.minl = std::min(t.minl, len[s]), t.maxl = std::max(t.maxl, len[s]);
                t.perm.clear();
                for (int l = t.minl; l <= t.maxl; l++)
                    for (int s = 0; s < alpha; s++)
                        if (len[s] == l) t.perm.push_back(s);
                // canonical: code value at length l
                int code = 0, idx = 0;
                for (int l = t.minl; l <= t.maxl; l++) {
                    int cnt = 0;
                    for (int s = 0; s < alpha; s++) cnt += len[s] == l;
                    t.base[l] = idx - code;  // perm index = code + base
                    code += cnt;
                    idx += cnt;
                    t.limit[l] = code - 1;  // max code of length l
                    code <<= 1;
                }
            }
            // symbols
            std::vector<u8> mtf(256);
            for (int i = 0; i < 256; i++) mtf[i] = (u8)i;
            std::vector<u8>& L = blk.L;
            L.reserve(maxn);
            u32 run = 0, runw = 1;
            u32 gsel = 0;
            int left = 0;
            const T* t = nullptr;
            auto flush = [&]() {
                if (run) {
                    CHECK(L.size() + run <= maxn, "block too long");
                    L.insert(L.end(), run, seq[mtf[0]]);
                    run = 0;
                }
                runw = 1;
            };
            for (;;) {
                if (left == 0) {
                    CHECK(gsel < nsel, "selector overrun");
                    t = &tabs[sel[gsel++]];
                    left = 50;
                }
                left--;
                int l = t->minl;
                int code = (int)b.get(l);
                while (code > t->limit[l]) {
                    l++;
                    CHECK(l <= t->maxl, "bad code");
                    code = (code << 1) | (int)b.get(1);
                }
                int s = t->perm[code + t->base[l]];
                if (s <= 1) {
                    run += runw << s;
                    runw <<= 1;
                    CHECK(run <= maxn, "run too long");
                    continue;
                }
                if (run || runw != 1) flush();
                if (s == alpha - 1) break;
                int j = s - 1;
                u8 v = mtf[j];
                memmove(&mtf[1], &mtf[0], j);
                mtf[0] = v;
                CHECK(L.size() < maxn, "block too long");
                L.push_back(seq[v]);
            }
            CHECK(blk.primary < L.size(), "primary out of range");
            comb = ((comb << 1) | (comb >> 31)) ^ blk.crc;
            out.push_back(std::move(blk));
        }
    }
    return out;
}

// ---------------------------------------------------------------- strips
struct System {
    u32 n;
    u32 primary;                 // reserved singleton; one cut always
    std::vector<u32> start, width;
    std::vector<i64> delta;      // translation of strip
    std::vector<u8> letter;      // word letter
    std::vector<u32> mult;       // word length (letter repeated), may be 0
    std::vector<u32> strip_of;   // row -> strip
    // for byte check
    u32 crc;                     // expected CRC of expanded block
    u64 expanded;
    bool synthetic = false;      // small arbitrary exchange: compare each path with the naive walk
};

// Build the weighted system of a real block; also checks inverse BWT + RLE1 against the CRC.
static System build(const Block& blk) {
    const std::vector<u8>& L = blk.L;
    u32 n = (u32)L.size();
    std::vector<u32> C(257, 0);
    for (u8 c : L) C[c + 1]++;
    for (int i = 0; i < 256; i++) C[i + 1] += C[i];
    // LF(i) = C[L[i]] + rank; nxt is its inverse
    std::vector<u32> LF(n), nxt(n);
    {
        std::vector<u32> cnt(C.begin(), C.end() - 1);
        for (u32 i = 0; i < n; i++) {
            LF[i] = cnt[L[i]]++;
            nxt[LF[i]] = i;
        }
    }
    // text t[k] = F[r_k], r_0 = primary, r_{k+1} = nxt[r_k]
    std::vector<u8> t(n);
    std::vector<u32> pos(n);
    {
        u32 r = blk.primary;
        for (u32 k = 0; k < n; k++) {
            pos[r] = k;
            u32 nr = nxt[r];
            t[k] = L[nr];
            r = nr;
        }
        CHECK(r == blk.primary, "LF not a single cycle");
    }
    // RLE1 count positions (greedy forward parse)
    std::vector<u8> iscount(n, 0);
    u32 crc = 0xffffffffu;
    u64 exp = 0;
    {
        int runlen = 0;
        int prev = -1;
        for (u32 k = 0; k < n; k++) {
            if (runlen == 4) {
                iscount[k] = 1;
                for (u32 m = 0; m < t[k]; m++) crc = crc_upd(crc, (u8)prev);
                exp += t[k];
                runlen = 0;
                prev = -1;
                continue;
            }
            u8 c = t[k];
            crc = crc_upd(crc, c);
            exp++;
            if ((int)c == prev)
                runlen++;
            else
                runlen = 1, prev = c;
        }
        CHECK(runlen != 4, "missing final count");
    }
    crc = ~crc;
    CHECK(crc == blk.crc, "block CRC (own inverse BWT + RLE1)");
    System S;
    S.n = n;
    S.primary = blk.primary;
    S.crc = crc;
    S.expanded = exp;
    S.strip_of.assign(n, 0);
    // row key: (L, iscount, F) -> word; strip = maximal run of equal key, primary isolated
    // Row r emits text position j = pos[r] - 1 (cyclically), whose letter is L[r]:
    // a literal L[r] once, or, if j is an RLE1 count, the quartet letter t[j-1]
    // repeated t[j] = L[r] times (possibly zero).
    auto jof = [&](u32 r) -> u32 { return pos[r] == 0 ? n - 1 : pos[r] - 1; };
    auto key = [&](u32 r) -> u64 {
        u32 j = jof(r);
        // key = (translation via L, emitted word); words compare as byte strings,
        // so every empty word (count zero) is the same word whatever its letter
        u8 let = iscount[j] ? t[j - 1] : L[r];
        u32 m = iscount[j] ? L[r] : 1;
        if (m == 0) let = 0;
        return ((u64)L[r] << 24) | ((u64)m << 8) | let;
    };
    for (u32 r = 0; r < n; r++) {
        bool fresh = r == 0 || r == blk.primary || r - 1 == blk.primary || key(r) != key(r - 1);
        if (fresh) {
            u32 j = jof(r);
            S.start.push_back(r);
            S.width.push_back(0);
            S.delta.push_back((i64)LF[r] - (i64)r);
            CHECK(L[r] == t[j], "L is the preceding letter");
            if (iscount[j]) {
                S.letter.push_back(t[j - 1]);
                S.mult.push_back(L[r]);
            } else {
                S.letter.push_back(L[r]);
                S.mult.push_back(1);
            }
        }
        S.width.back()++;
        S.strip_of[r] = (u32)S.start.size() - 1;
    }
    // translation check
    for (size_t s = 0; s < S.start.size(); s++)
        for (u32 d = 0; d < S.width[s]; d++)
            CHECK((i64)LF[S.start[s] + d] == (i64)S.start[s] + d + S.delta[s], "strip is not a translation");
    return S;
}

// ---------------------------------------------------------------- the lane machine
struct Frame {
    u32 D;       // strip whose body is open
    u32 disp;    // saved displacement from D's left endpoint
    u32 w;       // saved width
    u64 bstart;  // body start in the path buffer
};
struct Memo {
    u8 st = 0;   // 0 fresh, 1 open, 2 ready
    u32 owner = 0;
    u32 exit = 0;
    u32 path = 0;
    u64 off = 0, len = 0;
    u64 flow = 0;   // sum of caller widths over calls
    u32 prims = 0;  // primitive issues of this strip
};
struct Lane {
    bool busy = false;
    u32 x = 0, w = 1;
    u32 path = 0;
    std::vector<Frame> stk;
    // wait episode tracking
    i64 waiting_on = -1;
    u64 wait_since = 0;
    u64 bytes = 0;  // bytes emitted by this lane in this block
};
struct Stats {
    u64 prim = 0, close = 0, reuse = 0, term = 0, start = 0;
    u64 wait = 0, slots = 0, rounds = 0, probes = 0, maxwait = 0;
    u64 reuse_foreign = 0;
    u64 foreign_bytes = 0;       // logical bytes copied across lanes (all reuses)
    u64 long_reuse[4] = {0, 0, 0, 0}, long_foreign[4] = {0, 0, 0, 0};  // thresholds >4, >8, >16, >32 bytes
    u64 maxlane = 0;             // max bytes emitted by one lane in one block
    u64 maxstack = 0;
    u64 cuts = 0;
};
static const u64 THR[4] = {4, 8, 16, 32};

// Run one block. cuts: sorted list of cut rows (include primary). k lanes.
// order: if non-null, random interleaving (lane chosen at random per step) instead of rounds.
static void run_block(const System& S, const std::vector<u32>& cuts, int k, Stats& st, std::mt19937_64* rnd,
                      double* block_eff, u64 one_cut_actions, std::vector<std::vector<int>>* sym_paths,
                      std::vector<u8>* called = nullptr) {
    size_t ns = S.start.size();
    std::vector<Memo> memo(ns);
    std::vector<u8> iscut(ns, 0);
    for (u32 c : cuts) {
        u32 s = S.strip_of[c];
        CHECK(S.width[s] == 1, "cut not a singleton");
        iscut[s] = 1;
    }
    size_t P = cuts.size();
    std::vector<std::vector<u8>> buf(P);
    std::vector<std::vector<int>> sym(sym_paths ? P : 0);
    std::vector<Lane> lanes(k);
    size_t next_path = 0, done_paths = 0;
    u64 succ0 = st.prim + st.close + st.reuse + st.term;
    u64 slots0 = st.slots;

    auto emit_prim = [&](Lane& ln, u32 s) {
        memo[s].prims++;
        st.prim++;
        auto& B = buf[ln.path];
        B.insert(B.end(), S.mult[s], S.letter[s]);
        ln.bytes += S.mult[s];
        if (sym_paths) sym[ln.path].push_back((int)s);
    };

    // one action for lane li; returns 1 success, 0 lost (wait or tail)
    auto act = [&](int li, u64 now) -> int {
        Lane& ln = lanes[li];
        if (!ln.busy) {
            if (next_path >= P) return 0;  // tail
            u32 p = (u32)next_path++;
            u32 c = cuts[p];
            u32 s = S.strip_of[c];
            ln.busy = true;
            ln.path = p;
            ln.w = 1;
            ln.stk.clear();
            emit_prim(ln, s);
            memo[s].flow += 1;
            ln.x = (u32)((i64)c + S.delta[s]);
            st.start++;
            return 1;
        }
        u32 x = ln.x, w = ln.w;
        u32 s = S.strip_of[x];
        bool fits = (u64)x + w <= (u64)S.start[s] + S.width[s];
        if (!fits) {
            CHECK(!ln.stk.empty(), "root lane does not fit (coverage)");
            Frame f = ln.stk.back();
            ln.stk.pop_back();
            Memo& m = memo[f.D];
            CHECK(m.st == 1 && m.owner == (u32)li, "close of a body not owned");
            m.st = 2;
            m.exit = x;
            m.path = ln.path;
            m.off = f.bstart;
            m.len = buf[ln.path].size() - f.bstart;
            ln.x = x + f.disp;
            ln.w = f.w;
            st.close++;
            return 1;
        }
        if (iscut[s]) {
            CHECK(w == 1 && ln.stk.empty(), "cut reached inside a body");
            ln.busy = false;
            st.term++;
            done_paths++;
            st.maxlane = std::max(st.maxlane, ln.bytes);
            return 1;
        }
        if (S.width[s] == w) {
            CHECK(x == S.start[s], "exact width but misaligned");
            emit_prim(ln, s);
            ln.x = (u32)((i64)x + S.delta[s]);
            return 1;
        }
        // strictly wider strip D = s
        Memo& m = memo[s];
        if (m.st == 1) {
            CHECK(m.owner != (u32)li, "lane waits on its own open body");
            if (ln.waiting_on != (i64)s) {
                ln.waiting_on = s;
                ln.wait_since = now;
                st.probes++;
            }
            st.wait++;
            return 0;
        }
        if (ln.waiting_on >= 0) {
            st.maxwait = std::max(st.maxwait, now - ln.wait_since);
            ln.waiting_on = -1;
        }
        m.flow += w;
        u32 disp = x - S.start[s];
        if (m.st == 0) {
            m.st = 1;
            m.owner = li;
            ln.stk.push_back({s, disp, w, (u64)buf[ln.path].size()});
            st.maxstack = std::max<u64>(st.maxstack, ln.stk.size());
            ln.w = S.width[s];
            emit_prim(ln, s);
            ln.x = (u32)((i64)S.start[s] + S.delta[s]);
            return 1;
        }
        // ready: reuse
        auto& src = buf[m.path];
        auto& B = buf[ln.path];
        if (&src == &B) {
            std::vector<u8> tmp(src.begin() + m.off, src.begin() + m.off + m.len);
            B.insert(B.end(), tmp.begin(), tmp.end());
        } else {
            B.insert(B.end(), src.begin() + m.off, src.begin() + m.off + m.len);
        }
        ln.bytes += m.len;
        if (sym_paths) {
            // symbolic expansion check uses the strip-id sequence of the body
            auto& ss = sym[m.path];
            // body symbol range is tracked in parallel arrays via len in symbols: store separately
            (void)ss;
        }
        bool foreign = m.owner != (u32)li;
        st.reuse++;
        if (foreign) st.reuse_foreign++, st.foreign_bytes += m.len;
        for (int q = 0; q < 4; q++)
            if (m.len > THR[q]) {
                st.long_reuse[q]++;
                if (foreign) st.long_foreign[q]++;
            }
        ln.x = m.exit + disp;
        return 1;
    };

    u64 rounds = 0;
    if (!rnd) {
        while (done_paths < P) {
            rounds++;
            int progress = 0;
            for (int li = 0; li < k; li++) progress += act(li, rounds);
            CHECK(progress > 0 || done_paths == P, "deadlock: a round without productive action");
        }
        st.rounds += rounds;
        st.slots += rounds * (u64)k;
    } else {
        u64 step = 0, idle = 0;
        while (done_paths < P) {
            int li = (int)((*rnd)() % (u64)k);
            int r = act(li, ++step);
            idle = r ? 0 : idle + 1;
            CHECK(idle < 1000000, "random interleaving made no progress");
        }
    }
    // invariants
    for (size_t s = 0; s < ns; s++) {
        CHECK(memo[s].prims == 1, "strip not issued exactly once as a primitive");
        if (memo[s].st != 0) CHECK(memo[s].flow == S.width[s], "expansion flow at a called strip != width");
        CHECK(memo[s].st != 1, "body left open");
    }
    if (called) {
        called->assign(ns, 0);
        for (size_t s = 0; s < ns; s++) (*called)[s] = memo[s].st == 2;
    }
    // byte check: order paths along the cycle starting at the primary
    if (!S.synthetic) {
        // cycle order of cuts: walk LF from the primary over cut rows only, via strips
        std::vector<int> pathof_row_order;
        // map cut row -> path index
        std::vector<std::pair<u32, u32>> cp;
        for (u32 p = 0; p < P; p++) cp.push_back({cuts[p], p});
        std::sort(cp.begin(), cp.end());
        auto path_of = [&](u32 row) -> i64 {
            auto it = std::lower_bound(cp.begin(), cp.end(), std::make_pair(row, 0u));
            if (it != cp.end() && it->first == row) return it->second;
            return -1;
        };
        u32 r = S.primary;
        std::vector<u8> all;
        u32 walked = 0;
        do {
            i64 p = path_of(r);
            if (p >= 0) all.insert(all.end(), buf[p].begin(), buf[p].end());
            u32 s = S.strip_of[r];
            r = (u32)((i64)r + S.delta[s]);
            walked++;
        } while (r != S.primary);
        u64 total = all.size();
        u32 crc = 0xffffffffu;
        for (size_t i = all.size(); i-- > 0;) crc = crc_upd(crc, all[i]);
        CHECK(walked == S.n, "cycle length");
        crc = ~crc;
        CHECK(total == S.expanded, "expanded length from lanes");
        CHECK(crc == S.crc, "block CRC from lane output");
    }
    if (S.synthetic) {
        // each path, expanded row by row from its cut to the next cut, must equal its lane output
        std::vector<u8> iscutrow(S.n, 0);
        for (u32 c : cuts) iscutrow[c] = 1;
        u64 rows = 0;
        for (u32 p = 0; p < P; p++) {
            std::vector<u8> naive;
            u32 r = cuts[p];
            do {
                u32 s = S.strip_of[r];
                naive.insert(naive.end(), S.mult[s], S.letter[s]);
                r = (u32)((i64)r + S.delta[s]);
                rows++;
            } while (!iscutrow[r]);
            CHECK(naive == buf[p], "path output differs from the naive walk");
        }
        CHECK(rows == S.n, "paths do not cover every rank exactly once");
    }
    if (block_eff) {
        u64 slots = st.slots - slots0;
        *block_eff = slots ? (double)one_cut_actions / (double)slots : 0;
    }
    (void)succ0;
}

// ---------------------------------------------------------------- cut selection
static std::vector<u32> choose_cuts(const System& S, u32 stride) {
    // every stride-th singleton in L (rank) order, starting at index zero, plus the primary
    std::vector<u32> cuts;
    u64 idx = 0;
    for (size_t s = 0; s < S.start.size(); s++) {
        if (S.width[s] != 1) continue;
        if (idx % stride == 0 || S.start[s] == S.primary) cuts.push_back(S.start[s]);
        idx++;
    }
    return cuts;
}

static std::vector<u8> slurp(const char* p) {
    FILE* f = fopen(p, "rb");
    CHECK(f, "open corpus");
    std::vector<u8> v;
    u8 tmp[1 << 16];
    size_t r;
    while ((r = fread(tmp, 1, sizeof tmp, f)) > 0) v.insert(v.end(), tmp, tmp + r);
    fclose(f);
    return v;
}

int main(int argc, char** argv) {
    crc_init();
    if (argc < 3) die("usage: ref CORPUS one|table [k...]");
    if (std::string(argv[1]) == "random") {
        // small arbitrary exchanges: random strips, random image order, random words (empty allowed)
        u64 N = argc > 2 ? strtoull(argv[2], 0, 10) : 10000, seed = argc > 3 ? strtoull(argv[3], 0, 10) : 1;
        std::mt19937_64 R(seed);
        u64 accepted = 0, rejected = 0, cycles = 0, schedules = 0, collided = 0;
        Stats tot;
        while (accepted < N) {
            int ns = 1 + (int)(R() % 24);
            System S;
            u32 x = 0;
            for (int i = 0; i < ns; i++) {
                u32 w = (R() % 3 == 0) ? 1 : 1 + (u32)(R() % 6);
                S.start.push_back(x);
                S.width.push_back(w);
                S.letter.push_back((u8)('a' + R() % 3));
                S.mult.push_back((u32)(R() % 4));  // zero weights included
                x += w;
            }
            S.n = x;
            std::vector<int> ord(ns);
            for (int i = 0; i < ns; i++) ord[i] = i;
            std::shuffle(ord.begin(), ord.end(), R);
            S.delta.assign(ns, 0);
            u32 y = 0;
            for (int i : ord) S.delta[i] = (i64)y - (i64)S.start[i], y += S.width[i];
            S.strip_of.assign(S.n, 0);
            for (int i = 0; i < ns; i++)
                for (u32 d = 0; d < S.width[i]; d++) S.strip_of[S.start[i] + d] = i;
            S.synthetic = true;
            // cycles; each needs a singleton cut
            std::vector<int> cyc(S.n, -1);
            std::vector<std::vector<u32>> sing;
            int nc = 0;
            for (u32 r0 = 0; r0 < S.n; r0++) {
                if (cyc[r0] >= 0) continue;
                sing.push_back({});
                u32 r = r0;
                do {
                    cyc[r] = nc;
                    if (S.width[S.strip_of[r]] == 1) sing.back().push_back(r);
                    r = (u32)((i64)r + S.delta[S.strip_of[r]]);
                } while (r != r0);
                nc++;
            }
            bool ok = true;
            for (auto& v : sing) ok &= !v.empty();
            if (!ok) {
                rejected++;
                continue;
            }
            accepted++;
            cycles += nc;
            std::vector<u8> called0;
            for (int rep = 0; rep < 3; rep++) {
                std::vector<u32> cuts;
                for (auto& v : sing) {
                    cuts.push_back(v[R() % v.size()]);
                    for (u32 r : v)
                        if (R() % 3 == 0) cuts.push_back(r);
                }
                std::sort(cuts.begin(), cuts.end());
                cuts.erase(std::unique(cuts.begin(), cuts.end()), cuts.end());
                int k = 1 + (int)(R() % 5);
                Stats st;
                std::vector<u8> called;
                run_block(S, cuts, k, st, &R, nullptr, 0, nullptr, &called);
                if (rep == 0)
                    called0 = called;
                else
                    CHECK(called == called0, "set of called bodies depends on cuts or interleaving");
                schedules++;
                collided += st.probes > 0;
                tot.probes += st.probes;
                tot.close += st.close;
                tot.reuse += st.reuse;
            }
        }
        printf("random: %llu accepted systems (%llu rejected for an orbit without a singleton), %llu cycles, "
               "%llu random interleavings, %llu with at least one wait, %llu waits episodes, %llu closes, %llu reuses: all checks passed\n",
               (unsigned long long)accepted, (unsigned long long)rejected, (unsigned long long)cycles,
               (unsigned long long)schedules, (unsigned long long)collided, (unsigned long long)tot.probes,
               (unsigned long long)tot.close, (unsigned long long)tot.reuse);
        return 0;
    }
    std::string mode = argv[2];
    auto blocks = parse(slurp(argv[1]));
    std::vector<System> sys;
    u64 strips = 0, singles = 0, rows = 0, exp = 0;
    for (auto& b : blocks) {
        sys.push_back(build(b));
        strips += sys.back().start.size();
        rows += sys.back().n;
        exp += sys.back().expanded;
        for (u32 w : sys.back().width) singles += w == 1;
        b.L.clear();
        b.L.shrink_to_fit();
    }
    printf("blocks %zu rows %llu expanded %llu strips %llu singletons %llu\n", blocks.size(), (unsigned long long)rows,
           (unsigned long long)exp, (unsigned long long)strips, (unsigned long long)singles);
    // block size histogram summary
    {
        std::vector<u32> ns;
        for (auto& s : sys) ns.push_back(s.n);
        std::sort(ns.begin(), ns.end());
        printf("rows per block: min %u median %u max %u; >=899000: %ld\n", ns.front(), ns[ns.size() / 2], ns.back(),
               std::count_if(ns.begin(), ns.end(), [](u32 v) { return v >= 899000; }));
    }
    // one cut per block
    Stats one;
    std::vector<u64> one_actions(sys.size());
    for (size_t b = 0; b < sys.size(); b++) {
        u64 before = one.prim + one.close + one.reuse + one.term;
        run_block(sys[b], {sys[b].primary}, 1, one, nullptr, nullptr, 0, nullptr);
        one_actions[b] = one.prim + one.close + one.reuse + one.term - before;
    }
    u64 A = one.prim + one.close + one.reuse + one.term;
    printf("one-cut: actions %llu = primitives %llu + closes %llu + reuses %llu + terminals %llu; maxstack %llu\n",
           (unsigned long long)A, (unsigned long long)one.prim, (unsigned long long)one.close,
           (unsigned long long)one.reuse, (unsigned long long)one.term, (unsigned long long)one.maxstack);
    fflush(stdout);
    if (mode == "one") return 0;
    std::vector<int> ks;
    for (int i = 3; i < argc; i++) ks.push_back(atoi(argv[i]));
    if (ks.empty()) ks = {2, 4, 8, 16, 32, 64};
    std::vector<u32> strides = {1, 4, 16, 64, 256, 1024, 4096};
    if (getenv("STRIDES")) {
        strides.clear();
        for (char* q = getenv("STRIDES"); *q;) {
            strides.push_back((u32)strtoul(q, &q, 10));
            while (*q == ',') q++;
        }
    }
    printf("k\tstride\tcuts\trounds\tslots\teff\twait%%\ttail%%\textra%%\tprobes\tmaxwait\tforeign%%\tlong4%%\tlong8%%\tlong16%%"
           "\tlong32%%\tforeign_bytes\tmaxlane\tmaxstack\tlarge_worst\tlarge_ge90\tlarge_n\tcloses\treuses\tmed_big\twaits\ttails\n");
    for (int k : ks)
        for (u32 sd : strides) {
            Stats st;
            double worst = 2;
            std::vector<double> effs;
            int ge90 = 0, nlarge = 0;
            for (size_t b = 0; b < sys.size(); b++) {
                auto cuts = choose_cuts(sys[b], sd);
                st.cuts += cuts.size();
                double e;
                u64 before = st.prim + st.close + st.reuse + st.term;
                run_block(sys[b], cuts, k, st, nullptr, &e, one_actions[b], nullptr);
                u64 got = st.prim + st.close + st.reuse + st.term - before;
                CHECK(got == one_actions[b] + cuts.size() - 1, "actions != one-cut actions + extra terminals");
                if (sys[b].n >= 899000) {
                    nlarge++;
                    worst = std::min(worst, e);
                    effs.push_back(e);
                    ge90 += e >= 0.9;
                }
            }
            std::sort(effs.begin(), effs.end());
            double med = effs.empty() ? 0 : effs[effs.size() / 2];
            CHECK(st.prim == one.prim, "primitive total differs from one cut");
            CHECK(st.close == one.close, "close total differs from one cut");
            double slots = (double)st.slots;
            u64 succ = st.prim + st.close + st.reuse + st.term;
            double extra = (double)(succ - A);
            printf("%d\t%u\t%llu\t%llu\t%llu\t%.6f\t%.3f\t%.3f\t%.3f\t%llu\t%llu\t%.3f\t%.3f\t%.3f\t%.3f\t%.3f\t%llu\t%llu\t%llu\t%.4f\t%d\t%d\t%llu\t%llu\t%.4f\t%llu\t%llu\n",
                   k, sd, (unsigned long long)st.cuts, (unsigned long long)st.rounds, (unsigned long long)st.slots,
                   A / slots, 100 * st.wait / slots, 100 * (slots - succ - st.wait) / slots, 100 * extra / slots,
                   (unsigned long long)st.probes, (unsigned long long)st.maxwait,
                   100.0 * st.reuse_foreign / st.reuse, 100.0 * st.long_foreign[0] / st.long_reuse[0],
                   100.0 * st.long_foreign[1] / st.long_reuse[1], 100.0 * st.long_foreign[2] / st.long_reuse[2],
                   100.0 * st.long_foreign[3] / st.long_reuse[3], (unsigned long long)st.foreign_bytes,
                   (unsigned long long)st.maxlane, (unsigned long long)st.maxstack, worst, ge90, nlarge,
                   (unsigned long long)st.close, (unsigned long long)st.reuse, med, (unsigned long long)st.wait,
                   (unsigned long long)(st.slots - succ - st.wait));
            fflush(stdout);
        }
    return 0;
}

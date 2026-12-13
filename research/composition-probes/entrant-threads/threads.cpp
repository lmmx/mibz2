// Concurrent first discovery on real threads.
//
// Investigation decoder-composition--entrant-threads. The logical model of
// convergence.md (9988f73a) was reproduced exactly in abstract slots by
// ../entrant-independent-reference/ref.cpp. This program runs the same lane
// machine on real threads: strips and cuts are supplied (built outside the
// clock by the reference's own front end, included unchanged), and every
// lane writes its path straight into the final output at a supplied offset.
// A body is published by its owner with a release store; a lane reaching an
// open body spins on an acquire load; a reuse copies the published bytes out
// of the final output. Inside the clock: memo reset, thread hand-off per
// block, every primitive, close, reuse copy, wait and the per-block barrier.
//
//   threads CORPUS model K STRIDE           abstract rounds at 1 and K lanes (prediction)
//   threads CORPUS dump  ARM OUTFILE        one untimed decode written out (sha256 it)
//   threads CORPUS time  ROUNDS SEED ARMS   paired timing, arms like N,E1,E2,E4 (stride 256)
//
// Arm N is the plain serial walk from the primary (one path, no memo).
// Arm Ek is the lane machine with k threads at stride 256 (E1 = the same code on one thread).
// Arm Bk (diagnostic, added after the frozen run): k threads, each the one-lane machine on whole blocks.

#define main ref_main
#include "../entrant-independent-reference/ref.cpp"
#undef main

#include <atomic>
#include <barrier>
#include <chrono>
#include <functional>
#include <thread>
#include <immintrin.h>

using i32 = int32_t;
static const u32 STRIDE = 256;

struct Plan {           // supplied per block, outside the clock
    const System* S;
    std::vector<u32> cuts;    // rank order (the order lanes take paths)
    std::vector<u64> off;     // walk offset of each path's first byte (cycle order from the primary)
    u64 out0;                 // block's first byte in the whole output
};

struct alignas(16) AMemo {
    std::atomic<u8> st;  // 0 fresh, 1 open, 2 ready
    u32 exit;
    u64 woff;            // walk offset of the body's first byte
    u32 len;
};

// path walk offsets: cycle order from the primary, as the reference's byte check orders paths
static std::vector<u64> path_offsets(const System& S, const std::vector<u32>& cuts) {
    std::vector<std::pair<u32, u32>> cp;
    for (u32 p = 0; p < cuts.size(); p++) cp.push_back({cuts[p], p});
    std::sort(cp.begin(), cp.end());
    std::vector<u64> off(cuts.size(), ~0ull);
    std::vector<u8> isc(S.n, 0);
    for (u32 c : cuts) isc[c] = 1;
    u64 w = 0;
    u32 r = S.primary;
    do {
        if (isc[r]) {
            auto it = std::lower_bound(cp.begin(), cp.end(), std::make_pair(r, 0u));
            off[it->second] = w;
        }
        u32 s = S.strip_of[r];
        w += S.mult[s];
        r = (u32)((i64)r + S.delta[s]);
    } while (r != S.primary);
    CHECK(w == S.expanded, "walk length");
    for (u64 o : off) CHECK(o != ~0ull, "path offset");
    return off;
}

// The walk emits the text backwards: walk offset i is output byte E-1-i.
struct Out {
    u8* base;  // block's first output byte
    u64 E;     // block's expanded length
    inline void put(u64 w, u8 c, u32 m) {  // m copies at walk offsets w..w+m-1
        if (m) memset(base + (E - w - m), c, m);
    }
    inline void copy(u64 wdst, u64 wsrc, u32 len) {
        if (len) memcpy(base + (E - wdst - len), base + (E - wsrc - len), len);
    }
};

struct TFrame {
    u32 D, disp, w;
    u64 bstart;
};

struct LaneStats {
    u64 waits = 0, spins = 0, reuses = 0, reuse_bytes = 0, opens = 0;
};

// one lane: take paths from `next` until none remain
static void lane_run(const Plan& P, AMemo* memo, const std::vector<u8>& iscut, std::atomic<u32>& next, Out o,
                     LaneStats& ls, std::vector<TFrame>& stk) {
    const System& S = *P.S;
    const u32* strip_of = S.strip_of.data();
    const u32* start = S.start.data();
    const u32* width = S.width.data();
    const i64* delta = S.delta.data();
    const u8* letter = S.letter.data();
    const u32* mult = S.mult.data();
    const u32 np = (u32)P.cuts.size();
    for (;;) {
        u32 p = next.fetch_add(1, std::memory_order_relaxed);
        if (p >= np) return;
        u32 c = P.cuts[p];
        u32 s = strip_of[c];
        u64 w = P.off[p];
        o.put(w, letter[s], mult[s]);
        w += mult[s];
        u32 x = (u32)((i64)c + delta[s]), wd = 1;
        stk.clear();
        for (;;) {
            s = strip_of[x];
            if ((u64)x + wd > (u64)start[s] + width[s]) {  // close
                TFrame f = stk.back();
                stk.pop_back();
                AMemo& m = memo[f.D];
                m.exit = x;
                m.woff = f.bstart;
                m.len = (u32)(w - f.bstart);
                m.st.store(2, std::memory_order_release);
                x += f.disp;
                wd = f.w;
                continue;
            }
            if (iscut[s]) break;  // terminal
            if (width[s] == wd) {  // primitive
                o.put(w, letter[s], mult[s]);
                w += mult[s];
                x = (u32)((i64)x + delta[s]);
                continue;
            }
            AMemo& m = memo[s];
            u8 st = m.st.load(std::memory_order_acquire);
            if (st == 0) {
                u8 z = 0;
                if (m.st.compare_exchange_strong(z, 1, std::memory_order_acq_rel, std::memory_order_acquire)) {
                    stk.push_back({s, x - start[s], wd, w});
                    ls.opens++;
                    wd = width[s];
                    o.put(w, letter[s], mult[s]);
                    w += mult[s];
                    x = (u32)((i64)start[s] + delta[s]);
                    continue;
                }
                st = z;
            }
            if (st == 1) {
                ls.waits++;
                while ((st = m.st.load(std::memory_order_acquire)) == 1) {
                    _mm_pause();
                    ls.spins++;
                }
            }
            // ready: reuse
            u32 disp = x - start[s];
            o.copy(w, m.woff, m.len);
            w += m.len;
            ls.reuses++;
            ls.reuse_bytes += m.len;
            x = m.exit + disp;
        }
    }
}

// plain serial walk from the primary: the whole block as one path, no memo
static void naive_block(const Plan& P, Out o) {
    const System& S = *P.S;
    const u32* strip_of = S.strip_of.data();
    const i64* delta = S.delta.data();
    const u8* letter = S.letter.data();
    const u32* mult = S.mult.data();
    u64 w = 0;
    u32 r = S.primary;
    do {
        u32 s = strip_of[r];
        o.put(w, letter[s], mult[s]);
        w += mult[s];
        r = (u32)((i64)r + delta[s]);
    } while (r != S.primary);
}


// ---------------------------------------------------------------- attempt 2: interleaved lanes on one thread
// Strip records packed (supplied with the strips, outside the clock); cut flag folded in.
struct alignas(16) Rec {
    u32 start, width;
    i32 delta;
    u32 ml;  // mult << 9 | cut << 8 | letter
};
struct PMemo {
    u32 exit, len;
    u64 woff;
    u32 st;
};
struct ILane {
    u32 busy = 0, phase = 0, x = 0, wd = 1, s = 0;
    u64 w = 0;
    std::vector<TFrame> stk;
};
static inline void emit(Out& o, u64& w, u32 ml) {
    u32 m = ml >> 9;
    u8 c = (u8)ml;
    if (m == 1)
        o.base[o.E - w - 1] = c;
    else if (m)
        memset(o.base + (o.E - w - m), c, m);
    w += m;
}
// one block, K lanes round-robin in lockstep rounds; returns rounds
static u64 interleaved_block(const Plan& P, const Rec* rec, PMemo* memo, std::vector<ILane>& L, Out o) {
    const u32* strip_of = P.S->strip_of.data();
    const u32 np = (u32)P.cuts.size();
    u32 next = 0, done = 0;
    const int K = (int)L.size();
    u64 rounds = 0;
    for (auto& ln : L) ln.busy = 0;
    while (done < np) {
        rounds++;
        for (int i = 0; i < K; i++) {
            ILane& ln = L[i];
            if (!ln.busy) {
                if (next >= np) continue;
                u32 p = next++;
                u32 c = P.cuts[p];
                const Rec& r = rec[strip_of[c]];
                ln.w = P.off[p];
                emit(o, ln.w, r.ml);
                ln.x = (u32)((i64)c + r.delta);
                ln.wd = 1;
                ln.stk.clear();
                ln.busy = 1;
                ln.phase = 0;
                __builtin_prefetch(&strip_of[ln.x]);
                continue;
            }
            if (ln.phase == 0) {
                ln.s = strip_of[ln.x];
                __builtin_prefetch(&rec[ln.s]);
                __builtin_prefetch(&memo[ln.s]);
                ln.phase = 1;
                continue;
            }
            const Rec r = rec[ln.s];
            const u32 x = ln.x;
            if ((u64)x + ln.wd > (u64)r.start + r.width) {  // close
                TFrame f = ln.stk.back();
                ln.stk.pop_back();
                PMemo& m = memo[f.D];
                m.exit = x;
                m.woff = f.bstart;
                m.len = (u32)(ln.w - f.bstart);
                m.st = 2;
                ln.x = x + f.disp;
                ln.wd = f.w;
            } else if (r.ml & 256) {  // terminal
                ln.busy = 0;
                done++;
                continue;
            } else if (r.width == ln.wd) {  // primitive
                emit(o, ln.w, r.ml);
                ln.x = (u32)((i64)x + r.delta);
            } else {
                PMemo& m = memo[ln.s];
                if (m.st == 0) {  // open
                    ln.stk.push_back({ln.s, x - r.start, ln.wd, ln.w});
                    m.st = 1;
                    ln.wd = r.width;
                    emit(o, ln.w, r.ml);
                    ln.x = (u32)((i64)r.start + r.delta);
                } else if (m.st == 1) {
                    continue;  // wait one round (another lane of this thread owns the body)
                } else {       // reuse
                    o.copy(ln.w, m.woff, m.len);
                    ln.w += m.len;
                    ln.x = m.exit + (x - r.start);
                }
            }
            ln.phase = 0;
            __builtin_prefetch(&strip_of[ln.x]);
        }
    }
    return rounds;
}

// ---------------------------------------------------------------- attempt 3: threads x interleaved lanes
// As interleaved_block, but lanes of several threads share one block: paths from an atomic counter,
// bodies opened by CAS and published by a release store; a lane meeting an open body yields one round.
static void interleaved_mt(const Plan& P, const Rec* rec, AMemo* memo, std::vector<ILane>& L, std::atomic<u32>& next,
                           Out o, u64& idle_rounds) {
    const u32* strip_of = P.S->strip_of.data();
    const u32 np = (u32)P.cuts.size();
    const int K = (int)L.size();
    for (auto& ln : L) ln.busy = 0;
    bool more = true;
    for (;;) {
        int busy = 0, acted = 0;
        for (int i = 0; i < K; i++) {
            ILane& ln = L[i];
            if (!ln.busy) {
                if (!more) continue;
                u32 p = next.fetch_add(1, std::memory_order_relaxed);
                if (p >= np) {
                    more = false;
                    continue;
                }
                u32 c = P.cuts[p];
                const Rec& r = rec[strip_of[c]];
                ln.w = P.off[p];
                emit(o, ln.w, r.ml);
                ln.x = (u32)((i64)c + r.delta);
                ln.wd = 1;
                ln.stk.clear();
                ln.busy = 1;
                ln.phase = 0;
                busy++, acted++;
                __builtin_prefetch(&strip_of[ln.x]);
                continue;
            }
            busy++;
            if (ln.phase == 0) {
                ln.s = strip_of[ln.x];
                __builtin_prefetch(&rec[ln.s]);
                __builtin_prefetch(&memo[ln.s]);
                ln.phase = 1;
                acted++;
                continue;
            }
            const Rec r = rec[ln.s];
            const u32 x = ln.x;
            if ((u64)x + ln.wd > (u64)r.start + r.width) {  // close
                TFrame f = ln.stk.back();
                ln.stk.pop_back();
                AMemo& m = memo[f.D];
                m.exit = x;
                m.woff = f.bstart;
                m.len = (u32)(ln.w - f.bstart);
                m.st.store(2, std::memory_order_release);
                ln.x = x + f.disp;
                ln.wd = f.w;
            } else if (r.ml & 256) {  // terminal
                ln.busy = 0;
                acted++;
                continue;
            } else if (r.width == ln.wd) {  // primitive
                emit(o, ln.w, r.ml);
                ln.x = (u32)((i64)x + r.delta);
            } else {
                AMemo& m = memo[ln.s];
                u8 st = m.st.load(std::memory_order_acquire);
                if (st == 0) {
                    u8 z = 0;
                    if (m.st.compare_exchange_strong(z, 1, std::memory_order_acq_rel, std::memory_order_acquire)) {
                        ln.stk.push_back({ln.s, x - r.start, ln.wd, ln.w});
                        ln.wd = r.width;
                        emit(o, ln.w, r.ml);
                        ln.x = (u32)((i64)r.start + r.delta);
                        ln.phase = 0;
                        acted++;
                        __builtin_prefetch(&strip_of[ln.x]);
                        continue;
                    }
                    st = z;
                }
                if (st == 1) continue;  // open elsewhere: yield one round
                o.copy(ln.w, m.woff, m.len);  // ready: reuse
                ln.w += m.len;
                ln.x = m.exit + (x - r.start);
            }
            ln.phase = 0;
            acted++;
            __builtin_prefetch(&strip_of[ln.x]);
        }
        if (!busy && !more) return;
        if (!acted) {
            idle_rounds++;
            _mm_pause();
        }
    }
}

// ---------------------------------------------------------------- attempt 4: acquisition-charged from L
// Inside the clock, per block, given only L and the primary: strips from L-runs (primary peeled)
// with deltas by C + rank, cuts (every 256th singleton plus the primary), K interleaved lanes
// emitting raw L letters (pre-RLE1, one byte per row) into private arenas, paths chained by
// their terminal cut, and a reversing gather into the block's pre-RLE1 text.
struct LBlock {
    std::vector<u8> L;
    u32 primary, crc;
};
struct AcqScratch {
    std::vector<u32> strip_of, cut_path, path_strip, path_term, path_lane, order;
    std::vector<u64> path_off, path_len;
    std::vector<Rec> rec;
    std::vector<PMemo> memo;
    std::vector<std::vector<u8>> arena;
    std::vector<u64> cur;
};
struct ALane {
    u32 busy = 0, phase = 0, x = 0, wd = 1, s = 0, p = 0;
    std::vector<TFrame> stk;
};
static u64 g_phase_ns[3];  // strips+cuts, lanes, chain+gather (summed over blocks)
static inline u64 now_ns() {
    return (u64)std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();
}
// returns rounds; writes the block's pre-RLE1 text (forward) into out[0..n)
static u64 acquire_and_expand(const LBlock& B, int K, AcqScratch& A, u8* out) {
    u64 ph0 = now_ns();
    const u8* L = B.L.data();
    const u32 n = (u32)B.L.size();
    u32 C[257] = {0};
    for (u32 r = 0; r < n; r++) C[L[r] + 1]++;
    for (int i = 0; i < 256; i++) C[i + 1] += C[i];
    u32 cnt[256];
    for (int i = 0; i < 256; i++) cnt[i] = C[i];
    A.strip_of.resize(n);
    A.rec.clear();
    A.path_strip.clear();
    u64 singles = 0;
    for (u32 r = 0; r < n; r++) {
        u8 c = L[r];
        if (r == 0 || r == B.primary || r - 1 == B.primary || c != L[r - 1]) {
            if (!A.rec.empty() && A.rec.back().width == 1) {  // close previous strip: cut choice
                u32 sid = (u32)A.rec.size() - 1;
                if (singles % STRIDE == 0 || A.rec.back().start == B.primary) {
                    A.rec.back().ml |= 256;
                    A.path_strip.push_back(sid);
                }
                singles++;
            }
            A.rec.push_back({r, 0, (i32)((i64)cnt[c] - (i64)r), (1u << 9) | c});
        }
        cnt[c]++;
        A.rec.back().width++;
        A.strip_of[r] = (u32)A.rec.size() - 1;
    }
    if (A.rec.back().width == 1) {
        u32 sid = (u32)A.rec.size() - 1;
        if (singles % STRIDE == 0 || A.rec.back().start == B.primary) {
            A.rec.back().ml |= 256;
            A.path_strip.push_back(sid);
        }
    }
    const u32 ns = (u32)A.rec.size(), np = (u32)A.path_strip.size();
    A.cut_path.resize(ns);
    for (u32 p = 0; p < np; p++) A.cut_path[A.path_strip[p]] = p;
    A.memo.resize(ns);
    memset((void*)A.memo.data(), 0, sizeof(PMemo) * ns);
    A.path_term.resize(np);
    A.path_lane.resize(np);
    A.path_off.resize(np);
    A.path_len.resize(np);
    A.arena.resize(K);
    A.cur.assign(K, 0);
    for (auto& a : A.arena)
        if (a.size() < n) a.resize(n);
    std::vector<ALane> Ln(K);
    u64 ph1 = now_ns();
    const u32* strip_of = A.strip_of.data();
    const Rec* rec = A.rec.data();
    PMemo* memo = A.memo.data();
    u32 next = 0, done = 0;
    u64 rounds = 0;
    while (done < np) {
        rounds++;
        for (int i = 0; i < K; i++) {
            ALane& ln = Ln[i];
            u8* ar = A.arena[i].data();
            u64& w = A.cur[i];
            if (!ln.busy) {
                if (next >= np) continue;
                u32 p = next++;
                u32 s = A.path_strip[p];
                const Rec& r = rec[s];
                A.path_lane[p] = i;
                A.path_off[p] = w;
                ar[w++] = (u8)r.ml;
                ln.x = (u32)((i64)r.start + r.delta);
                ln.wd = 1;
                ln.p = p;
                ln.stk.clear();
                ln.busy = 1;
                ln.phase = 0;
                __builtin_prefetch(&strip_of[ln.x]);
                continue;
            }
            if (ln.phase == 0) {
                ln.s = strip_of[ln.x];
                __builtin_prefetch(&rec[ln.s]);
                __builtin_prefetch(&memo[ln.s]);
                ln.phase = 1;
                continue;
            }
            const Rec r = rec[ln.s];
            const u32 x = ln.x;
            if ((u64)x + ln.wd > (u64)r.start + r.width) {  // close
                TFrame f = ln.stk.back();
                ln.stk.pop_back();
                PMemo& m = memo[f.D];
                m.exit = x;
                m.woff = f.bstart | ((u64)i << 40);
                m.len = (u32)(w - f.bstart);
                m.st = 2;
                ln.x = x + f.disp;
                ln.wd = f.w;
            } else if (r.ml & 256) {  // terminal: record the successor path
                A.path_term[ln.p] = A.cut_path[ln.s];
                A.path_len[ln.p] = w - A.path_off[ln.p];
                ln.busy = 0;
                done++;
                continue;
            } else if (r.width == ln.wd) {  // primitive
                ar[w++] = (u8)r.ml;
                ln.x = (u32)((i64)x + r.delta);
            } else {
                PMemo& m = memo[ln.s];
                if (m.st == 0) {
                    ln.stk.push_back({ln.s, x - r.start, ln.wd, w});
                    m.st = 1;
                    ln.wd = r.width;
                    ar[w++] = (u8)r.ml;
                    ln.x = (u32)((i64)r.start + r.delta);
                } else if (m.st == 1) {
                    continue;
                } else {
                    const u8* src = A.arena[m.woff >> 40].data() + (m.woff & ((1ull << 40) - 1));
                    memcpy(ar + w, src, m.len);
                    w += m.len;
                    ln.x = m.exit + (x - r.start);
                }
            }
            ln.phase = 0;
            __builtin_prefetch(&strip_of[ln.x]);
        }
    }
    u64 ph2 = now_ns();
    // chain from the primary's path in cycle order; walk order is reversed text
    u32 p0 = A.cut_path[strip_of[B.primary]];
    u64 e = n;
    u32 p = p0, seen = 0;
    do {
        const u8* src = A.arena[A.path_lane[p]].data() + A.path_off[p];
        u64 len = A.path_len[p];
        u8* dst = out + e - len;
        for (u64 j = 0; j < len; j++) dst[len - 1 - j] = src[j];
        e -= len;
        p = A.path_term[p];
        seen++;
    } while (p != p0);
    CHECK(e == 0 && seen == np, "paths do not tile the block");
    u64 ph3 = now_ns();
    g_phase_ns[0] += ph1 - ph0, g_phase_ns[1] += ph2 - ph1, g_phase_ns[2] += ph3 - ph2;
    return rounds;
}
// RLE1 + CRC of a pre-RLE1 block (outside the clock: correctness only)
static u32 rle1_crc(const u8* t, u32 n) {
    u32 c = 0xffffffffu;
    int run = 0, prev = -1;
    for (u32 k = 0; k < n; k++) {
        if (run == 4) {
            for (u32 m = 0; m < t[k]; m++) c = crc_upd(c, (u8)prev);
            run = 0;
            prev = -1;
            continue;
        }
        c = crc_upd(c, t[k]);
        if ((int)t[k] == prev) run++;
        else run = 1, prev = t[k];
    }
    return ~c;
}
static int acq_main(int argc, char** argv) {
    // threads LFILE acq ROUNDS_IN_PROCESS K   (prints one ns line per in-process repetition)
    std::vector<u8> f = slurp(argv[1]);
    std::vector<LBlock> bl;
    size_t q = 4;
    u32 nb;
    memcpy(&nb, f.data(), 4);
    u64 maxn = 0;
    for (u32 i = 0; i < nb; i++) {
        u32 h[3];
        memcpy(h, f.data() + q, 12);
        q += 12;
        bl.push_back({std::vector<u8>(f.begin() + q, f.begin() + q + h[0]), h[1], h[2]});
        q += h[0];
        maxn = std::max<u64>(maxn, h[0]);
    }
    int reps = atoi(argv[3]), K = atoi(argv[4]);
    std::vector<u8> out(maxn * bl.size());  // pre-RLE1 text of every block, one region each
    AcqScratch A;
    std::vector<u64> base(bl.size());
    u64 tot = 0;
    for (size_t i = 0; i < bl.size(); i++) base[i] = tot, tot += bl[i].L.size();
    out.resize(tot);
    for (int r = 0; r <= reps; r++) {
        g_phase_ns[0] = g_phase_ns[1] = g_phase_ns[2] = 0;
        auto t0 = std::chrono::steady_clock::now();
        u64 rounds = 0;
        for (size_t i = 0; i < bl.size(); i++) rounds += acquire_and_expand(bl[i], K, A, out.data() + base[i]);
        auto t1 = std::chrono::steady_clock::now();
        for (size_t i = 0; i < bl.size(); i++)
            CHECK(rle1_crc(out.data() + base[i], (u32)bl[i].L.size()) == bl[i].crc, "block CRC (acquired lanes)");
        if (r > 0)  // r == 0 is the warm-up
            printf("acq K=%d ns %lld rounds %llu strips_ns %llu lanes_ns %llu gather_ns %llu\n", K,
                   (long long)std::chrono::duration_cast<std::chrono::nanoseconds>(t1 - t0).count(),
                   (unsigned long long)rounds, (unsigned long long)g_phase_ns[0], (unsigned long long)g_phase_ns[1],
                   (unsigned long long)g_phase_ns[2]);
    }
    return 0;
}

struct Runner {
    std::vector<Plan>& plans;
    std::vector<std::vector<u8>> iscut;
    std::vector<u8>& out;
    size_t maxstrips = 0;
    std::vector<std::vector<Rec>> recs;
    u64 last_rounds = 0;
    Runner(std::vector<Plan>& p, std::vector<u8>& o) : plans(p), out(o) {
        for (auto& P : plans) {
            const System& S = *P.S;
            iscut.emplace_back(S.start.size(), 0);
            for (u32 c : P.cuts) iscut.back()[S.strip_of[c]] = 1;
            maxstrips = std::max(maxstrips, S.start.size());
            recs.emplace_back(S.start.size());
            for (size_t i = 0; i < S.start.size(); i++) {
                CHECK(S.mult[i] < (1u << 23) && S.delta[i] == (i32)S.delta[i], "record packing");
                recs.back()[i] = {S.start[i], S.width[i], (i32)S.delta[i],
                                  (S.mult[i] << 9) | ((u32)iscut.back()[i] << 8) | S.letter[i]};
            }
        }
    }
    // returns ns; arm k=0 is the naive walk
    u64 run(int k, LaneStats& tot) {
        auto t0 = std::chrono::steady_clock::now();
        if (k == 0) {
            for (auto& P : plans) naive_block(P, Out{out.data() + P.out0, P.S->expanded});
        } else if (k > 100000) {  // attempt 3: MtxK (same block shared) or QtxK (whole blocks per thread), t threads x K lanes
            bool shared = (k / 100000) == 1;
            int nt = (k / 1000) % 100, K = k % 1000;
            std::vector<AMemo> memo(shared ? maxstrips : 0);
            std::atomic<u32> next{0};
            std::atomic<size_t> nb{0};
            size_t b = 0;
            std::vector<u64> idle(nt, 0);
            std::barrier sync(nt, [&]() noexcept {
                b++;
                if (b < plans.size()) {
                    memset((void*)memo.data(), 0, sizeof(AMemo) * plans[b].S->start.size());
                    next.store(0, std::memory_order_relaxed);
                }
            });
            if (shared) memset((void*)memo.data(), 0, sizeof(AMemo) * plans[0].S->start.size());
            auto body = [&](int li) {
                std::vector<ILane> L(K);
                if (shared) {
                    for (;;) {
                        size_t mine = b;
                        if (mine >= plans.size()) return;
                        const Plan& P = plans[mine];
                        interleaved_mt(P, recs[mine].data(), memo.data(), L, next, Out{out.data() + P.out0, P.S->expanded}, idle[li]);
                        sync.arrive_and_wait();
                    }
                } else {
                    std::vector<PMemo> pm(maxstrips);
                    for (;;) {
                        size_t bb = nb.fetch_add(1, std::memory_order_relaxed);
                        if (bb >= plans.size()) return;
                        const Plan& P = plans[bb];
                        memset((void*)pm.data(), 0, sizeof(PMemo) * P.S->start.size());
                        interleaved_block(P, recs[bb].data(), pm.data(), L, Out{out.data() + P.out0, P.S->expanded});
                    }
                }
            };
            std::vector<std::thread> th;
            for (int li = 1; li < nt; li++) th.emplace_back(body, li);
            body(0);
            for (auto& t : th) t.join();
            tot.spins = 0;
            for (u64 v : idle) tot.spins += v;
        } else if (k > 1000) {  // attempt 2, IK: K interleaved lanes on one thread
            std::vector<PMemo> memo(maxstrips);
            std::vector<ILane> L(k - 1000);
            u64 rounds = 0;
            for (size_t b = 0; b < plans.size(); b++) {
                const Plan& P = plans[b];
                memset((void*)memo.data(), 0, sizeof(PMemo) * P.S->start.size());
                rounds += interleaved_block(P, recs[b].data(), memo.data(), L, Out{out.data() + P.out0, P.S->expanded});
            }
            last_rounds = rounds;
        } else if (k < 0) {  // diagnostic Bk: k threads, each one lane on whole blocks (no sharing inside a block)
            int nt = -k;
            std::atomic<size_t> nb{0};
            std::vector<LaneStats> ls(nt);
            auto body = [&](int li) {
                std::vector<AMemo> memo(maxstrips);
                std::vector<TFrame> stk;
                stk.reserve(64);
                for (;;) {
                    size_t b = nb.fetch_add(1, std::memory_order_relaxed);
                    if (b >= plans.size()) return;
                    const Plan& P = plans[b];
                    memset((void*)memo.data(), 0, sizeof(AMemo) * P.S->start.size());
                    std::atomic<u32> next{0};
                    lane_run(P, memo.data(), iscut[b], next, Out{out.data() + P.out0, P.S->expanded}, ls[li], stk);
                }
            };
            std::vector<std::thread> th;
            for (int li = 1; li < nt; li++) th.emplace_back(body, li);
            body(0);
            for (auto& t : th) t.join();
        } else {
            std::vector<AMemo> memo(maxstrips);
            std::atomic<u32> next{0};
            std::vector<LaneStats> ls(k);
            size_t b = 0;
            std::barrier sync(k, [&]() noexcept {
                b++;
                if (b < plans.size()) {
                    memset((void*)memo.data(), 0, sizeof(AMemo) * plans[b].S->start.size());
                    next.store(0, std::memory_order_relaxed);
                }
            });
            memset((void*)memo.data(), 0, sizeof(AMemo) * plans[0].S->start.size());
            auto body = [&](int li) {
                std::vector<TFrame> stk;
                stk.reserve(64);
                for (;;) {
                    size_t mine = b;
                    if (mine >= plans.size()) return;
                    const Plan& P = plans[mine];
                    lane_run(P, memo.data(), iscut[mine], next, Out{out.data() + P.out0, P.S->expanded}, ls[li], stk);
                    sync.arrive_and_wait();
                }
            };
            std::vector<std::thread> th;
            for (int li = 1; li < k; li++) th.emplace_back(body, li);
            body(0);
            for (auto& t : th) t.join();
            for (auto& l : ls) {
                tot.waits += l.waits, tot.spins += l.spins, tot.reuses += l.reuses;
                tot.reuse_bytes += l.reuse_bytes, tot.opens += l.opens;
            }
        }
        auto t1 = std::chrono::steady_clock::now();
        return (u64)std::chrono::duration_cast<std::chrono::nanoseconds>(t1 - t0).count();
    }
    void verify() {  // every block CRC from the output, outside the clock
        for (auto& P : plans) {
            u32 c = 0xffffffffu;
            const u8* q = out.data() + P.out0;
            for (u64 i = 0; i < P.S->expanded; i++) c = crc_upd(c, q[i]);
            CHECK(~c == P.S->crc, "block CRC from the threaded output");
        }
    }
};

static int arm_k(const std::string& a) {
    if (a == "N") return 0;
    if (a.size() >= 2 && a[0] == 'B') return -atoi(a.c_str() + 1);
    if (a.size() >= 2 && a[0] == 'I') return 1000 + atoi(a.c_str() + 1);
    if (a.size() >= 4 && (a[0] == 'M' || a[0] == 'Q')) {  // M4x8: 4 threads x 8 lanes on one block; Q4x8: whole blocks
        int t = atoi(a.c_str() + 1), K = atoi(strchr(a.c_str(), 'x') + 1);
        return (a[0] == 'M' ? 100000 : 200000) + t * 1000 + K;
    }
    CHECK(a.size() >= 2 && a[0] == 'E', "arm");
    return atoi(a.c_str() + 1);
}

int main(int argc, char** argv) {
    crc_init();
    if (argc < 3) die("usage: threads CORPUS model|dump|time ...");
    std::string mode = argv[2];
    if (mode == "acq") return acq_main(argc, argv);
    auto t0 = std::chrono::steady_clock::now();
    auto blocks = parse(slurp(argv[1]));
    if (mode == "dumpL") {  // every block's L, primary and stored CRC, for attempt 4 and its comparator
        FILE* f = fopen(argv[3], "wb");
        u32 nb = (u32)blocks.size();
        fwrite(&nb, 4, 1, f);
        for (auto& b : blocks) {
            u32 h[3] = {(u32)b.L.size(), b.primary, b.crc};
            fwrite(h, 4, 3, f);
            fwrite(b.L.data(), 1, b.L.size(), f);
        }
        fclose(f);
        return 0;
    }
    std::vector<System> sys;
    sys.reserve(blocks.size());
    for (auto& b : blocks) {
        sys.push_back(build(b));
        b.L.clear();
        b.L.shrink_to_fit();
    }
    std::vector<Plan> plans(sys.size());
    u64 total = 0, paths = 0;
    for (size_t b = 0; b < sys.size(); b++) {
        plans[b].S = &sys[b];
        plans[b].cuts = choose_cuts(sys[b], STRIDE);
        plans[b].off = path_offsets(sys[b], plans[b].cuts);
        plans[b].out0 = total;
        total += sys[b].expanded;
        paths += plans[b].cuts.size();
    }
    auto t1 = std::chrono::steady_clock::now();
    fprintf(stderr, "supplied: %zu blocks, %llu bytes, %llu paths at stride %u, prep %.1f s (untimed)\n", sys.size(),
            (unsigned long long)total, (unsigned long long)paths, STRIDE,
            std::chrono::duration<double>(t1 - t0).count());
    if (mode == "model") {
        int k = atoi(argv[3]);
        u32 sd = (u32)atoi(argv[4]);
        for (int kk : {1, k}) {
            Stats st;
            for (auto& S : sys) run_block(S, choose_cuts(S, sd), kk, st, nullptr, nullptr, 0, nullptr);
            printf("model k=%d stride=%u rounds %llu slots %llu waits %llu prims %llu closes %llu reuses %llu\n", kk, sd,
                   (unsigned long long)st.rounds, (unsigned long long)st.slots, (unsigned long long)st.wait,
                   (unsigned long long)st.prim, (unsigned long long)st.close, (unsigned long long)st.reuse);
        }
        return 0;
    }
    std::vector<u8> out(total);
    Runner R(plans, out);
    if (mode == "dump") {
        LaneStats ls;
        u64 ns = R.run(arm_k(argv[3]), ls);
        R.verify();
        FILE* f = fopen(argv[4], "wb");
        CHECK(f && fwrite(out.data(), 1, out.size(), f) == out.size(), "write output");
        fclose(f);
        printf("dump %s: rounds %llu\n", argv[3], (unsigned long long)R.last_rounds);
        printf("dump %s: %.3f ms, every block CRC checked; waits %llu spins %llu opens %llu reuses %llu reuse_bytes %llu\n",
               argv[3], ns / 1e6, (unsigned long long)ls.waits, (unsigned long long)ls.spins,
               (unsigned long long)ls.opens, (unsigned long long)ls.reuses, (unsigned long long)ls.reuse_bytes);
        return 0;
    }
    CHECK(mode == "time" && argc >= 6, "time ROUNDS SEED ARMS");
    int rounds = atoi(argv[3]);
    std::mt19937_64 rng(strtoull(argv[4], 0, 10));
    std::vector<std::string> arms;
    for (char* q = argv[5]; *q;) {
        char* e = strchr(q, ',');
        arms.push_back(e ? std::string(q, e) : std::string(q));
        if (!e) break;
        q = e + 1;
    }
    // warm each arm once, untimed, and verify it
    for (auto& a : arms) {
        LaneStats ls;
        memset(out.data(), 0, out.size());
        R.run(arm_k(a), ls);
        R.verify();
    }
    printf("round\tpos\tarm\tns\twaits\tspins\treuse_bytes\n");
    for (int r = 0; r < rounds; r++) {
        std::vector<std::string> ord = arms;
        std::shuffle(ord.begin(), ord.end(), rng);
        for (size_t i = 0; i < ord.size(); i++) {
            LaneStats ls;
            memset(out.data(), 0, out.size());
            u64 ns = R.run(arm_k(ord[i]), ls);
            R.verify();
            printf("%d\t%zu\t%s\t%llu\t%llu\t%llu\t%llu\n", r, i, ord[i].c_str(), (unsigned long long)ns,
                   (unsigned long long)ls.waits, (unsigned long long)ls.spins, (unsigned long long)ls.reuse_bytes);
            fflush(stdout);
        }
    }
    return 0;
}

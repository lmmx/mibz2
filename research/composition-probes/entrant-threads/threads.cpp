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

#define main ref_main
#include "../entrant-independent-reference/ref.cpp"
#undef main

#include <atomic>
#include <barrier>
#include <chrono>
#include <functional>
#include <thread>
#include <immintrin.h>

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

struct Runner {
    std::vector<Plan>& plans;
    std::vector<std::vector<u8>> iscut;
    std::vector<u8>& out;
    size_t maxstrips = 0;
    Runner(std::vector<Plan>& p, std::vector<u8>& o) : plans(p), out(o) {
        for (auto& P : plans) {
            const System& S = *P.S;
            iscut.emplace_back(S.start.size(), 0);
            for (u32 c : P.cuts) iscut.back()[S.strip_of[c]] = 1;
            maxstrips = std::max(maxstrips, S.start.size());
        }
    }
    // returns ns; arm k=0 is the naive walk
    u64 run(int k, LaneStats& tot) {
        auto t0 = std::chrono::steady_clock::now();
        if (k == 0) {
            for (auto& P : plans) naive_block(P, Out{out.data() + P.out0, P.S->expanded});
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
    CHECK(a.size() >= 2 && a[0] == 'E', "arm");
    return atoi(a.c_str() + 1);
}

int main(int argc, char** argv) {
    crc_init();
    if (argc < 3) die("usage: threads CORPUS model|dump|time ...");
    std::string mode = argv[2];
    auto t0 = std::chrono::steady_clock::now();
    auto blocks = parse(slurp(argv[1]));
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

#include "local_slices.hpp"
#include <functional>
#include <random>

using namespace local_slices;

namespace {

inline Column from_col(const Bytes& l, int p) {
    Column c;
    c.n = int(l.size());
    c.primary = p;
    for (int i = 0; i < c.n; ++i) {
        if (!i || l[i] != l[i - 1]) c.runs.push_back({i, 0, 1, l[i]});
        else ++c.runs.back().len;
    }
    std::array<int, 256> counts{};
    for (auto r : c.runs) counts[r.symbol] += r.len;
    int sum = 0;
    for (int& cnt : counts) { int o = cnt; cnt = sum; sum += o; }
    for (auto& r : c.runs) { r.dest = counts[r.symbol]; counts[r.symbol] += r.len; }
    return c;
}

inline Column encode_bwt(const Bytes& b) {
    int n = int(b.size());
    vector<int> ids(n), cur(n), r(n);
    std::iota(ids.begin(), ids.end(), 0);
    for (int i = 0; i < n; ++i) cur[i] = b[i];
    for (int h = 1; h < n; h <<= 1) {
        auto key = [&](int x) { return std::pair<int, int>{cur[x], cur[(x + h) % n]}; };
        std::stable_sort(ids.begin(), ids.end(), [&](int a, int b) { return key(a) < key(b); });
        int s = 0;
        for (int i = 0; i < n; ++i) {
            if (i && key(ids[i]) != key(ids[i - 1])) ++s;
            r[ids[i]] = s;
        }
        cur.swap(r);
        if (s == n - 1) break;
    }
    int p = 0;
    Bytes l;
    l.reserve(n);
    for (int j = 0; j < n; ++j) {
        if (!ids[j]) p = j;
        l.push_back(b[(ids[j] + n - 1) % n]);
    }
    return from_col(l, p);
}

inline Bytes read_file(const std::string& path) {
    std::ifstream f(path, std::ios::binary);
    if (!f) throw std::runtime_error("cannot open " + path);
    return Bytes(std::istreambuf_iterator<char>(f), {});
}

inline std::string block_stem(const std::string& dir, int id) {
    std::ostringstream oss;
    oss << dir << '/' << std::setw(3) << std::setfill('0') << id;
    return oss.str();
}

inline Column read_block_column(const std::string& stem) {
    auto buf = read_file(stem + ".coded");
    Reader r{buf, 80};
    return unpack(r);
}

struct StageSnap {
    int k, vertices, edges, mass;
    bool operator==(const StageSnap& o) const {
        return k == o.k && vertices == o.vertices && edges == o.edges && mass == o.mass;
    }
};

// Run all 5 arms on a synthetic Column, auditing every stage against DenseOracle
// and verifying all 5 arms produce identical K-cores at every budget k.
void audit_column_all_arms(const Column& c, int& trials, int& stages) {
    if (DenseOracle(c).period != c.n) return;
    ++trials;
    Initial init(c);
    vector<StageSnap> ref_snaps;
    Bytes ref_bytes;

    for (Arm arm : {Arm::B0_Frozen, Arm::A1_LocalWatchOnly, Arm::A2_CachedGlobal,
                    Arm::A3_LocalWatchCached, Arm::A4_LocalWatchCompactDir,
                    Arm::A5_FWatchDense, Arm::A6_FWatchSparse}) {
        Network net(init, arm);
        vector<StageSnap> snaps;
        for (int k = 1; k <= init.n; ++k) {
            if (k == 1) net.first();
            else net.sweep(k);
            if (arm == Arm::B0_Frozen) ++stages;
            audit_stage(net, c, k);
            assert(!net.closed);
            snaps.push_back({k, net.b.vertices, net.b.edges, net.b.slots});
            if (net.root() >= 0) break;
        }
        assert(net.root() > 0 && net.words.len(net.root()) == init.n);
        Bytes spelled;
        net.words.spell(net.root(), spelled);
        if (arm == Arm::B0_Frozen) {
            ref_snaps = snaps;
            ref_bytes = spelled;
        } else {
            assert(snaps == ref_snaps);
            assert(spelled == ref_bytes);
        }
    }
}

void run_synthetic_audits() {
    int trials = 0, stages = 0;

    // Exhaustive binary n = 1..9 (all marks) and ternary n = 1..6 (all marks)
    for (int alpha : {2, 3}) {
        int maxn = (alpha == 2) ? 9 : 6;
        Bytes l;
        std::function<void()> rec = [&]() {
            int n = int(l.size());
            if (n >= 1) {
                for (int p = 0; p < n; ++p) {
                    audit_column_all_arms(from_col(l, p), trials, stages);
                }
            }
            if (n < maxn) {
                for (int s = 0; s < alpha; ++s) {
                    l.push_back(Byte(s));
                    rec();
                    l.pop_back();
                }
            }
        };
        rec();
    }

    // 5000 random multi-alphabet primitive columns (both real BWTs and arbitrary primitive columns)
    std::mt19937 g(92117);
    for (int it = 0; it < 5000; ++it) {
        Bytes x;
        int m = 2 + g() % 18;
        for (int k = 1 + g() % 34; k; --k) x.insert(x.end(), 1 + g() % 8, Byte(g() % m));
        auto c = (it % 3) ? encode_bwt(x) : from_col(x, int(g() % x.size()));
        audit_column_all_arms(c, trials, stages);
    }

    // Tightness & multi-retire targeted tests: Fibonacci words (known long gap chains!)
    {
        std::string a = "a", b = "ab";
        for (int i = 0; i < 11; ++i) {
            Bytes w(b.begin(), b.end());
            audit_column_all_arms(encode_bwt(w), trials, stages);
            std::string nxt = b + a;
            a = b;
            b = nxt;
        }
    }

    // Adversarial reverse-cascade primitive BWTs: periodic with rare perturbations
    for (int rep : {16, 32, 64, 128}) {
        Bytes x;
        for (int i = 0; i < rep; ++i) {
            x.push_back(Byte(i % 2));
            x.push_back(Byte(2 + (i % 3)));
            if ((i & 7) == 0) x.push_back(Byte(5 + (i / 8) % 4));
        }
        x.push_back(Byte(9));
        audit_column_all_arms(encode_bwt(x), trials, stages);
    }

    std::cout << "AUDIT PASSED: " << trials << " primitive trials, "
              << stages << " stages across all 7 arms (100% K-core & byte agreement)" << std::endl;
}

// Explicit tightness witness check: on a real primitive BWT where a path of exact length
// k+1 drops to length k via a single smoothing retiring one chosen internal gap g_r,
// omitting g_r from the watched set fails to wake the head!
void run_tightness_witness() {
    // Find a small primitive BWT with a K=2 path that is woken by retiring g_1 vs g_2.
    std::mt19937 g(42);
    int found_slot[3] = {0, 0, 0}; // slot 1 (g_1), slot 2 (g_2) retired to trigger a K=2 cut
    for (int it = 0; it < 2000 && (!found_slot[1] || !found_slot[2]); ++it) {
        Bytes x;
        int m = 2 + g() % 5;
        for (int k = 1 + g() % 20; k; --k) x.insert(x.end(), 1 + g() % 6, Byte(g() % m));
        Column c = encode_bwt(x);
        if (DenseOracle(c).period != c.n) continue;
        Initial init(c);
        Network net(init, Arm::A1_LocalWatchOnly);
        net.first();
        if (net.root() >= 0) continue;
        // Run K=2 manually, tracking which slot index (1 or 2) retired right before a cut!
        int k = 2;
        net.wake.clear();
        net.wake_head = 0;
        for (int hi : net.alive_heads) { net.hstate[hi].in_wake = true; net.wake.push_back(hi); }
        vector<int> last_retired_slot(net.hstate.size(), 0);
        while (net.wake_head < net.wake.size()) {
            int hi = net.wake[net.wake_head++];
            auto& hs = net.hstate[hi];
            hs.in_wake = false;
            if (!hs.alive) continue;
            bool cut_now = false;
            int last_j = -1, last_t = -1;
            while (int(hs.g.size()) <= k) {
                int cur_x = hs.g.back();
                int j = net.d[0].prev(cur_x, net.b);
                auto z = net.v[j];
                int t = cur_x - z.l;
                if (net.a[1].cut(z.f + t)) { cut_now = true; last_j = j; last_t = t; break; }
                int nx = net.a[1].project(z.f + t);
                hs.g.push_back(nx);
                net.watches.set(nx, hi, net.b);
            }
            if (cut_now) {
                if (last_retired_slot[hi] == 1 && !found_slot[1]) {
                    found_slot[1] = c.n;
                    std::cout << "TIGHTNESS WITNESS (slot 1 retired -> K=2 cut): n=" << c.n
                              << " r=" << c.runs.size() << " head=" << hs.g[0] << std::endl;
                }
                if (last_retired_slot[hi] == 2 && !found_slot[2]) {
                    found_slot[2] = c.n;
                    std::cout << "TIGHTNESS WITNESS (slot 2 retired -> K=2 cut): n=" << c.n
                              << " r=" << c.runs.size() << " head=" << hs.g[0] << std::endl;
                }
                hs.alive = false;
                for (size_t r = 1; r < hs.g.size(); ++r) net.watches.remove(hs.g[r], net.b);
                net.path.clear();
                for (size_t r = 0; r + 1 < hs.g.size(); ++r) {
                    int j = net.d[0].prev(hs.g[r], net.b);
                    net.path.push_back({j, hs.g[r] - net.v[j].l, -1, -1});
                }
                net.path.push_back({last_j, last_t, -1, -1});
                net.open_path();
                // Custom glue tracking retired slot index
                while (!net.pending.empty() && !net.closed) {
                    auto e = net.pending.back(); net.pending.pop_back();
                    int i = net.d[0].get(e.l, net.b), j = net.d[1].get(e.f, net.b);
                    if (i < 0 || j < 0 || net.v[i].w != net.v[j].w) continue;
                    if (i == j) { net.closed = true; break; }
                    auto vx = net.v[i]; auto& vy = net.v[j];
                    if (vx.w > 1) {
                        net.watches.extract_open(vx.l, vx.l + vx.w, net.retired_buf, net.b);
                        for (auto [wx, whi] : net.retired_buf) {
                            auto& whs = net.hstate[whi];
                            for (size_t idx = 1; idx < whs.g.size(); ++idx) {
                                if (whs.g[idx] == wx) {
                                    if (whs.g.size() == 3) last_retired_slot[whi] = int(idx);
                                    whs.g.erase_at(idx);
                                    break;
                                }
                            }
                            if (!whs.in_wake) { whs.in_wake = true; net.wake.push_back(whi); }
                        }
                    }
                    net.d[0].update(e.l, -1, net.b); net.d[1].update(e.f, -1, net.b);
                    vy.word = net.words.pair(vy.word, vx.word); vy.f = vx.f;
                    net.d[1].update(vy.f, j, net.b); net.v[i].w = 0;
                    --net.b.edges; --net.b.vertices; net.b.slots -= vy.w; ++net.b.joined;
                    net.expose(j);
                }
            }
        }
    }
    assert(found_slot[1] && found_slot[2]);
}

// Adversarial family: compare B0 global sweep vs A1/A3 local watch on growing chains
// where cutting one connection releases the next in reverse order (inducing many waves).
void run_ladder_stress() {
    std::cout << "\n=== Adversarial / High-Wave Family (Periodic-Defect & Fibonacci Words) ===\n";
    std::cout << "family,n,r,max_k,B0_waves,B0_retries,B0_visits,B0_rank,A1_wake_repark,A1_visits,A1_watch_empty,A3_rank,A5_rank,A5_visits" << std::endl;

    // Family 1: Fibonacci words F_14..F_22
    std::string a = "a", b = "ab";
    for (int idx = 2; idx <= 22; ++idx) {
        if (idx >= 14) {
            Bytes w(b.begin(), b.end());
            Column c = encode_bwt(w);
            Initial init(c);
            Network n0(init, Arm::B0_Frozen);
            Network n1(init, Arm::A1_LocalWatchOnly);
            Network n3(init, Arm::A3_LocalWatchCached);
            Network n5(init, Arm::A5_FWatchDense);
            int max_k = 1;
            for (int k = 1; k <= init.n; ++k) {
                if (k == 1) { n0.first(); n1.first(); n3.first(); n5.first(); }
                else { n0.sweep(k); n1.sweep(k); n3.sweep(k); n5.sweep(k); }
                max_k = k;
                if (n0.root() >= 0) break;
            }
            assert(n0.root() > 0 && n1.root() > 0 && n3.root() > 0 && n5.root() > 0);
            std::cout << "fib_" << idx << ',' << c.n << ',' << c.runs.size() << ',' << max_k << ','
                      << n0.b.waves << ',' << n0.b.retry << ',' << n0.b.test << ',' << n0.b.rank << ','
                      << n1.b.wake_repark << ',' << n1.b.test << ',' << n1.b.watch_range_empty << ','
                      << n3.b.rank << ',' << n5.b.rank << ',' << n5.b.test << std::endl;
        }
        std::string nxt = b + a;
        a = b;
        b = nxt;
    }

    // Family 2: Random-perturbed periodic cascade of length ~ 1k, 4k, 16k, 64k
    for (int len : {1024, 4096, 16384, 65536}) {
        std::mt19937 g(12345 + len);
        Bytes x(len);
        for (int i = 0; i < len; ++i) {
            x[i] = Byte((i % 7 == 0) ? (g() % 4) : (i % 3));
        }
        x[len - 1] = 7;
        Column c = encode_bwt(x);
        Initial init(c);
        Network n0(init, Arm::B0_Frozen);
        Network n1(init, Arm::A1_LocalWatchOnly);
        Network n3(init, Arm::A3_LocalWatchCached);
        Network n5(init, Arm::A5_FWatchDense);
        int max_k = 1;
        for (int k = 1; k <= init.n; ++k) {
            if (k == 1) { n0.first(); n1.first(); n3.first(); n5.first(); }
            else { n0.sweep(k); n1.sweep(k); n3.sweep(k); n5.sweep(k); }
            max_k = k;
            if (n0.root() >= 0) break;
        }
        assert(n0.root() > 0 && n1.root() > 0 && n3.root() > 0 && n5.root() > 0);
        std::cout << "cascade_" << len << ',' << c.n << ',' << c.runs.size() << ',' << max_k << ','
                  << n0.b.waves << ',' << n0.b.retry << ',' << n0.b.test << ',' << n0.b.rank << ','
                  << n1.b.wake_repark << ',' << n1.b.test << ',' << n1.b.watch_range_empty << ','
                  << n3.b.rank << ',' << n5.b.rank << ',' << n5.b.test << std::endl;
    }
}

struct ArmAgg {
    long long blocks = 0, total_n = 0, total_r = 0;
    long long opened = 0, price = 0, smooth = 0;
    long long waves = 0, retry = 0, visits = 0, scans = 0;
    long long rank = 0, rank_coincide = 0, rank_expose = 0, rank_first = 0, rank_trace = 0, rank_open = 0;
    long long single_strip_trace = 0;
    long long offered = 0, duplicate = 0, multi = 0;
    long long finds = 0, probes = 0, advance_finds = 0, open_finds = 0;
    long long smooth_k1 = 0, smooth_k2p_w1 = 0, smooth_k2p_wgt1 = 0;
    long long watch_insert = 0, watch_remove = 0, watch_hits = 0;
    long long watch_range_calls = 0, watch_range_empty = 0, watch_range_probes = 0;
    long long wake_pops = 0, wake_cut = 0, wake_repark = 0;
    long long watch_map_probes = 0, dir_map_probes = 0;
    int max_peak_watches = 0;
    size_t max_dir_bytes = 0, max_watch_bytes = 0;
    double init_ms = 0, k1_ms = 0, k2p_ms = 0, spell_ms = 0;
    int max_block_waves = 0, max_block_waves_id = -1;
};

void run_wikidata(const std::string& dir, int nblocks, const std::string& out_dir) {
    using clk = std::chrono::steady_clock;
    auto ms = [](auto dt) { return std::chrono::duration<double, std::milli>(dt).count(); };

    // Load all blocks first so I/O is excluded from CPU timing.
    vector<Column> cols(nblocks);
    vector<Bytes> refs(nblocks);
    for (int i = 0; i < nblocks; ++i) {
        auto st = block_stem(dir, i);
        cols[i] = read_block_column(st);
        refs[i] = read_file(st + ".block");
    }

    std::array<Arm, 7> arms = {
        Arm::B0_Frozen, Arm::A1_LocalWatchOnly, Arm::A2_CachedGlobal,
        Arm::A3_LocalWatchCached, Arm::A4_LocalWatchCompactDir,
        Arm::A5_FWatchDense, Arm::A6_FWatchSparse
    };
    constexpr int NARMS = int(arms.size());

    // Per-block reference K-core snapshots from B0
    vector<vector<StageSnap>> ref_snaps(nblocks);
    vector<int> final_k(nblocks, 0);

    // SLP handoff census aggregated over the 233 large blocks (n >= 500000)
    long long slp_blocks = 0, slp_total_n = 0;
    long long slp_total_rules = 0, slp_reachable = 0, slp_shared = 0, slp_once = 0;
    long long slp_dag_exp = 0, slp_shared_bytes = 0;
    int slp_max_depth = 0, slp_max_ref = 0;

    // Residual snapshot census at each k=1..5 on large blocks
    struct KSnapAgg {
        long long vertices = 0, edges = 0, mass = 0, rules = 0;
        long long w1_verts = 0, wgt1_verts = 0;
    };
    std::array<KSnapAgg, 6> ksnap{};

    std::ofstream per_block_csv;
    if (!out_dir.empty()) {
        per_block_csv.open(out_dir + "/per_block_arms.csv");
        per_block_csv << "arm,block,n,r,k,opened,price,smooth,waves,retries,visits,rank,"
                      << "rank_coincide,rank_expose,rank_first,rank_trace,rank_open,"
                      << "offered,duplicate,finds,probes,watch_range_calls,watch_range_empty,"
                      << "watch_range_probes,watch_hits,wake_pops,wake_cut,wake_repark,"
                      << "peak_watches,dir_bytes,watch_bytes,init_ms,k1_ms,k2p_ms,spell_ms\n";
    }

    std::array<ArmAgg, 7> agg{};
    for (int ai = 0; ai < NARMS; ++ai) {
        Arm arm = arms[ai];
        auto& ag = agg[ai];

        for (int i = 0; i < nblocks; ++i) {
            const Column& c = cols[i];
            const Bytes& ref = refs[i];
            bool is_large = (c.n >= 500000);

            auto t0 = clk::now();
            Initial init(c);
            Network net(init, arm);
            auto t1 = clk::now();

            net.first();
            auto t2 = clk::now();

            vector<StageSnap> snaps;
            snaps.push_back({1, net.b.vertices, net.b.edges, net.b.slots});

            auto record_ksnap = [&](int k) {
                if (ai == 0 && is_large) {
                    ksnap[k].vertices += net.b.vertices;
                    ksnap[k].edges += net.b.edges;
                    ksnap[k].mass += net.b.slots;
                    ksnap[k].rules += net.b.joined;
                    for (const auto& vx : net.v) {
                        if (vx.w == 1) ++ksnap[k].w1_verts;
                        else if (vx.w > 1) ++ksnap[k].wgt1_verts;
                    }
                }
            };
            record_ksnap(1);

            int maxk = 1;
            for (int k = 2; k <= 5; ++k) {
                if (net.root() >= 0) {
                    record_ksnap(k);
                    continue;
                }
                net.sweep(k);
                assert(!net.closed);
                maxk = k;
                snaps.push_back({k, net.b.vertices, net.b.edges, net.b.slots});
                record_ksnap(k);
            }
            auto t3 = clk::now();

            int root_id = net.root();
            assert(root_id > 0 && net.words.len(root_id) == c.n);

            Bytes spelled;
            spelled.reserve(c.n);
            net.words.spell(root_id, spelled);
            Bytes decoded = finish_rle1(spelled);
            uint32_t got_crc = bzip2_crc(decoded);
            auto t4 = clk::now();

            assert(decoded.size() + 4 == ref.size());
            assert(std::equal(decoded.begin(), decoded.end(), ref.begin() + 4));
            assert(got_crc == c.crc);

            if (ai == 0) {
                ref_snaps[i] = snaps;
                final_k[i] = maxk;
                if (is_large) {
                    auto sc = analyze_slp(net.words, root_id);
                    ++slp_blocks;
                    slp_total_n += c.n;
                    slp_total_rules += sc.total_rules;
                    slp_reachable += sc.reachable_rules;
                    slp_shared += sc.shared_rules;
                    slp_once += sc.once_rules;
                    slp_dag_exp += sc.dag_expansions;
                    slp_shared_bytes += sc.shared_bytes;
                    slp_max_depth = std::max(slp_max_depth, sc.max_depth);
                    slp_max_ref = std::max(slp_max_ref, sc.max_refcount);
                }
            } else {
                assert(snaps == ref_snaps[i]);
                assert(maxk == final_k[i]);
            }

            double d_init = ms(t1 - t0);
            double d_k1 = ms(t2 - t1);
            double d_k2p = ms(t3 - t2);
            double d_spell = ms(t4 - t3);

            if (per_block_csv.is_open()) {
                const auto& m = net.b;
                per_block_csv << arm_name(arm) << ',' << i << ',' << c.n << ',' << c.runs.size() << ',' << maxk << ','
                              << m.paths << ',' << m.price << ',' << m.joined << ',' << m.waves << ',' << m.retry << ','
                              << m.test << ',' << m.rank << ',' << m.rank_coincide << ',' << m.rank_expose << ','
                              << m.rank_first << ',' << m.rank_trace << ',' << m.rank_open << ','
                              << m.propose << ',' << m.again << ',' << m.finds << ',' << m.probes << ','
                              << m.watch_range_calls << ',' << m.watch_range_empty << ',' << m.watch_range_probes << ','
                              << m.watch_hits << ',' << m.wake_pops << ',' << m.wake_cut << ',' << m.wake_repark << ','
                              << m.peak_watches << ',' << m.peak_dir_bytes << ',' << m.peak_watch_bytes << ','
                              << std::fixed << std::setprecision(4) << d_init << ',' << d_k1 << ',' << d_k2p << ',' << d_spell << '\n';
            }

            if (is_large) {
                const auto& m = net.b;
                ++ag.blocks;
                ag.total_n += c.n;
                ag.total_r += int(c.runs.size());
                ag.opened += m.paths;
                ag.price += m.price;
                ag.smooth += m.joined;
                ag.waves += m.waves;
                ag.retry += m.retry;
                ag.visits += m.test;
                ag.scans += m.scans;
                ag.rank += m.rank;
                ag.rank_coincide += m.rank_coincide;
                ag.rank_expose += m.rank_expose;
                ag.rank_first += m.rank_first;
                ag.rank_trace += m.rank_trace;
                ag.rank_open += m.rank_open;
                ag.single_strip_trace += m.single_strip_trace_hits;
                ag.offered += m.propose;
                ag.duplicate += m.again;
                ag.multi += m.multi;
                ag.finds += m.finds;
                ag.probes += m.probes;
                ag.advance_finds += m.advance_finds;
                ag.open_finds += m.open_finds;
                ag.smooth_k1 += m.smooth_k1;
                ag.smooth_k2p_w1 += m.smooth_k2p_w1;
                ag.smooth_k2p_wgt1 += m.smooth_k2p_wgt1;
                ag.watch_insert += m.watch_insert;
                ag.watch_remove += m.watch_remove;
                ag.watch_hits += m.watch_hits;
                ag.watch_range_calls += m.watch_range_calls;
                ag.watch_range_empty += m.watch_range_empty;
                ag.watch_range_probes += m.watch_range_probes;
                ag.wake_pops += m.wake_pops;
                ag.wake_cut += m.wake_cut;
                ag.wake_repark += m.wake_repark;
                ag.watch_map_probes += m.watch_map_probes;
                ag.dir_map_probes += m.dir_map_probes;
                ag.max_peak_watches = std::max(ag.max_peak_watches, m.peak_watches);
                ag.max_dir_bytes = std::max(ag.max_dir_bytes, m.peak_dir_bytes);
                ag.max_watch_bytes = std::max(ag.max_watch_bytes, m.peak_watch_bytes);
                ag.init_ms += d_init;
                ag.k1_ms += d_k1;
                ag.k2p_ms += d_k2p;
                ag.spell_ms += d_spell;
                if (m.waves > ag.max_block_waves) {
                    ag.max_block_waves = m.waves;
                    ag.max_block_waves_id = i;
                }
            }
        }
    }

    std::cout << "\nALL " << nblocks << " BLOCKS VERIFIED BYTE-EXACT & CRC-EXACT ACROSS ALL " << NARMS << " ARMS!\n";
    vector<int> k5_blocks;
    std::array<int, 6> k_hist{};
    for (int i = 0; i < nblocks; ++i) {
        if (cols[i].n >= 500000) {
            ++k_hist[final_k[i]];
            if (final_k[i] == 5) k5_blocks.push_back(i);
        }
    }
    std::cout << "Large block final budgets: k=3:" << k_hist[3] << " k=4:" << k_hist[4]
              << " k=5:" << k_hist[5] << " (k=5 IDs:";
    for (int id : k5_blocks) std::cout << ' ' << id;
    std::cout << ")\n\n";

    std::cout << "=== 233 Large Blocks Summary (Operations & Failed Checks) ===\n";
    for (int ai = 0; ai < NARMS; ++ai) {
        const auto& ag = agg[ai];
        std::cout << "\n[" << arm_name(arms[ai]) << "] (" << ag.blocks << " large blocks, n=" << ag.total_n << ", r=" << ag.total_r << ")\n"
                  << "  opened=" << ag.opened << " price=" << ag.price << " smooth=" << ag.smooth
                  << " (k1=" << ag.smooth_k1 << ", k2+_w1=" << ag.smooth_k2p_w1 << ", k2+_w>1=" << ag.smooth_k2p_wgt1 << ")\n"
                  << "  waves=" << ag.waves << " (max_block=" << ag.max_block_waves << " @ blk " << ag.max_block_waves_id << ")"
                  << " retries=" << ag.retry << " visits=" << ag.visits << " scans=" << ag.scans << "\n"
                  << "  rank=" << ag.rank
                  << " (coincide=" << ag.rank_coincide << ", expose=" << ag.rank_expose
                  << ", first=" << ag.rank_first << ", trace=" << ag.rank_trace
                  << ", open=" << ag.rank_open << "; single_strip_trace=" << ag.single_strip_trace << ")\n"
                  << "  offered=" << ag.offered << " duplicate=" << ag.duplicate
                  << " finds=" << ag.finds << " (adv=" << ag.advance_finds << ", open=" << ag.open_finds << ")"
                  << " dir_probes=" << ag.probes << " dir_map_probes=" << ag.dir_map_probes << "\n"
                  << "  watch: ins=" << ag.watch_insert << " rem=" << ag.watch_remove << " hits=" << ag.watch_hits
                  << " range_calls=" << ag.watch_range_calls << " range_empty=" << ag.watch_range_empty
                  << " range_probes=" << ag.watch_range_probes << " map_probes=" << ag.watch_map_probes << "\n"
                  << "  wake: pops=" << ag.wake_pops << " cut=" << ag.wake_cut << " repark=" << ag.wake_repark
                  << " peak_watches=" << ag.max_peak_watches << "\n"
                  << "  mem(max block): dir=" << (ag.max_dir_bytes / 1024.0) << " KiB"
                  << " watch=" << (ag.max_watch_bytes / 1024.0) << " KiB\n"
                  << "  time(233 large, ms): init=" << std::fixed << std::setprecision(2) << ag.init_ms
                  << " k1=" << ag.k1_ms << " k2+=" << ag.k2p_ms << " spell+rle1+crc=" << ag.spell_ms
                  << " TOTAL=" << (ag.init_ms + ag.k1_ms + ag.k2p_ms + ag.spell_ms) << "\n";
    }

    std::cout << "\n=== Evaluator Handoff / SLP Reuse Census (233 Large Blocks, B0 exact SLP) ===\n"
              << "  total_n (BWT bytes) = " << slp_total_n << "\n"
              << "  total_rules (Book)  = " << slp_total_rules << " (" << std::fixed << std::setprecision(2)
              << double(slp_total_n) / slp_total_rules << " B/rule)\n"
              << "  reachable_rules     = " << slp_reachable << " (" << (100.0 * slp_reachable / slp_total_rules) << "% of Book)\n"
              << "  shared_rules (in>=2)= " << slp_shared << " (" << (100.0 * slp_shared / slp_reachable) << "% of reachable)\n"
              << "  once_rules (in==1)  = " << slp_once << " (" << (100.0 * slp_once / slp_reachable) << "% of reachable)\n"
              << "  dag_expansions      = " << slp_dag_exp << " (expected n-blocks = " << (slp_total_n - slp_blocks) << ")\n"
              << "  bytes_under_shared  = " << slp_shared_bytes << " (" << (100.0 * slp_shared_bytes / slp_total_n) << "% of BWT bytes)\n"
              << "  max_depth           = " << slp_max_depth << ", max_in_degree = " << slp_max_ref << "\n";

    std::cout << "\n=== Residual Static-Slice Graph by Stage (233 Large Blocks) ===\n"
              << "k,vertices,w1_verts,wgt1_verts,edges,live_slots,pct_slots,rules_so_far\n";
    for (int k = 1; k <= 5; ++k) {
        std::cout << k << ',' << ksnap[k].vertices << ',' << ksnap[k].w1_verts << ',' << ksnap[k].wgt1_verts
                  << ',' << ksnap[k].edges << ',' << ksnap[k].mass << ','
                  << std::fixed << std::setprecision(3) << (100.0 * ksnap[k].mass / slp_total_n) << "%,"
                  << ksnap[k].rules << '\n';
    }
}

void run_paired_timing(const std::string& dir, int nblocks, int rounds) {
    using clk = std::chrono::steady_clock;
    auto ms = [](auto dt) { return std::chrono::duration<double, std::milli>(dt).count(); };

    vector<Column> large_cols;
    for (int i = 0; i < nblocks; ++i) {
        Column c = read_block_column(block_stem(dir, i));
        if (c.n >= 500000) large_cols.push_back(std::move(c));
    }

    std::array<Arm, 5> arms = {
        Arm::B0_Frozen, Arm::A1_LocalWatchOnly, Arm::A2_CachedGlobal,
        Arm::A5_FWatchDense, Arm::A6_FWatchSparse
    };
    constexpr int K = int(arms.size());

    struct RoundT { double init = 0, k1 = 0, k2p = 0, spell = 0; };
    vector<std::array<RoundT, K>> res(rounds);

    // Block-interleaved across arms with rotating arm order per round to cancel VM jitter.
    for (int r = 0; r < rounds; ++r) {
        for (size_t bi = 0; bi < large_cols.size(); ++bi) {
            const Column& c = large_cols[bi];
            for (int off = 0; off < K; ++off) {
                int ai = (off + r) % K;
                auto t0 = clk::now();
                Initial init(c);
                Network net(init, arms[ai]);
                auto t1 = clk::now();
                net.first();
                auto t2 = clk::now();
                for (int k = 2; k <= 5 && net.root() < 0; ++k) net.sweep(k);
                auto t3 = clk::now();
                int root_id = net.root();
                assert(root_id > 0);
                Bytes spelled;
                spelled.reserve(c.n);
                net.words.spell(root_id, spelled);
                Bytes dec = finish_rle1(spelled);
                uint32_t got_crc = bzip2_crc(dec);
                assert(got_crc == c.crc);
                auto t4 = clk::now();

                res[r][ai].init += ms(t1 - t0);
                res[r][ai].k1 += ms(t2 - t1);
                res[r][ai].k2p += ms(t3 - t2);
                res[r][ai].spell += ms(t4 - t3);
            }
        }
    }

    auto med = [&](vector<double> v) {
        std::sort(v.begin(), v.end());
        return v[v.size() / 2];
    };

    std::cout << "\n=== Paired Block-Interleaved Timing (" << rounds << " rounds, "
              << large_cols.size() << " large blocks, median ms) ===\n";
    std::cout << "arm,init_ms,k1_ms,k2p_ms,construct_ms,spell_rle1_crc_ms,total_ms\n";
    for (int ai = 0; ai < K; ++ai) {
        vector<double> vi, vk1, vk2, vc, vs, vt;
        for (int r = 0; r < rounds; ++r) {
            auto& x = res[r][ai];
            vi.push_back(x.init);
            vk1.push_back(x.k1);
            vk2.push_back(x.k2p);
            vc.push_back(x.init + x.k1 + x.k2p);
            vs.push_back(x.spell);
            vt.push_back(x.init + x.k1 + x.k2p + x.spell);
        }
        std::cout << arm_name(arms[ai]) << ',' << std::fixed << std::setprecision(2)
                  << med(vi) << ',' << med(vk1) << ',' << med(vk2) << ','
                  << med(vc) << ',' << med(vs) << ',' << med(vt) << '\n';
    }
}

} // namespace

int main(int argc, char** argv) {
    bool do_audit = false, do_ladder = false, do_paired = false;
    std::string wiki_dir, out_dir;
    int nblocks = 431, rounds = 3;

    for (int i = 1; i < argc; ++i) {
        std::string arg = argv[i];
        if (arg == "--audit") do_audit = true;
        else if (arg == "--ladder") do_ladder = true;
        else if (arg == "--paired") do_paired = true;
        else if (arg == "--wikidata" && i + 1 < argc) wiki_dir = argv[++i];
        else if (arg == "--count" && i + 1 < argc) nblocks = std::atoi(argv[++i]);
        else if (arg == "--rounds" && i + 1 < argc) rounds = std::atoi(argv[++i]);
        else if (arg == "--out" && i + 1 < argc) out_dir = argv[++i];
        else {
            std::cerr << "Usage: " << argv[0] << " [--audit] [--ladder] [--paired] [--wikidata DIR] [--count N] [--rounds R] [--out DIR]\n";
            return 1;
        }
    }

    if (do_audit) {
        run_synthetic_audits();
        run_tightness_witness();
    }
    if (do_ladder) {
        run_ladder_stress();
    }
    if (!wiki_dir.empty() && !do_paired) {
        run_wikidata(wiki_dir, nblocks, out_dir);
    }
    if (!wiki_dir.empty() && do_paired) {
        run_paired_timing(wiki_dir, nblocks, rounds);
    }
    return 0;
}

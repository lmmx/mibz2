// Exactness audit, structural sharing census, and VM wall-clock screen on pinned
// Wikidata (431 blocks, 233 large blocks n > 500,000 = 209,697,662 inverse bytes).
// Compares Ref (Reader<8> + reverse), E0 (direct forward, no sharing),
// E1 (rule-level inline-H + output-buffer memo), and E2 (rule + bidirectional
// state-span restriction memo + cycle doubling).

#include "action_calculus.hpp"
#include <iomanip>

using namespace stacks;
using namespace calculus;

struct BlockSource {
    Graph g;
    vector<int> terminal;
    int mark = -1;
    BlockSource(const Block &b, int t) {
        array<vector<int>, 256> list;
        vector<int> rank;
        g.V = 1;
        int x = 0;
        auto add = [&](int a, int w, bool cut) {
            if (!w)
                return;
            if (cut) {
                int off = int(rank.size());
                if (x <= b.p && b.p < x + w)
                    mark = off + b.p - x;
                list[a].push_back(~off);
                rank.push_back(-w);
                rank.resize(off + w);
                if (!g.X.empty() && g.a[g.X.back()].v < 0)
                    g.a[g.X.back()].w += w;
                else
                    g.X.push_back(g.add(0, ~off, w, 0));
            } else {
                int id = g.add(0, 0, w, a + 1);
                list[a].push_back(id);
                g.X.push_back(id);
            }
            x += w;
        };
        for (auto [a, w] : b.runs) {
            if (w > t && x <= b.p && b.p < x + w) {
                int l = b.p - x;
                add(a, l, false);
                add(a, 1, true);
                add(a, w - 1 - l, false);
            } else {
                add(a, w, w <= t);
            }
        }
        assert(x == b.n && mark >= 0);
        for (int c = 0; c < 256; c++) {
            bool tail = false;
            for (int j : list[c]) {
                if (j >= 0) {
                    g.Y.push_back(j);
                    tail = false;
                } else {
                    int rx = ~j, w = -rank[rx], y = int(terminal.size());
                    if (tail)
                        g.a[g.Y.back()].w += w;
                    else
                        g.Y.push_back(g.add(~y, 0, w, c + 1));
                    tail = true;
                    for (int i = 0; i < w; i++) {
                        terminal.push_back(rx + i);
                        rank[rx + i] = y + i;
                    }
                }
            }
        }
        assert(rank.size() == terminal.size() && g.verify() == b.n);
        terminal = move(rank);
    }
};

struct PrebuiltBlock {
    int id = 0;
    int n = 0;
    uint32_t crc = 0;
    int m = 0;
    int mark = 0;
    vector<int> terminal;
    Book book;
    vector<Report> output;
    double solve_ms = 0.0;
};

static double now_ms() {
    using clk = chrono::steady_clock;
    return chrono::duration<double, milli>(clk::now().time_since_epoch()).count();
}

// Compute RLE1 + CRC32 directly in one pass without intermediate Vec<Byte> allocation
inline pair<size_t, uint32_t> rle1_and_crc(const Byte *text, size_t n, vector<Byte> &plain) {
    plain.clear();
    int last = -1, k = 0;
    for (size_t i = 0; i < n; i++) {
        int a = text[i];
        if (k == 4) {
            plain.insert(plain.end(), a, Byte(last));
            k = 0;
            last = -1;
        } else {
            plain.push_back(Byte(a));
            k = (a == last) ? (k + 1) : 1;
            last = a;
        }
    }
    assert(k != 4);
    uint32_t crc = bzip2_crc32(plain.data(), plain.size());
    return {plain.size(), crc};
}

struct ArmResult {
    string name;
    int threshold = 0;
    double solve_ms = 0;
    double prep_ms = 0;
    double lap_ms = 0;
    double eval_ms = 0;
    double rle_crc_ms = 0;
    EvalMetrics m;
    long long ref_steps = 0, ref_writes = 0, ref_calls = 0;
    size_t ref_temp_bytes = 0;
    int blocks_checked = 0;
    long long decoded_bytes = 0;
};

// Build lap order of report labels (t=0 gives 1 label; t>0 gives m labels)
static void build_lap_labels(const PrebuiltBlock &pb, vector<pair<int, int>> &step,
                             vector<int> &labels, int &lap_len) {
    step.assign(pb.m, {0, 0});
    for (auto [y, x, w, label] : pb.output) {
        for (int i = 0; i < w; i++) {
            step[y + i] = {x + i, label};
        }
    }
    labels.clear();
    int j = pb.mark;
    lap_len = 0;
    do {
        auto [x, id] = step[pb.terminal[j]];
        labels.push_back(id);
        lap_len += pb.book.length(id);
        j = x;
    } while (j != pb.mark);
}

static ArmResult run_ref(const vector<PrebuiltBlock> &blocks, int t, bool large_only,
                         bool verify_crc, vector<vector<Byte>> *save_ref = nullptr) {
    ArmResult res;
    res.name = "Ref_Reader8";
    res.threshold = t;
    vector<pair<int, int>> step;
    vector<Byte> s, plain;
    plain.reserve(900000);
    if (save_ref)
        save_ref->resize(blocks.size());

    for (size_t bi = 0; bi < blocks.size(); bi++) {
        const auto &pb = blocks[bi];
        if (large_only && pb.n <= 500000)
            continue;
        res.solve_ms += pb.solve_ms;

        double t0 = now_ms();
        Reader<8> read(pb.book);
        double t1 = now_ms();

        step.assign(pb.m, {0, 0});
        for (auto [y, x, w, label] : pb.output)
            for (int i = 0; i < w; i++)
                step[y + i] = {x + i, label};

        s.resize(pb.n);
        int j = pb.mark, k = 0;
        do {
            auto [x, id] = step[pb.terminal[j]];
            read.visit(id, s.data() + k);
            k += pb.book.length(id);
            j = x;
        } while (j != pb.mark);
        reverse(s.begin(), s.begin() + k);
        if (k < pb.n)
            complete_period_fwd(s.data(), k, pb.n);
        double t2 = now_ms();

        auto [plen, crc] = rle1_and_crc(s.data(), pb.n, plain);
        double t3 = now_ms();

        if (verify_crc)
            assert(crc == pb.crc);
        if (save_ref)
            (*save_ref)[bi] = s;

        res.prep_ms += (t1 - t0);
        res.eval_ms += (t2 - t1);
        res.rle_crc_ms += (t3 - t2);
        res.ref_steps += read.steps;
        res.ref_writes += read.writes;
        res.ref_calls += read.calls;
        res.ref_temp_bytes += read.prefix.size() * sizeof(uint64_t) +
                              read.upbytes.size() * sizeof(uint64_t) +
                              read.skip.size() * sizeof(Reader<8>::Skip) +
                              read.front.size() * sizeof(Reader<8>::View) +
                              read.back.size() * sizeof(Reader<8>::View);
        res.blocks_checked++;
        res.decoded_bytes += plen;
    }
    return res;
}

template <class Eval>
static ArmResult run_eval(const string &name, const vector<PrebuiltBlock> &blocks, int t,
                          bool large_only, bool verify_crc,
                          const vector<vector<Byte>> *ref_bytes = nullptr) {
    ArmResult res;
    res.name = name;
    res.threshold = t;
    vector<pair<int, int>> step;
    vector<int> labels;
    vector<Byte> s, plain;
    plain.reserve(900000);

    for (size_t bi = 0; bi < blocks.size(); bi++) {
        const auto &pb = blocks[bi];
        if (large_only && pb.n <= 500000)
            continue;
        res.solve_ms += pb.solve_ms;

        double t0 = now_ms();
        Eval ev(pb.book);
        double t1 = now_ms();

        int k = 0;
        build_lap_labels(pb, step, labels, k);
        s.resize(pb.n);
        double t_lap = now_ms();
        int pos = 0;
        for (int idx = int(labels.size()) - 1; idx >= 0; idx--) {
            int id = labels[idx];
            int len = pb.book.length(id);
            ev.eval(id, s.data(), pos);
            pos += len;
        }
        assert(pos == k);
        if (k < pb.n)
            complete_period_fwd(s.data(), k, pb.n);
        double t2 = now_ms();

        auto [plen, crc] = rle1_and_crc(s.data(), pb.n, plain);
        double t3 = now_ms();

        if (verify_crc) {
            assert(crc == pb.crc);
            if (ref_bytes && !(*ref_bytes)[bi].empty())
                assert(s == (*ref_bytes)[bi]);
        }

        res.prep_ms += (t1 - t0);
        res.lap_ms += (t_lap - t1);
        res.eval_ms += (t2 - t_lap);
        res.rle_crc_ms += (t3 - t2);
        res.m.add(ev.m);
        res.blocks_checked++;
        res.decoded_bytes += plen;
    }
    return res;
}

static vector<PrebuiltBlock> build_all_blocks(const vector<Block> &raw_blocks, int t) {
    vector<PrebuiltBlock> out;
    out.reserve(raw_blocks.size());
    for (const auto &b : raw_blocks) {
        double t0 = now_ms();
        BlockSource src(b, t);
        Solver sol(move(src.g));
        double t1 = now_ms();
        PrebuiltBlock pb;
        pb.id = b.id;
        pb.n = b.n;
        pb.crc = b.crc;
        pb.m = int(src.terminal.size());
        pb.mark = src.mark;
        pb.terminal = move(src.terminal);
        pb.book = move(sol.book);
        pb.output = move(sol.output);
        pb.solve_ms = t1 - t0;
        out.push_back(move(pb));
    }
    return out;
}

static void print_stats_header() {
    cout << "threshold,arm,blocks,inv_bytes,rule_calls,first_exp,inline_hits,rule_copy_hits,"
            "span_prefix_hits,span_jumps,cycle_dbl,state_hops,leaf_writes,"
            "bytes_leaf,bytes_inline,bytes_rule_copy,bytes_span_copy,bytes_cycle_dbl,"
            "copy_1_8_b,copy_9_16_b,copy_17_32_b,copy_33_64_b,copy_65_256_b,copy_gt256_b,"
            "dist_L1_cnt,dist_L2_cnt,dist_L3_cnt,dist_L1_b,dist_L2_b,dist_L3_b,temp_MB\n";
}

static void print_stats_row(const ArmResult &r, long long inv_bytes) {
    const auto &m = r.m;
    double temp_mb = double(r.name == "Ref_Reader8" ? r.ref_temp_bytes : m.temp_bytes) / (1024.0 * 1024.0);
    cout << r.threshold << "," << r.name << "," << r.blocks_checked << "," << inv_bytes << ","
         << (r.name == "Ref_Reader8" ? r.ref_calls : m.rule_calls) << ","
         << m.rule_first_expansions << "," << m.rule_inline_hits << "," << m.rule_memcpy_hits << ","
         << m.span_prefix_hits << "," << m.span_full_jumps << "," << m.cycle_doubles << ","
         << (r.name == "Ref_Reader8" ? r.ref_steps : m.state_hops) << "," << m.leaf_writes << ","
         << m.bytes_leaf << "," << m.bytes_inline << "," << m.bytes_rule_memcpy << ","
         << m.bytes_span_memcpy << "," << m.bytes_cycle_double;
    for (int i = 0; i < 6; i++)
        cout << "," << m.copy_bytes_len[i];
    for (int i = 0; i < 3; i++)
        cout << "," << m.dist_cnt[i];
    for (int i = 0; i < 3; i++)
        cout << "," << m.dist_bytes[i];
    cout << "," << fixed << setprecision(2) << temp_mb << "\n";
}

static void print_bench_header() {
    cout << "threshold,arm,rounds,blocks,solve_ms,prep_ms,lap_ms,rule_eval_ms,rle_crc_ms,post_solve_ms,total_ms,temp_MB\n";
}

static void print_bench_row(const ArmResult &r, int rounds) {
    double temp_mb = double(r.name == "Ref_Reader8" ? r.ref_temp_bytes : r.m.temp_bytes) / (1024.0 * 1024.0);
    double post = r.prep_ms + r.lap_ms + r.eval_ms + r.rle_crc_ms;
    double total = r.solve_ms + post;
    cout << r.threshold << "," << r.name << "," << rounds << "," << r.blocks_checked << ","
         << fixed << setprecision(2) << r.solve_ms << "," << r.prep_ms << "," << r.lap_ms << ","
         << r.eval_ms << "," << r.rle_crc_ms << "," << post << "," << total << "," << temp_mb << "\n";
}

int main(int argc, char **argv) {
    string mode = (argc > 1) ? argv[1] : "--stats";
    string ent_path = (argc > 2) ? argv[2] : "";
    int rounds = (argc > 3) ? atoi(argv[3]) : 3;
    if (ent_path.empty()) {
        cerr << "Usage: wikidata_bench <--stats|--bench|--verify> <wikidata.ent> [rounds]\n";
        return 1;
    }

    ifstream in(ent_path, ios::binary);
    assert(in && "cannot open entropy file");
    vector<Block> raw_blocks;
    Block b;
    long long large_inv_bytes = 0;
    int large_cnt = 0;
    while (b.read(in)) {
        if (b.n > 500000) {
            large_inv_bytes += b.n;
            large_cnt++;
        }
        raw_blocks.push_back(move(b));
    }
    cerr << "Loaded " << raw_blocks.size() << " blocks (" << large_cnt << " large, "
         << large_inv_bytes << " inverse bytes)\n";

    vector<int> thresholds = {0, 1, 4, 8, 16};

    if (mode == "--verify") {
        for (int t : thresholds) {
            auto pbs = build_all_blocks(raw_blocks, t);
            vector<vector<Byte>> ref_bytes;
            auto r_ref = run_ref(pbs, t, false, true, &ref_bytes);
            auto r0 = run_eval<EvalNaiveFwd<false>>("E0_NaiveFwd", pbs, t, false, true, &ref_bytes);
            auto r1_0 = run_eval<EvalRuleMemo<0, false>>("E1_Rule_h0", pbs, t, false, true, &ref_bytes);
            auto r1_8 = run_eval<EvalRuleMemo<8, false>>("E1_Rule_h8", pbs, t, false, true, &ref_bytes);
            auto r1_16 = run_eval<EvalRuleMemo<16, false>>("E1_Rule_h16", pbs, t, false, true, &ref_bytes);
            auto r2_0 = run_eval<EvalPathSpanMemo<0, 1, false>>("E2_Span_h0_s1", pbs, t, false, true, &ref_bytes);
            auto r2_8 = run_eval<EvalPathSpanMemo<8, 16, false>>("E2_Span_h8_s16", pbs, t, false, true, &ref_bytes);
            auto r2_16 = run_eval<EvalPathSpanMemo<16, 16, false>>("E2_Span_h16_s16", pbs, t, false, true, &ref_bytes);
            cout << "[VERIFY PASS t=" << t << "] 8 arms x " << r_ref.blocks_checked
                 << " blocks (" << r_ref.decoded_bytes
                 << " decoded bytes), 100% byte-exact + CRC-32 exact\n";
            assert(r0.decoded_bytes == r_ref.decoded_bytes && r1_0.decoded_bytes == r_ref.decoded_bytes &&
                   r1_8.decoded_bytes == r_ref.decoded_bytes && r1_16.decoded_bytes == r_ref.decoded_bytes &&
                   r2_0.decoded_bytes == r_ref.decoded_bytes && r2_8.decoded_bytes == r_ref.decoded_bytes &&
                   r2_16.decoded_bytes == r_ref.decoded_bytes);
        }
        return 0;
    }

    if (mode == "--stats") {
        print_stats_header();
        for (int t : thresholds) {
            auto pbs = build_all_blocks(raw_blocks, t);
            print_stats_row(run_ref(pbs, t, true, true), large_inv_bytes);
            print_stats_row(run_eval<EvalNaiveFwd<true>>("E0_NaiveFwd", pbs, t, true, true), large_inv_bytes);
            print_stats_row(run_eval<EvalRuleMemo<0, true>>("E1_Rule_h0", pbs, t, true, true), large_inv_bytes);
            print_stats_row(run_eval<EvalRuleMemo<8, true>>("E1_Rule_h8", pbs, t, true, true), large_inv_bytes);
            print_stats_row(run_eval<EvalRuleMemo<16, true>>("E1_Rule_h16", pbs, t, true, true), large_inv_bytes);
            print_stats_row(run_eval<EvalPathSpanMemo<0, 1, true>>("E2_Span_h0_s1", pbs, t, true, true), large_inv_bytes);
            print_stats_row(run_eval<EvalPathSpanMemo<8, 1, true>>("E2_Span_h8_s1", pbs, t, true, true), large_inv_bytes);
            print_stats_row(run_eval<EvalPathSpanMemo<8, 16, true>>("E2_Span_h8_s16", pbs, t, true, true), large_inv_bytes);
            print_stats_row(run_eval<EvalPathSpanMemo<16, 16, true>>("E2_Span_h16_s16", pbs, t, true, true), large_inv_bytes);
            cout << flush;
        }
        return 0;
    }

    if (mode == "--bench") {
        print_bench_header();
        auto median_arm = [&](auto fn) {
            vector<ArmResult> runs;
            for (int r = 0; r < rounds; r++)
                runs.push_back(fn());
            sort(runs.begin(), runs.end(), [](const ArmResult &a, const ArmResult &b) {
                return (a.prep_ms + a.lap_ms + a.eval_ms + a.rle_crc_ms) <
                       (b.prep_ms + b.lap_ms + b.eval_ms + b.rle_crc_ms);
            });
            return runs[rounds / 2];
        };
        for (int t : thresholds) {
            auto pbs = build_all_blocks(raw_blocks, t);
            print_bench_row(median_arm([&]() { return run_ref(pbs, t, true, false); }), rounds);
            print_bench_row(median_arm([&]() { return run_eval<EvalNaiveFwd<false>>("E0_NaiveFwd", pbs, t, true, false); }), rounds);
            print_bench_row(median_arm([&]() { return run_eval<EvalRuleMemo<0, false>>("E1_Rule_h0", pbs, t, true, false); }), rounds);
            print_bench_row(median_arm([&]() { return run_eval<EvalRuleMemo<8, false>>("E1_Rule_h8", pbs, t, true, false); }), rounds);
            print_bench_row(median_arm([&]() { return run_eval<EvalRuleMemo<16, false>>("E1_Rule_h16", pbs, t, true, false); }), rounds);
            print_bench_row(median_arm([&]() { return run_eval<EvalPathSpanMemo<8, 16, false>>("E2_Span_h8_s16", pbs, t, true, false); }), rounds);
            print_bench_row(median_arm([&]() { return run_eval<EvalPathSpanMemo<16, 16, false>>("E2_Span_h16_s16", pbs, t, true, false); }), rounds);
            cout << flush;
        }
        return 0;
    }

    cerr << "Unknown mode: " << mode << "\n";
    return 1;
}

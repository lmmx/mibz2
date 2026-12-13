#include "gen_stacks.hpp"
#include <chrono>
#include <iomanip>
#include <sys/resource.h>

using namespace gen_stacks;

struct Source {
    Graph g;
    vector<int> terminal;
    int mark = -1;
    Source(const Block &b, int t) {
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
                    int x0 = ~j, w = -rank[x0], y = int(terminal.size());
                    if (tail)
                        g.a[g.Y.back()].w += w;
                    else
                        g.Y.push_back(g.add(~y, 0, w, c + 1));
                    tail = true;
                    for (int i = 0; i < w; i++) {
                        terminal.push_back(x0 + i);
                        rank[x0 + i] = y + i;
                    }
                }
            }
        }
        assert(rank.size() == terminal.size() && g.verify() == b.n);
        terminal = move(rank);
    }
};

// CRC-32/BZIP2 (poly 0x04C11DB7, MSB-first, init ~0, final xor ~0)
struct Bz2Crc {
    uint32_t tab[256];
    Bz2Crc() {
        for (uint32_t i = 0; i < 256; i++) {
            uint32_t c = i << 24;
            for (int k = 0; k < 8; k++)
                c = (c & 0x80000000u) ? ((c << 1) ^ 0x04C11DB7u) : (c << 1);
            tab[i] = c;
        }
    }
    uint32_t compute(const vector<Byte> &data) const {
        uint32_t c = 0xFFFFFFFFu;
        for (Byte b : data)
            c = (c << 8) ^ tab[(c >> 24) ^ b];
        return ~c;
    }
};

struct ArmResult {
    string name;
    double source_ms = 0;
    double selector_ms = 0;
    double construct_ms = 0;
    double reader_prep_ms = 0;
    double reader_eval_ms = 0;
    double total_ms = 0;
    int max_levels = 0;
    long long wires = 0, contacts = 0, legs = 0, rules = 0, reports = 0;
    long long origin_mass = 0, origins = 0;
    long long comps = 0, nontrivial_comps = 0, flipped_comps = 0, fallback_comps = 0;
    long long saved_mass = 0;
    long long writes = 0, steps = 0, calls = 0, links = 0, unary = 0;
    size_t peak_scratch_bytes = 0;
    long long crc_ok = 0, oracle_ok = 0;
    vector<RoundDiag> per_round;
};

struct ArmSpec {
    string name;
    bool is_ref;
    SelectorMode mode;
};

ArmResult run_arm(const vector<Block> &blocks, const ArmSpec &spec, int threshold,
                  bool verify_oracle, bool verify_crc, const Bz2Crc &crc32,
                  ostream *plain_out = nullptr, bool track_rounds = false) {
    ArmResult res;
    res.name = spec.name;
    using Clock = chrono::steady_clock;

    for (const auto &b : blocks) {
        auto t0 = Clock::now();
        Source u(b, threshold);
        int m = int(u.terminal.size());
        auto t1 = Clock::now();

        Book book;
        vector<Report> output;
        Stats st;
        ExtraStats es;

        if (spec.is_ref) {
            Solver p(move(u.g));
            book = move(p.book);
            output = move(p.output);
            st = p.s;
            es.peak_scratch_bytes =
                size_t(st.wires) * sizeof(State) / max(1LL, st.levels) * 2 +
                size_t(st.legs) * sizeof(Leg) / max(1LL, st.levels);
        } else {
            GenSolver p(move(u.g), spec.mode, 0x9e3779b97f4a7c15ULL, track_rounds);
            book = move(p.book);
            output = move(p.output);
            st = p.s;
            es = p.es;
        }
        auto t2 = Clock::now();

        Reader<8> read(book);
        auto t3 = Clock::now();

        vector<pair<int, int>> step(m);
        for (auto [y, x, w, label] : output)
            for (int i = 0; i < w; i++) {
                assert(!step[y + i].second);
                step[y + i] = {x + i, label};
            }
        vector<Byte> s(b.n);
        int j = u.mark, k = 0;
        do {
            auto [x, id] = step[u.terminal[j]];
            assert(id && k + book.length(id) <= b.n);
            read.visit(id, s.data() + k);
            k += book.length(id);
            j = x;
        } while (j != u.mark);
        assert(k > 0);
        reverse(s.begin(), s.begin() + k);
        for (int i = k; i < b.n; i++)
            s[i] = s[i - k];
        auto plain = finish(s);
        uint32_t got_crc = 0;
        if (verify_crc) {
            got_crc = crc32.compute(plain);
            assert(got_crc == b.crc);
            res.crc_ok++;
        }
        auto t4 = Clock::now();

        if (verify_oracle) {
            assert(s == oracle(b.last(), b.p));
            res.oracle_ok++;
        }
        if (plain_out) {
            plain_out->write(reinterpret_cast<const char *>(plain.data()), plain.size());
        }

        auto ms = [](auto a, auto b) {
            return chrono::duration<double, milli>(b - a).count();
        };
        res.source_ms += ms(t0, t1);
        res.selector_ms += es.selector_ns * 1e-6;
        res.construct_ms += ms(t1, t2);
        res.reader_prep_ms += ms(t2, t3);
        res.reader_eval_ms += ms(t3, t4);
        res.total_ms += ms(t0, t4);

        res.max_levels = max(res.max_levels, int(st.levels));
        res.wires += st.wires;
        res.contacts += st.contacts;
        res.legs += st.legs;
        res.rules += static_cast<long long>(book.r.size()) - 257;
        res.reports += static_cast<long long>(output.size());
        res.origin_mass += st.smass;
        res.origins += st.seeds;
        res.comps += es.components;
        res.nontrivial_comps += es.nontrivial_comps;
        res.flipped_comps += es.flipped_comps;
        res.fallback_comps += es.fallback_comps;
        res.saved_mass += es.saved_origin_mass;
        res.writes += read.writes;
        res.steps += read.steps;
        res.calls += read.calls;
        res.links += read.links;
        res.unary += read.unary;
        res.peak_scratch_bytes = max(res.peak_scratch_bytes, es.peak_scratch_bytes);
        if (track_rounds) {
            if (res.per_round.size() < es.per_round.size())
                res.per_round.resize(es.per_round.size());
            for (size_t ri = 0; ri < es.per_round.size(); ri++) {
                auto &dst = res.per_round[ri];
                const auto &src = es.per_round[ri];
                dst.wires += src.wires;
                dst.contacts += src.contacts;
                dst.comps += src.comps;
                dst.nt_comps += src.nt_comps;
                dst.flipped += src.flipped;
                dst.fallback += src.fallback;
                dst.origin_mass += src.origin_mass;
                dst.origins += src.origins;
                dst.saved_mass += src.saved_mass;
                dst.legs += src.legs;
                dst.rules += src.rules;
                dst.sel_ms += src.sel_ms;
                dst.total_ms += src.total_ms;
            }
        }
    }
    return res;
}

int main(int argc, char **argv) {
    string obs_path;
    int max_blocks = -1;
    int threshold = 0;
    int repeats = 3;
    bool verify_oracle = false;
    bool verify_crc = true;
    bool diag_rounds = false;
    string only_arm;
    string write_plain;

    for (int i = 1; i < argc; i++) {
        string arg = argv[i];
        if (arg == "--obs" && i + 1 < argc)
            obs_path = argv[++i];
        else if (arg == "--max-blocks" && i + 1 < argc)
            max_blocks = atoi(argv[++i]);
        else if (arg == "--threshold" && i + 1 < argc)
            threshold = atoi(argv[++i]);
        else if (arg == "--repeats" && i + 1 < argc)
            repeats = atoi(argv[++i]);
        else if (arg == "--verify-oracle")
            verify_oracle = true;
        else if (arg == "--no-crc")
            verify_crc = false;
        else if (arg == "--diag-rounds")
            diag_rounds = true;
        else if (arg == "--arm" && i + 1 < argc)
            only_arm = argv[++i];
        else if (arg == "--write-plain" && i + 1 < argc)
            write_plain = argv[++i];
    }
    if (obs_path.empty()) {
        cerr << "Usage: bench_screen --obs FILE [--max-blocks N] [--threshold T] [--repeats R] "
                "[--verify-oracle] [--diag-rounds] [--arm NAME] [--write-plain FILE]\n";
        return 1;
    }

    ifstream in(obs_path, ios::binary);
    assert(in && "cannot open obs file");
    vector<Block> blocks;
    Block tmp;
    while (tmp.read(in)) {
        blocks.push_back(tmp);
        if (max_blocks > 0 && int(blocks.size()) >= max_blocks)
            break;
    }
    long long total_n = 0;
    int large_cnt = 0;
    for (const auto &b : blocks) {
        total_n += b.n;
        if (b.n > 500000)
            large_cnt++;
    }
    cerr << "Loaded " << blocks.size() << " blocks (" << large_cnt << " large >500k, total pre-RLE1="
         << total_n << " B), threshold=" << threshold << ", repeats=" << repeats << "\n";

    vector<ArmSpec> arms = {
        {"ref_right_end", true, SelectorMode::RightEnd},
        {"gen_right_end", false, SelectorMode::RightEnd},
        {"left_end", false, SelectorMode::LeftEnd},
        {"subtree_jacobi", false, SelectorMode::SubtreeFixedJacobi},
        {"subtree_gs", false, SelectorMode::SubtreeFixedGS},
        {"caterpillar_exact", false, SelectorMode::CaterpillarExact},
        {"caterpillar_r0", false, SelectorMode::CaterpillarR0Only},
        {"subtree_r1plus", false, SelectorMode::SubtreeR1PlusOnly},
        {"caterpillar_count", false, SelectorMode::CaterpillarCount},
    };
    if (!only_arm.empty()) {
        vector<ArmSpec> filtered;
        for (const auto &a : arms)
            if (a.name == only_arm)
                filtered.push_back(a);
        assert(!filtered.empty() && "unknown arm");
        arms = move(filtered);
    }

    Bz2Crc crc32;

    if (!write_plain.empty()) {
        assert(arms.size() == 1);
        ofstream pout(write_plain, ios::binary);
        auto r = run_arm(blocks, arms[0], threshold, verify_oracle, verify_crc, crc32, &pout);
        cerr << "Wrote plain for " << r.name << " crc_ok=" << r.crc_ok
             << " oracle_ok=" << r.oracle_ok << "\n";
        return 0;
    }

    if (diag_rounds) {
        cout << "arm\tround\twires\tcontacts\tcomps\tnt_comps\tflipped\tfallback\torigin_mass\t"
                "origins\tsaved_mass\tlegs\trules\tsel_ms\ttotal_ms\n";
        cout << fixed << setprecision(2);
        for (const auto &a : arms) {
            if (a.is_ref)
                continue;
            auto r = run_arm(blocks, a, threshold, false, verify_crc, crc32, nullptr, true);
            for (size_t ri = 0; ri < r.per_round.size(); ri++) {
                const auto &d = r.per_round[ri];
                cout << r.name << '\t' << ri << '\t' << d.wires << '\t' << d.contacts << '\t'
                     << d.comps << '\t' << d.nt_comps << '\t' << d.flipped << '\t' << d.fallback
                     << '\t' << d.origin_mass << '\t' << d.origins << '\t' << d.saved_mass << '\t'
                     << d.legs << '\t' << d.rules << '\t' << d.sel_ms << '\t' << d.total_ms << '\n';
            }
        }
        return 0;
    }

    // Paired interleaved warm repeats: run 1 warmup pass, then `repeats` interleaved rounds.
    vector<vector<ArmResult>> samples(arms.size());
    for (int rep = -1; rep < repeats; rep++) {
        for (size_t ai = 0; ai < arms.size(); ai++) {
            bool do_oracle = verify_oracle && (rep == -1);
            auto r = run_arm(blocks, arms[ai], threshold, do_oracle, verify_crc, crc32);
            if (rep >= 0)
                samples[ai].push_back(r);
        }
    }

    auto med = [](vector<double> v) {
        sort(v.begin(), v.end());
        return v[v.size() / 2];
    };

    cout << "arm\tsource_ms\tsel_ms\tconst_ms\tprep_ms\teval_ms\ttotal_ms\t"
         << "max_lvl\twires\tcontacts\tlegs\trules\treports\torigin_mass\torigins\t"
         << "comps\tnt_comps\tflipped\tfallback\tsaved_mass\t"
         << "writes\tsteps\tcalls\tpeak_scratch_kb\tcrc_ok\n";

    cout << fixed << setprecision(2);
    for (size_t ai = 0; ai < arms.size(); ai++) {
        const auto &v = samples[ai];
        auto get_med = [&](auto fn) {
            vector<double> d;
            for (const auto &r : v)
                d.push_back(fn(r));
            return med(d);
        };
        const auto &r = v[0];
        cout << r.name << '\t'
             << get_med([](const ArmResult &x) { return x.source_ms; }) << '\t'
             << get_med([](const ArmResult &x) { return x.selector_ms; }) << '\t'
             << get_med([](const ArmResult &x) { return x.construct_ms; }) << '\t'
             << get_med([](const ArmResult &x) { return x.reader_prep_ms; }) << '\t'
             << get_med([](const ArmResult &x) { return x.reader_eval_ms; }) << '\t'
             << get_med([](const ArmResult &x) { return x.total_ms; }) << '\t'
             << r.max_levels << '\t' << r.wires << '\t' << r.contacts << '\t' << r.legs << '\t'
             << r.rules << '\t' << r.reports << '\t' << r.origin_mass << '\t' << r.origins << '\t'
             << r.comps << '\t' << r.nontrivial_comps << '\t' << r.flipped_comps << '\t'
             << r.fallback_comps << '\t' << r.saved_mass << '\t' << r.writes << '\t' << r.steps
             << '\t' << r.calls << '\t' << (r.peak_scratch_bytes / 1024.0) << '\t' << r.crc_ok
             << '\n';
    }

    struct rusage ru {};
    getrusage(RUSAGE_SELF, &ru);
    cerr << "Process ru_maxrss=" << ru.ru_maxrss << " KiB\n";
    return 0;
}

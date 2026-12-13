#include "lean_stacks.hpp"
#include <chrono>
#include <iomanip>
#include <sys/resource.h>

using namespace lean_stacks;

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

struct ArmSpec {
    string name;
    bool is_ref;
    LeanMode mode;
};

struct ArmRes {
    string name;
    double source_ms = 0, sel_ms = 0, const_ms = 0, prep_ms = 0, eval_ms = 0, total_ms = 0;
    int max_lvl = 0;
    long long wires = 0, contacts = 0, legs = 0, rules = 0, origin_mass = 0, origins = 0;
    long long comps = 0, nt_comps = 0, flipped = 0, flipped_triv = 0, fallback = 0, saved_mass = 0;
    long long fast_trees = 0, slow_trees = 0;
    long long writes = 0, steps = 0, calls = 0;
    size_t peak_scratch_bytes = 0;
    long long crc_ok = 0;
};

ArmRes run_arm(const vector<Block> &blocks, const ArmSpec &spec, int threshold, bool verify_oracle,
               const Bz2Crc &crc32) {
    ArmRes res;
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
        LeanStats ls;
        if (spec.is_ref) {
            Solver p(move(u.g));
            book = move(p.book);
            output = move(p.output);
            st = p.s;
            ls.peak_scratch_bytes =
                size_t(st.wires) * sizeof(State) / max(1LL, st.levels) * 2 +
                size_t(st.legs) * sizeof(Leg) / max(1LL, st.levels);
        } else {
            LeanSolver p(move(u.g), spec.mode);
            book = move(p.book);
            output = move(p.output);
            st = p.s;
            ls = p.ls;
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
        assert(crc32.compute(plain) == b.crc);
        res.crc_ok++;
        auto t4 = Clock::now();

        if (verify_oracle)
            assert(s == oracle(b.last(), b.p));

        auto ms = [](auto a, auto b) { return chrono::duration<double, milli>(b - a).count(); };
        res.source_ms += ms(t0, t1);
        res.sel_ms += ls.selector_ns * 1e-6;
        res.const_ms += ms(t1, t2);
        res.prep_ms += ms(t2, t3);
        res.eval_ms += ms(t3, t4);
        res.total_ms += ms(t0, t4);

        res.max_lvl = max(res.max_lvl, int(st.levels));
        res.wires += st.wires;
        res.contacts += st.contacts;
        res.legs += st.legs;
        res.rules += static_cast<long long>(book.r.size()) - 257;
        res.origin_mass += st.smass;
        res.origins += st.seeds;
        res.comps += ls.components;
        res.nt_comps += ls.nontrivial_comps;
        res.flipped += ls.flipped_comps;
        res.flipped_triv += ls.flipped_trivial;
        res.fallback += ls.fallback_comps;
        res.saved_mass += ls.saved_origin_mass;
        res.fast_trees += ls.fast_trees;
        res.slow_trees += ls.slow_trees;
        res.writes += read.writes;
        res.steps += read.steps;
        res.calls += read.calls;
        res.peak_scratch_bytes = max(res.peak_scratch_bytes, ls.peak_scratch_bytes);
    }
    return res;
}

int main(int argc, char **argv) {
    string obs_path;
    int max_blocks = -1, threshold = 0, repeats = 5;
    bool verify_oracle = false;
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
    }
    ifstream in(obs_path, ios::binary);
    assert(in);
    vector<Block> blocks;
    Block tmp;
    while (tmp.read(in)) {
        blocks.push_back(tmp);
        if (max_blocks > 0 && int(blocks.size()) >= max_blocks)
            break;
    }
    cerr << "Loaded " << blocks.size() << " blocks, threshold=" << threshold
         << ", repeats=" << repeats << "\n";

    vector<ArmSpec> arms = {
        {"ref_right_end", true, LeanMode::FastPathControl},
        {"lean_fast_ctrl", false, LeanMode::FastPathControl},
        {"lean_subtree_gs", false, LeanMode::SubtreeGS},
        {"lean_subtree_nt", false, LeanMode::SubtreeGSNonTriv},
        {"lean_subtree_r0", false, LeanMode::SubtreeGSR0Only},
    };
    Bz2Crc crc32;
    vector<vector<ArmRes>> samples(arms.size());
    for (int rep = -1; rep < repeats; rep++) {
        for (size_t ai = 0; ai < arms.size(); ai++) {
            auto r = run_arm(blocks, arms[ai], threshold, verify_oracle && (rep == -1), crc32);
            if (rep >= 0)
                samples[ai].push_back(r);
        }
    }
    auto med = [](vector<double> v) {
        sort(v.begin(), v.end());
        return v[v.size() / 2];
    };
    cout << "arm\tsource_ms\tsel_ms\tconst_ms\tprep_ms\teval_ms\ttotal_ms\tmax_lvl\twires\t"
            "contacts\tlegs\trules\torigin_mass\torigins\tflipped\tflip_triv\tfallback\t"
            "saved_mass\tfast_tr\tslow_tr\twrites\tsteps\tcalls\tscratch_kb\tcrc_ok\n";
    cout << fixed << setprecision(2);
    for (size_t ai = 0; ai < arms.size(); ai++) {
        const auto &v = samples[ai];
        auto m = [&](auto fn) {
            vector<double> d;
            for (const auto &r : v)
                d.push_back(fn(r));
            return med(d);
        };
        const auto &r = v[0];
        cout << r.name << '\t'
             << m([](const ArmRes &x) { return x.source_ms; }) << '\t'
             << m([](const ArmRes &x) { return x.sel_ms; }) << '\t'
             << m([](const ArmRes &x) { return x.const_ms; }) << '\t'
             << m([](const ArmRes &x) { return x.prep_ms; }) << '\t'
             << m([](const ArmRes &x) { return x.eval_ms; }) << '\t'
             << m([](const ArmRes &x) { return x.total_ms; }) << '\t'
             << r.max_lvl << '\t' << r.wires << '\t' << r.contacts << '\t' << r.legs << '\t'
             << r.rules << '\t' << r.origin_mass << '\t' << r.origins << '\t' << r.flipped << '\t'
             << r.flipped_triv << '\t' << r.fallback << '\t' << r.saved_mass << '\t'
             << r.fast_trees << '\t' << r.slow_trees << '\t' << r.writes << '\t' << r.steps << '\t'
             << r.calls << '\t' << (r.peak_scratch_bytes / 1024.0) << '\t' << r.crc_ok << '\n';
    }
    return 0;
}

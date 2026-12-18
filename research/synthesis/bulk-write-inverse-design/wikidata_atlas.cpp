// Pinned Wikidata exact decode & Flat-Tape Strip-Transport Atlas census (C3).
// Decodes all 431 blocks from entropy stream on stdin, writes decoded plain bytes to stdout
// (for cmp against `bzip2 -dc`), and emits per-block CSV metrics on stderr.
//
// Modes:
//   ./wikidata_atlas <threshold_t> [--compare-reader] [--no-out]
//
// Compile with:
//   g++ -std=c++20 -O3 wikidata_atlas.cpp -o wikidata_atlas
#include "flat_tape.hpp"
#include "../../foundations/two-stacks/stack_read.hpp"

using namespace std;
using namespace stacks;
using namespace flat_tape;

struct Source {
    Graph g;
    vector<int> terminal;
    int mark = -1;
    int raw_runs = 0;
    int width1_runs = 0;
    int width1_rows = 0;
    int thick_runs = 0;
    Source(const Block &b, int t) {
        array<vector<int>, 256> list;
        vector<int> rank;
        g.V = 1;
        int x = 0;
        raw_runs = (int)b.runs.size();
        for (auto [a, w] : b.runs) {
            if (w == 1) { width1_runs++; width1_rows++; }
            if (w > t) thick_runs++;
        }
        auto add = [&](int a, int w, bool cut) {
            if (!w) return;
            if (cut) {
                int off = (int)rank.size();
                if (x <= b.p && b.p < x + w) mark = off + b.p - x;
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
                    int rx = ~j, w = -rank[rx], y = (int)terminal.size();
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

// Instrumented solver that also records per-round origin mass T_r (slots) and wire count W_r.
struct RoundTrace {
    int round_idx = 0;
    int wires = 0;
    int origins_v = 0;
    int origin_mass = 0;
    int reports_emitted = 0;
    long long report_bytes = 0;
};

struct TracedSolver {
    Book book;
    vector<Report> output;
    Stats s;
    vector<RoundTrace> trace;
    explicit TracedSolver(Graph g) {
        int W = g.verify(), last = 2 * int(g.a.size());
        int ridx = 0;
        while (g.V) {
            size_t out_before = output.size();
            Round r(g, book, s, output);
            assert(r.bad <= last);
            last = r.bad;
            Graph next_g = r.next();
            long long rbytes = 0;
            for (size_t i = out_before; i < output.size(); i++)
                rbytes += book.length(output[i].label);
            trace.push_back({ridx++, r.n, r.q, r.T, (int)(output.size() - out_before), rbytes});
            g = move(next_g);
            assert(2 * r.T <= W);
            W = r.T;
        }
    }
};

int main(int argc, char **argv) {
    ios::sync_with_stdio(false);
    int t = argc > 1 ? atoi(argv[1]) : 16;
    bool compare_reader = false;
    bool write_plain = true;
    for (int i = 2; i < argc; i++) {
        string arg = argv[i];
        if (arg == "--compare-reader") compare_reader = true;
        if (arg == "--no-out") write_plain = false;
    }

    cerr << "block,n,runs,w1_runs,thick_runs,m,levels,l0_wires,tapeF,tapeB,tapeHi_dedup,tapeHi_raw,"
            "unshared_spell,total_rep,l0_rep,hi_rep,l0_spell,hi_spell,"
            "walk_act,l0_act,hi_act,l0_bytes,hi_bytes,"
            "d1_slices,d1_f_legs,d1_f_1slice,d1_f_slices,d1_b_legs,d1_b_1slice,d1_b_slices,d1_max_slices,"
            "ml_slices,ml_l0_calls,ml_hi_calls,ml_f_1slice,ml_f_legs,ml_b_1slice,ml_b_legs,"
            "q1_origin_v,q1_origin_mass,q2_origin_mass,"
            "r8_writes,r8_steps,r8_calls\n";

    Block b;
    while (b.read(cin)) {
        Source u(b, t);
        int m = (int)u.terminal.size();
        TracedSolver sol(move(u.g));
        FlatAtlas atlas(sol.book);

        vector<pair<int, int>> step(m);
        vector<Byte> tape_hi;
        unordered_map<int, pair<int, int>> hi_slice;
        AtlasMetrics met;
        met.n_bytes = b.n;
        met.m_retained = m;
        met.level0_wires = atlas.l0_n;
        met.tape_f_bytes = (long long)atlas.tape_f.tape.size();
        met.tape_b_bytes = (long long)atlas.tape_b.tape.size();
        met.total_reports = (long long)sol.output.size();

        long long tape_hi_raw = 0;
        for (auto [y, x, w, label] : sol.output) {
            int rlen = sol.book.length(label);
            met.unshared_spell_bytes += rlen;
            if (atlas.is_level0(label)) {
                met.l0_reports++;
                met.l0_spell_bytes += rlen;
            } else {
                met.hi_reports++;
                met.hi_spell_bytes += rlen;
                tape_hi_raw += rlen;
                if (!hi_slice.count(label)) {
                    int off = (int)tape_hi.size();
                    tape_hi.resize(off + rlen);
                    AtlasMetrics dummy;
                    atlas.emit_multilevel(label, tape_hi.data() + off, dummy);
                    hi_slice[label] = {off, rlen};
                }
            }
            for (int i = 0; i < w; i++) {
                assert(!step[y + i].second);
                step[y + i] = {x + i, label};
            }
        }

        // 1. Decode via Depth-1 Hybrid (L0 -> tape_F/tape_B; L>=1 -> flat tape_hi)
        vector<Byte> s1(b.n);
        int j = u.mark, k = 0;
        do {
            auto [x, id] = step.at(u.terminal[j]);
            int rlen = sol.book.length(id);
            assert(id && k + rlen <= b.n);
            met.walk_actions++;
            if (atlas.is_level0(id)) {
                met.l0_actions++;
                met.l0_emitted_bytes += rlen;
                auto [fs, bs] = atlas.emit_l0(id, s1.data() + k);
                met.d1_slices += fs + bs;
                if (fs > 0) {
                    met.d1_f_legs++;
                    met.d1_f_slices += fs;
                    if (fs == 1) met.d1_f_1slice++;
                    met.d1_max_leg_slices = max(met.d1_max_leg_slices, fs);
                }
                if (bs > 0) {
                    met.d1_b_legs++;
                    met.d1_b_slices += bs;
                    if (bs == 1) met.d1_b_1slice++;
                    met.d1_max_leg_slices = max(met.d1_max_leg_slices, bs);
                }
            } else {
                met.hi_actions++;
                met.hi_emitted_bytes += rlen;
                auto [off, len] = hi_slice.at(id);
                memcpy(s1.data() + k, tape_hi.data() + off, len);
                met.d1_slices += 1;
            }
            k += rlen;
            j = x;
        } while (j != u.mark);
        assert(k > 0);
        for (int i = k; i < b.n; i++) s1[i] = s1[i - k];
        reverse(s1.begin(), s1.end());

        // 2. Decode via Multi-Level Flat-Tape (no tape_hi) & verify identical to s1!
        vector<Byte> s2(b.n);
        j = u.mark;
        int k2 = 0;
        do {
            auto [x, id] = step.at(u.terminal[j]);
            int rlen = sol.book.length(id);
            atlas.emit_multilevel(id, s2.data() + k2, met);
            k2 += rlen;
            j = x;
        } while (j != u.mark);
        assert(k2 == k);
        for (int i = k2; i < b.n; i++) s2[i] = s2[i - k2];
        reverse(s2.begin(), s2.end());
        assert(s1 == s2);

        // Optional: also run original two-stacks Reader<8> for apples-to-apples comparison
        long long r8_writes = 0, r8_steps = 0, r8_calls = 0;
        if (compare_reader) {
            Reader<8> reader(sol.book);
            vector<Byte> s3(b.n);
            j = u.mark;
            int k3 = 0;
            do {
                auto [x, id] = step.at(u.terminal[j]);
                int rlen = sol.book.length(id);
                reader.visit(id, s3.data() + k3);
                k3 += rlen;
                j = x;
            } while (j != u.mark);
            for (int i = k3; i < b.n; i++) s3[i] = s3[i - k3];
            reverse(s3.begin(), s3.end());
            assert(s1 == s3);
            r8_writes = reader.writes;
            r8_steps = reader.steps;
            r8_calls = reader.calls;
        }

        if (write_plain) {
            auto plain = finish(s1);
            cout.write((const char *)plain.data(), plain.size());
        }

        int q1_v = sol.trace.size() > 0 ? sol.trace[0].origins_v : 0;
        int q1_m = sol.trace.size() > 0 ? sol.trace[0].origin_mass : 0;
        int q2_m = sol.trace.size() > 1 ? sol.trace[1].origin_mass : 0;

        cerr << b.id << ',' << b.n << ',' << u.raw_runs << ',' << u.width1_runs << ','
             << u.thick_runs << ',' << m << ',' << sol.s.levels << ',' << atlas.l0_n << ','
             << met.tape_f_bytes << ',' << met.tape_b_bytes << ',' << tape_hi.size() << ','
             << tape_hi_raw << ',' << met.unshared_spell_bytes << ','
             << met.total_reports << ',' << met.l0_reports << ',' << met.hi_reports << ','
             << met.l0_spell_bytes << ',' << met.hi_spell_bytes << ','
             << met.walk_actions << ',' << met.l0_actions << ',' << met.hi_actions << ','
             << met.l0_emitted_bytes << ',' << met.hi_emitted_bytes << ','
             << met.d1_slices << ',' << met.d1_f_legs << ',' << met.d1_f_1slice << ','
             << met.d1_f_slices << ',' << met.d1_b_legs << ',' << met.d1_b_1slice << ','
             << met.d1_b_slices << ',' << met.d1_max_leg_slices << ','
             << met.ml_slices << ',' << met.ml_l0_calls << ',' << met.ml_rule_calls << ','
             << met.ml_f_1slice << ',' << met.ml_f_legs << ','
             << met.ml_b_1slice << ',' << met.ml_b_legs << ','
             << q1_v << ',' << q1_m << ',' << q2_m << ','
             << r8_writes << ',' << r8_steps << ',' << r8_calls << '\n';
    }
    return 0;
}

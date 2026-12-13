// Two-Stack Writer Economics & Evaluation Headroom Bound (2x2 Matrix + Idealised Bounds).
// Reuses 326bdb12618d252330d3ecc4d7080ab5060f3c8b (research/foundations/two-stacks/)
// and 1229a0eb3b7adf805937b685d409694a4788d917 (decoder-composition--two-stack-direct-output)
// paired with production mibz2 AVX2 RLE1 + PCLMULQDQ CRC-32 via libmibz2_rle_crc.a.
// Direction selector in research/foundations/two-stacks/stack_read.hpp is completely unmodified.

#include "../../foundations/two-stacks/stack_read.hpp"
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <numeric>
#include <sstream>
#include <string>
#include <vector>

using namespace std;
using namespace stacks;

extern "C" {
struct RleBuf;
RleBuf *mibz2_rle_buf_new();
void mibz2_rle_buf_free(RleBuf *ptr);
int mibz2_unrle_crc_fold(RleBuf *buf, const uint8_t *rle_ptr, size_t rle_len,
                         uint32_t *crc_out, const uint8_t **out_ptr_out,
                         size_t *out_len_out, uint64_t *fold_out);
}

#include <ctime>

struct ThreadClock {
    using time_point = int64_t;
    static time_point now() {
        timespec ts;
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &ts);
        return int64_t(ts.tv_sec) * 1000000000LL + int64_t(ts.tv_nsec);
    }
};
using Clock = ThreadClock;
static double ms_since(Clock::time_point t0, Clock::time_point t1) {
    return double(t1 - t0) * 1e-6;
}

static double median_vec(vector<double> v) {
    sort(v.begin(), v.end());
    size_t n = v.size();
    return n % 2 ? v[n / 2] : 0.5 * (v[n / 2 - 1] + v[n / 2]);
}

// 64 MiB cache-eviction sweep between Supplied rounds so small corpora (w00) start cold.
static volatile uint64_t g_evict_sink = 0;
static void evict_caches(vector<uint64_t> &buf) {
    uint64_t acc = 0;
    for (size_t i = 0; i < buf.size(); i += 8) {
        buf[i] += 1;
        acc ^= buf[i];
    }
    g_evict_sink = acc;
}

// Scalar bzip2 CRC-32 & RLE1 (copied from 1229a0eb strictly for the scalar-delivery bridge row).
struct ScalarBz2Crc {
    uint32_t tab[256];
    ScalarBz2Crc() {
        for (uint32_t i = 0; i < 256; i++) {
            uint32_t c = i << 24;
            for (int k = 0; k < 8; k++)
                c = (c & 0x80000000u) ? ((c << 1) ^ 0x04c11db7u) : (c << 1);
            tab[i] = c;
        }
    }
    uint32_t crc_of(const Byte *p, size_t n) const {
        uint32_t s = 0xffffffffu;
        for (size_t i = 0; i < n; i++)
            s = (s << 8) ^ tab[((s >> 24) ^ p[i]) & 0xffu];
        return ~s;
    }
};
static const ScalarBz2Crc SCALAR_CRC;

static uint64_t fold_words(const Byte *data, size_t n) {
    uint64_t sum = 0;
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        uint64_t w;
        memcpy(&w, data + i, 8);
        sum += w;
    }
    if (i < n) {
        uint64_t tail = 0;
        memcpy(&tail, data + i, n - i);
        sum += tail;
    }
    return sum;
}

static void scalar_unrle_crc_fold(const Byte *rle, size_t rle_len, vector<Byte> &out,
                                  uint32_t &crc_out, uint64_t &fold_out) {
    out.clear();
    out.reserve(rle_len + 4096);
    int last = -1, run_k = 0;
    for (size_t i = 0; i < rle_len; i++) {
        Byte a = rle[i];
        if (run_k == 4) {
            out.insert(out.end(), a, Byte(last));
            run_k = 0;
            last = -1;
        } else {
            out.push_back(a);
            run_k = (int(a) == last) ? run_k + 1 : 1;
            last = a;
        }
    }
    assert(run_k != 4);
    crc_out = SCALAR_CRC.crc_of(out.data(), out.size());
    fold_out = fold_words(out.data(), out.size());
}

// Source builder matching 326bdb12 + 1229a0eb (produces both terminal and rev_terminal).
struct SourceBoth {
    Graph g;
    vector<int> terminal;
    vector<int> rev_terminal;
    int mark = -1;

    SourceBoth(const Block &b, int t, bool need_rev) {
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
                    int px = ~j, w = -rank[px], y = int(rev_terminal.size());
                    if (tail)
                        g.a[g.Y.back()].w += w;
                    else
                        g.Y.push_back(g.add(~y, 0, w, c + 1));
                    tail = true;
                    for (int i = 0; i < w; i++) {
                        rev_terminal.push_back(px + i);
                        rank[px + i] = y + i;
                    }
                }
            }
        }
        assert(rank.size() == rev_terminal.size());
        if (!need_rev)
            rev_terminal.clear();
        terminal = move(rank);
    }
};

static uint64_t book_bytes(const Book &bk, size_t n_output) {
    return bk.a.size() * sizeof(decltype(bk.a)::value_type) +
           bk.r.size() * sizeof(decltype(bk.r)::value_type) +
           bk.stages.size() * sizeof(Stage) + n_output * sizeof(Report);
}

static uint64_t reader_table_bytes(const Book &bk) {
    return bk.r.size() * (sizeof(uint64_t) * 2 + sizeof(Reader<8>::Skip)) +
           bk.a.size() * (sizeof(Reader<8>::View) * 2);
}

// Forward direct-span expander directly into contiguous pre_rle[0..b.n).
// Writes `up` left-to-right and `down` right-to-left in ONE PASS: zero Reader<8>,
// zero down_stack, zero reverse(s). Reuses 1229a0eb's fill_fwd / lazy16 logic.
template <bool LAZY16> struct FwdExpander {
    const Book &bk;
    vector<uint8_t> *memo_ok = nullptr;
    vector<array<Byte, 16>> *memo16 = nullptr;
    uint64_t wire_hops = 0;
    uint64_t rule_calls = 0;

    void fill_fwd(int id, Byte *dst) {
        if (id <= 256) {
            *dst = Byte(id - 1);
            return;
        }
        rule_calls++;
        int total_len = bk.length(id);
        if constexpr (LAZY16) {
            if (total_len <= 16 && (*memo_ok)[id]) {
                memcpy(dst, (*memo16)[id].data(), size_t(total_len));
                return;
            }
        }
        const auto rule = bk.r[id];
        Byte *p = dst;
        if (rule.up.count > 0) {
            int j = rule.up.start;
            for (int c = rule.up.count; c > 0; c--) {
                wire_hops++;
                int cid = bk.a[j].word;
                if (cid <= 256) {
                    *p++ = Byte(cid - 1);
                } else {
                    int clen = bk.length(cid);
                    fill_fwd(cid, p);
                    p += clen;
                }
                j = bk.a[j].prev;
            }
        }
        if (rule.down.count > 0) {
            Byte *q = dst + total_len;
            int j = rule.down.start;
            for (int c = rule.down.count; c > 0; c--) {
                wire_hops++;
                int cid = bk.a[j].word;
                if (cid <= 256) {
                    *--q = Byte(cid - 1);
                } else {
                    int clen = bk.length(cid);
                    q -= clen;
                    fill_fwd(cid, q);
                }
                j = bk.a[j].next;
            }
        }
        if constexpr (LAZY16) {
            if (total_len <= 16) {
                memcpy((*memo16)[id].data(), dst, size_t(total_len));
                (*memo_ok)[id] = 1;
            }
        }
    }
};

struct WordSlot {
    array<Byte, 16> bytes;
    uint32_t off;
    uint32_t len;
};

struct PortStep {
    uint32_t next_x;
    uint32_t ri;
};

// Pre-built supplied structures for one block at threshold t.
struct SuppliedBlock {
    int n = 0;
    uint32_t crc = 0;
    int m = 0;
    int mark = 0;
    Book book;
    vector<Report> output;
    vector<int> terminal;
    vector<int> rev_terminal;

    // Pre-built structures for BOUND arms ONLY (built offline, never credited to working arms)
    vector<WordSlot> words;
    vector<Byte> spelling;
    vector<PortStep> fused_steps; // 8 B/slot: {next_x, ri}

    // Open-style 4B bit-packed edges (when shift + bits(m) <= 32) + compact inline16/lens/long_off
    bool packed4_ok = false;
    uint32_t pack_shift = 0;
    uint32_t pack_mask = 0;
    vector<uint32_t> packed_edges;     // 4 B/slot
    vector<array<Byte, 16>> inline16;  // 16 B/report
    vector<uint8_t> rep_lens;          // 1 B/report (<=16 inline, >16 sentinel 255)
    vector<uint32_t> long_off;         // 4 B/report (offset in spelling)
    vector<uint32_t> long_len;         // 4 B/report (exact len for >16)

    // 4-lane anchors (strictly BOUND: precomputed exact quarter-block split points)
    int n_lanes = 0;
    uint32_t lane_start_x[4] = {};
    uint32_t lane_start_off[4] = {};
    uint32_t lane_steps[4] = {};
    uint64_t total_visits = 0;

    // Ordered phrase stream (strictly BOUND: zero dependent port lookups)
    vector<uint32_t> ordered_ri;

    // Exact pre-RLE1 bytes (for BOUND_ordered_flat_rle & BOUND_footprint_stream)
    vector<Byte> pre_rle;

    // Prebuilt Reader<8> (strictly for BOUND_ref_packed_prepped)
    unique_ptr<Reader<8>> prepped_reader;
    vector<pair<int, int>> prepped_step;
};

struct ArmRow {
    int t = 0;
    string grammar_mode; // "supplied" | "real"
    string eval_class;   // "existing" | "direct_working" | "ideal_bound" | "bridge_scalar"
    string arm;
    double setup_ms = 0;
    double construct_ms = 0;
    double prep_ms = 0;
    double emit_ms = 0;
    double deliver_ms = 0;
    double total_ms = 0;
    uint64_t bytes_grammar_core = 0;
    uint64_t bytes_aux_tables = 0;
    uint64_t bytes_pre_rle = 0;
    uint64_t bytes_plain_out = 0;
    uint64_t wire_hops = 0;
    uint64_t rule_calls = 0;
    uint64_t port_visits = 0;
    int dep_loads_per_visit = 0;
};

static vector<SuppliedBlock> build_supplied(const vector<Block> &blocks, int t,
                                            bool build_prepped_reader) {
    vector<SuppliedBlock> out;
    out.reserve(blocks.size());
    for (const auto &b : blocks) {
        SuppliedBlock sb;
        sb.n = b.n;
        sb.crc = b.crc;
        SourceBoth u(b, t, true);
        sb.m = int(u.terminal.size());
        sb.mark = u.mark;
        sb.terminal = move(u.terminal);
        sb.rev_terminal = move(u.rev_terminal);
        Solver p(move(u.g));
        sb.book = move(p.book);
        sb.output = move(p.output);

        // Compute exact pre_rle and (for t > 0) words / fused_steps / packed4 / 4-lane / ordered_ri
        sb.pre_rle.resize(size_t(b.n));
        FwdExpander<false> exp{sb.book, nullptr, nullptr, 0, 0};

        if (sb.m == 1) {
            int root = sb.output[0].label;
            int rlen = sb.book.length(root);
            exp.fill_fwd(root, sb.pre_rle.data());
            for (int i = rlen; i < b.n; i++)
                sb.pre_rle[i] = sb.pre_rle[i - rlen];
            sb.total_visits = 1;
        } else {
            size_t nrep = sb.output.size();
            sb.words.resize(nrep);
            sb.inline16.resize(nrep);
            sb.rep_lens.resize(nrep);
            sb.long_off.resize(nrep, 0);
            sb.long_len.resize(nrep, 0);
            sb.fused_steps.resize(size_t(sb.m));

            uint32_t shift = 0;
            while ((1u << shift) < nrep)
                shift++;
            uint32_t m_bits = 0;
            while ((1u << m_bits) < uint32_t(sb.m))
                m_bits++;
            sb.packed4_ok = (shift + m_bits <= 32);
            sb.pack_shift = shift;
            sb.pack_mask = shift ? ((1u << shift) - 1u) : 0u;
            if (sb.packed4_ok)
                sb.packed_edges.resize(size_t(sb.m));

            for (size_t ri = 0; ri < nrep; ri++) {
                auto [y, x, w, label] = sb.output[ri];
                int len = sb.book.length(label);
                sb.words[ri].len = uint32_t(len);
                if (len <= 16) {
                    exp.fill_fwd(label, sb.words[ri].bytes.data());
                    sb.inline16[ri] = sb.words[ri].bytes;
                    sb.rep_lens[ri] = uint8_t(len);
                } else {
                    uint32_t off = uint32_t(sb.spelling.size());
                    sb.spelling.resize(off + size_t(len));
                    exp.fill_fwd(label, sb.spelling.data() + off);
                    sb.words[ri].off = off;
                    sb.rep_lens[ri] = 255;
                    sb.long_off[ri] = off;
                    sb.long_len[ri] = uint32_t(len);
                }
                for (int i = 0; i < w; i++) {
                    uint32_t nx = uint32_t(sb.rev_terminal[y + i]);
                    sb.fused_steps[x + i] = {nx, uint32_t(ri)};
                    if (sb.packed4_ok)
                        sb.packed_edges[x + i] = (nx << shift) | uint32_t(ri);
                }
            }

            // Trace orbit once to populate pre_rle, ordered_ri, and exact 4-lane anchors.
            vector<uint32_t> step_x;
            vector<uint32_t> step_off;
            uint32_t x = uint32_t(sb.mark);
            int pos = 0;
            while (pos < b.n) {
                step_x.push_back(x);
                step_off.push_back(uint32_t(pos));
                auto [nx, ri] = sb.fused_steps[x];
                sb.ordered_ri.push_back(ri);
                const WordSlot &ws = sb.words[ri];
                int take = min(int(ws.len), b.n - pos);
                if (ws.len <= 16)
                    memcpy(sb.pre_rle.data() + pos, ws.bytes.data(), size_t(take));
                else
                    memcpy(sb.pre_rle.data() + pos, sb.spelling.data() + ws.off, size_t(take));
                pos += take;
                x = nx;
            }
            sb.total_visits = step_x.size();
            if (step_x.size() >= 16) {
                sb.n_lanes = 4;
                size_t S = step_x.size();
                for (int l = 0; l < 4; l++) {
                    size_t i0 = (S * size_t(l)) / 4;
                    size_t i1 = (S * size_t(l + 1)) / 4;
                    sb.lane_start_x[l] = step_x[i0];
                    sb.lane_start_off[l] = step_off[i0];
                    sb.lane_steps[l] = uint32_t(i1 - i0);
                }
            } else {
                sb.n_lanes = 1;
                sb.lane_start_x[0] = step_x[0];
                sb.lane_start_off[0] = 0;
                sb.lane_steps[0] = uint32_t(step_x.size());
            }
        }

        out.push_back(move(sb));
    }
    if (build_prepped_reader) {
        for (auto &sb : out) {
            sb.prepped_reader = make_unique<Reader<8>>(sb.book);
            sb.prepped_step.resize(size_t(sb.m));
            for (auto [y, x, w, label] : sb.output)
                for (int i = 0; i < w; i++)
                    sb.prepped_step[y + i] = {x + i, label};
        }
    }
    return out;
}

static void verify_output_bytes(const vector<Byte> &got, const vector<Byte> &expected,
                                const string &label) {
    if (got.size() != expected.size() ||
        memcmp(got.data(), expected.data(), expected.size()) != 0) {
        cerr << "MISMATCH in " << label << ": got=" << got.size()
             << " expected=" << expected.size() << "\n";
        exit(1);
    }
}

// Run a timed benchmark helper over `rounds` (after 1 warmup + full byte verification).
template <class Fn>
static ArmRow bench_arm(int t, const string &gmode, const string &eclass, const string &name,
                        int rounds, bool do_evict, vector<uint64_t> &evict_buf,
                        const vector<Byte> &expected_plain, Fn &&fn) {
    vector<Byte> dump;
    ArmRow warm = fn(&dump);
    verify_output_bytes(dump, expected_plain, name);

    vector<double> v_setup, v_constr, v_prep, v_emit, v_deliv, v_total;
    ArmRow last = warm;
    for (int r = 0; r < rounds; r++) {
        if (do_evict)
            evict_caches(evict_buf);
        last = fn(nullptr);
        v_setup.push_back(last.setup_ms);
        v_constr.push_back(last.construct_ms);
        v_prep.push_back(last.prep_ms);
        v_emit.push_back(last.emit_ms);
        v_deliv.push_back(last.deliver_ms);
        v_total.push_back(last.total_ms);
    }
    last.t = t;
    last.grammar_mode = gmode;
    last.eval_class = eclass;
    last.arm = name;
    last.setup_ms = median_vec(v_setup);
    last.construct_ms = median_vec(v_constr);
    last.prep_ms = median_vec(v_prep);
    last.emit_ms = median_vec(v_emit);
    last.deliver_ms = median_vec(v_deliv);
    last.total_ms = median_vec(v_total);
    return last;
}

static void print_csv_header() {
    cout << "t,grammar,class,arm,setup_ms,construct_ms,prep_ms,emit_ms,deliver_ms,total_ms,"
            "bytes_grammar_core,bytes_aux_tables,bytes_pre_rle,bytes_plain_out,"
            "wire_hops,rule_calls,port_visits,dep_loads_per_visit\n";
}

static void print_row(const ArmRow &r) {
    cout << r.t << ',' << r.grammar_mode << ',' << r.eval_class << ',' << r.arm << ',' << fixed
         << setprecision(2) << r.setup_ms << ',' << r.construct_ms << ',' << r.prep_ms << ','
         << r.emit_ms << ',' << r.deliver_ms << ',' << r.total_ms << ',' << r.bytes_grammar_core
         << ',' << r.bytes_aux_tables << ',' << r.bytes_pre_rle << ',' << r.bytes_plain_out << ','
         << r.wire_hops << ',' << r.rule_calls << ',' << r.port_visits << ','
         << r.dep_loads_per_visit << '\n';
    cout.flush();
}

int main(int argc, char **argv) {
    if (argc < 5) {
        cerr << "usage: economics <obs> <plain> <rounds> <thresholds_csv> [include_prepped_reader:0|1]\n";
        return 2;
    }
    const string obs_path = argv[1];
    const string plain_path = argv[2];
    const int rounds = atoi(argv[3]);
    const string thresh_csv = argv[4];
    const bool include_prepped_reader = (argc >= 6) ? (atoi(argv[5]) != 0) : false;

    vector<int> thresholds;
    {
        stringstream ss(thresh_csv);
        string tok;
        while (getline(ss, tok, ','))
            if (!tok.empty())
                thresholds.push_back(stoi(tok));
    }

    vector<Block> blocks;
    {
        ifstream in(obs_path, ios::binary);
        assert(in && "cannot open obs");
        Block b;
        while (b.read(in))
            blocks.push_back(move(b));
    }
    vector<Byte> expected_plain;
    {
        ifstream in(plain_path, ios::binary);
        assert(in && "cannot open plain");
        in.seekg(0, ios::end);
        size_t sz = size_t(in.tellg());
        in.seekg(0, ios::beg);
        expected_plain.resize(sz);
        in.read((char *)expected_plain.data(), streamsize(sz));
    }
    cerr << "Loaded " << blocks.size() << " blocks, expected plain=" << expected_plain.size()
         << " B, rounds=" << rounds << "\n";

    RleBuf *rle_buf = mibz2_rle_buf_new();
    vector<uint64_t> evict_buf(8 * 1024 * 1024, 0); // 64 MiB eviction sweep
    vector<Byte> pre_buf(900064);
    vector<Byte> scalar_out;

    auto finish_simd = [&](const Byte *rle_ptr, size_t rle_len, uint32_t expected_crc,
                           vector<Byte> *dump, uint64_t &plain_bytes, uint64_t &fold_acc) {
        uint32_t crc = 0;
        const uint8_t *out_ptr = nullptr;
        size_t out_len = 0;
        uint64_t fold = 0;
        int rc = mibz2_unrle_crc_fold(rle_buf, rle_ptr, rle_len, &crc, &out_ptr, &out_len, &fold);
        assert(rc == 0 && crc == expected_crc);
        plain_bytes += out_len;
        fold_acc += fold;
        if (dump)
            dump->insert(dump->end(), out_ptr, out_ptr + out_len);
    };

    print_csv_header();

    for (int t : thresholds) {
        cerr << "=== Building supplied grammars for t=" << t << " ===\n";
        auto supplied = build_supplied(blocks, t, include_prepped_reader);
        uint64_t total_packed4_ok = 0, total_multi = 0;
        for (const auto &sb : supplied) {
            if (sb.m > 1) {
                total_multi++;
                if (sb.packed4_ok)
                    total_packed4_ok++;
            }
        }
        cerr << "t=" << t << ": multi-port blocks=" << total_multi
             << ", packed4_ok=" << total_packed4_ok << "\n";

        // =========================================================================
        // STAGE 0: SUPPLIED-GRAMMAR IDEALISED BOUNDS (Headroom First! Strictly BOUND)
        // =========================================================================

        // 0a. BOUND_ordered_flat_rle: pure matched AVX2 RLE1 + PCLMUL CRC + fold floor
        {
            auto row = bench_arm(
                t, "supplied", "ideal_bound", "BOUND_ordered_flat_rle", rounds, true, evict_buf,
                expected_plain, [&](vector<Byte> *dump) {
                    ArmRow m;
                    uint64_t fold_acc = 0;
                    for (const auto &sb : supplied) {
                        auto t0 = Clock::now();
                        finish_simd(sb.pre_rle.data(), sb.pre_rle.size(), sb.crc, dump,
                                    m.bytes_plain_out, fold_acc);
                        auto t1 = Clock::now();
                        m.deliver_ms += ms_since(t0, t1);
                        m.total_ms += ms_since(t0, t1);
                        m.bytes_pre_rle += sb.pre_rle.size();
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }

        // 0b. BOUND_footprint_stream: stream-read actual Book delivery footprint + RLE1+CRC floor
        {
            auto row = bench_arm(
                t, "supplied", "ideal_bound", "BOUND_footprint_stream", rounds, true, evict_buf,
                expected_plain, [&](vector<Byte> *dump) {
                    ArmRow m;
                    uint64_t fold_acc = 0, fp_acc = 0;
                    for (const auto &sb : supplied) {
                        auto t0 = Clock::now();
                        const Byte *pa = reinterpret_cast<const Byte *>(sb.book.a.data());
                        size_t sa = sb.book.a.size() * sizeof(decltype(sb.book.a)::value_type);
                        for (size_t i = 0; i < sa; i += 64)
                            fp_acc += pa[i];
                        const Byte *pr = reinterpret_cast<const Byte *>(sb.book.r.data());
                        size_t sr = sb.book.r.size() * sizeof(decltype(sb.book.r)::value_type);
                        for (size_t i = 0; i < sr; i += 64)
                            fp_acc += pr[i];
                        auto t1 = Clock::now();
                        finish_simd(sb.pre_rle.data(), sb.pre_rle.size(), sb.crc, dump,
                                    m.bytes_plain_out, fold_acc);
                        auto t2 = Clock::now();
                        m.emit_ms += ms_since(t0, t1);
                        m.deliver_ms += ms_since(t1, t2);
                        m.total_ms += ms_since(t0, t2);
                        m.bytes_grammar_core += book_bytes(sb.book, sb.output.size());
                        m.bytes_pre_rle += sb.pre_rle.size();
                    }
                    g_evict_sink ^= (fold_acc ^ fp_acc);
                    return m;
                });
            print_row(row);
        }

        if (t > 0) {
            // 0c. BOUND_ordered_t16_phrases: ZERO dependent port lookups; sequential ordered
            // report_id stream + unique phrase gathers -> pre_rle -> AVX2 RLE1 + PCLMUL CRC.
            {
                auto row = bench_arm(
                    t, "supplied", "ideal_bound", "BOUND_ordered_phrases", rounds, true, evict_buf,
                    expected_plain, [&](vector<Byte> *dump) {
                        ArmRow m;
                        m.dep_loads_per_visit = 1; // phrase lookup only (sequential id stream)
                        uint64_t fold_acc = 0;
                        for (const auto &sb : supplied) {
                            auto t0 = Clock::now();
                            if (sb.m == 1) {
                                memcpy(pre_buf.data(), sb.pre_rle.data(), size_t(sb.n));
                            } else {
                                Byte *dst = pre_buf.data();
                                Byte *end = dst + sb.n;
                                const uint32_t *seq = sb.ordered_ri.data();
                                size_t cnt = sb.ordered_ri.size();
                                const auto *inl = sb.inline16.data();
                                const auto *lens = sb.rep_lens.data();
                                const auto *loff = sb.long_off.data();
                                const auto *llen = sb.long_len.data();
                                const Byte *sp = sb.spelling.data();
                                for (size_t i = 0; i < cnt; i++) {
                                    uint32_t ri = seq[i];
                                    uint8_t l = lens[ri];
                                    if (l <= 16) {
                                        memcpy(dst, inl[ri].data(), 16);
                                        dst += l;
                                    } else {
                                        uint32_t fl = llen[ri];
                                        uint32_t take = min(fl, uint32_t(end - dst));
                                        memcpy(dst, sp + loff[ri], take);
                                        dst += take;
                                    }
                                }
                            }
                            auto t1 = Clock::now();
                            finish_simd(pre_buf.data(), size_t(sb.n), sb.crc, dump,
                                        m.bytes_plain_out, fold_acc);
                            auto t2 = Clock::now();
                            m.emit_ms += ms_since(t0, t1);
                            m.deliver_ms += ms_since(t1, t2);
                            m.total_ms += ms_since(t0, t2);
                            m.bytes_grammar_core +=
                                sb.ordered_ri.size() * sizeof(uint32_t);
                            m.bytes_aux_tables +=
                                sb.inline16.size() * 16 + sb.rep_lens.size() +
                                sb.long_off.size() * 8 + sb.spelling.size();
                            m.bytes_pre_rle += size_t(sb.n);
                            m.port_visits += sb.total_visits;
                        }
                        g_evict_sink ^= fold_acc;
                        return m;
                    });
                print_row(row);
            }

            // 0d. BOUND_t16_fused2load_1lane: 8B PortStep{next_x, ri} + WordSlot, 1 lane
            {
                auto row = bench_arm(
                    t, "supplied", "ideal_bound", "BOUND_fused2load_1lane", rounds, true,
                    evict_buf, expected_plain, [&](vector<Byte> *dump) {
                        ArmRow m;
                        m.dep_loads_per_visit = 2;
                        uint64_t fold_acc = 0;
                        for (const auto &sb : supplied) {
                            auto t0 = Clock::now();
                            if (sb.m == 1) {
                                memcpy(pre_buf.data(), sb.pre_rle.data(), size_t(sb.n));
                            } else {
                                Byte *dst = pre_buf.data();
                                Byte *end = dst + sb.n;
                                const PortStep *st = sb.fused_steps.data();
                                const auto *inl = sb.inline16.data();
                                const auto *lens = sb.rep_lens.data();
                                const auto *loff = sb.long_off.data();
                                const auto *llen = sb.long_len.data();
                                const Byte *sp = sb.spelling.data();
                                uint32_t x = uint32_t(sb.mark);
                                while (dst < end) {
                                    PortStep ps = st[x];
                                    uint32_t ri = ps.ri;
                                    uint8_t l = lens[ri];
                                    if (l <= 16) {
                                        memcpy(dst, inl[ri].data(), 16);
                                        dst += l;
                                    } else {
                                        uint32_t fl = llen[ri];
                                        uint32_t take = min(fl, uint32_t(end - dst));
                                        memcpy(dst, sp + loff[ri], take);
                                        dst += take;
                                    }
                                    x = ps.next_x;
                                }
                            }
                            auto t1 = Clock::now();
                            finish_simd(pre_buf.data(), size_t(sb.n), sb.crc, dump,
                                        m.bytes_plain_out, fold_acc);
                            auto t2 = Clock::now();
                            m.emit_ms += ms_since(t0, t1);
                            m.deliver_ms += ms_since(t1, t2);
                            m.total_ms += ms_since(t0, t2);
                            m.bytes_grammar_core +=
                                sb.fused_steps.size() * sizeof(PortStep);
                            m.bytes_aux_tables +=
                                sb.inline16.size() * 16 + sb.rep_lens.size() +
                                sb.long_off.size() * 8 + sb.spelling.size();
                            m.bytes_pre_rle += size_t(sb.n);
                            m.port_visits += sb.total_visits;
                        }
                        g_evict_sink ^= fold_acc;
                        return m;
                    });
                print_row(row);
            }

            // 0e. BOUND_t16_packed4b_1lane: Open-footprint 4B bit-packed edge + inline16, 1 lane
            {
                auto row = bench_arm(
                    t, "supplied", "ideal_bound", "BOUND_packed4b_1lane", rounds, true, evict_buf,
                    expected_plain, [&](vector<Byte> *dump) {
                        ArmRow m;
                        m.dep_loads_per_visit = 2;
                        uint64_t fold_acc = 0;
                        for (const auto &sb : supplied) {
                            auto t0 = Clock::now();
                            if (sb.m == 1) {
                                memcpy(pre_buf.data(), sb.pre_rle.data(), size_t(sb.n));
                            } else if (sb.packed4_ok) {
                                Byte *dst = pre_buf.data();
                                Byte *end = dst + sb.n;
                                const uint32_t *ed = sb.packed_edges.data();
                                const uint32_t sh = sb.pack_shift, msk = sb.pack_mask;
                                const auto *inl = sb.inline16.data();
                                const auto *lens = sb.rep_lens.data();
                                const auto *loff = sb.long_off.data();
                                const auto *llen = sb.long_len.data();
                                const Byte *sp = sb.spelling.data();
                                uint32_t x = uint32_t(sb.mark);
                                while (dst < end) {
                                    uint32_t e = ed[x];
                                    uint32_t ri = e & msk;
                                    uint8_t l = lens[ri];
                                    if (l <= 16) {
                                        memcpy(dst, inl[ri].data(), 16);
                                        dst += l;
                                    } else {
                                        uint32_t fl = llen[ri];
                                        uint32_t take = min(fl, uint32_t(end - dst));
                                        memcpy(dst, sp + loff[ri], take);
                                        dst += take;
                                    }
                                    x = e >> sh;
                                }
                            } else {
                                Byte *dst = pre_buf.data();
                                Byte *end = dst + sb.n;
                                const PortStep *st = sb.fused_steps.data();
                                const auto *inl = sb.inline16.data();
                                const auto *lens = sb.rep_lens.data();
                                const auto *loff = sb.long_off.data();
                                const auto *llen = sb.long_len.data();
                                const Byte *sp = sb.spelling.data();
                                uint32_t x = uint32_t(sb.mark);
                                while (dst < end) {
                                    PortStep ps = st[x];
                                    uint32_t ri = ps.ri;
                                    uint8_t l = lens[ri];
                                    if (l <= 16) {
                                        memcpy(dst, inl[ri].data(), 16);
                                        dst += l;
                                    } else {
                                        uint32_t fl = llen[ri];
                                        uint32_t take = min(fl, uint32_t(end - dst));
                                        memcpy(dst, sp + loff[ri], take);
                                        dst += take;
                                    }
                                    x = ps.next_x;
                                }
                            }
                            auto t1 = Clock::now();
                            finish_simd(pre_buf.data(), size_t(sb.n), sb.crc, dump,
                                        m.bytes_plain_out, fold_acc);
                            auto t2 = Clock::now();
                            m.emit_ms += ms_since(t0, t1);
                            m.deliver_ms += ms_since(t1, t2);
                            m.total_ms += ms_since(t0, t2);
                            m.bytes_grammar_core += sb.packed4_ok
                                                        ? sb.packed_edges.size() * sizeof(uint32_t)
                                                        : sb.fused_steps.size() * sizeof(PortStep);
                            m.bytes_aux_tables +=
                                sb.inline16.size() * 16 + sb.rep_lens.size() +
                                sb.long_off.size() * 8 + sb.spelling.size();
                            m.bytes_pre_rle += size_t(sb.n);
                            m.port_visits += sb.total_visits;
                        }
                        g_evict_sink ^= fold_acc;
                        return m;
                    });
                print_row(row);
            }

            // 0f. BOUND_t16_packed4b_4lane: Open-footprint 4B bit-packed edge + 4-lane MLP
            // with supplied exact quarter-block anchors writing directly to final pre_rle offsets.
            {
                auto row = bench_arm(
                    t, "supplied", "ideal_bound", "BOUND_packed4b_4lane", rounds, true, evict_buf,
                    expected_plain, [&](vector<Byte> *dump) {
                        ArmRow m;
                        m.dep_loads_per_visit = 2;
                        uint64_t fold_acc = 0;
                        for (const auto &sb : supplied) {
                            auto t0 = Clock::now();
                            if (sb.m == 1) {
                                memcpy(pre_buf.data(), sb.pre_rle.data(), size_t(sb.n));
                            } else if (sb.n_lanes == 4 && sb.packed4_ok) {
                                const uint32_t *ed = sb.packed_edges.data();
                                const uint32_t sh = sb.pack_shift, msk = sb.pack_mask;
                                const auto *inl = sb.inline16.data();
                                const auto *lens = sb.rep_lens.data();
                                const auto *loff = sb.long_off.data();
                                const auto *llen = sb.long_len.data();
                                const Byte *sp = sb.spelling.data();
                                Byte *base = pre_buf.data();
                                Byte *end = base + sb.n;

                                uint32_t x0 = sb.lane_start_x[0], x1 = sb.lane_start_x[1],
                                         x2 = sb.lane_start_x[2], x3 = sb.lane_start_x[3];
                                Byte *d0 = base + sb.lane_start_off[0];
                                Byte *d1 = base + sb.lane_start_off[1];
                                Byte *d2 = base + sb.lane_start_off[2];
                                Byte *d3 = base + sb.lane_start_off[3];
                                Byte *lend0 = base + sb.lane_start_off[1];
                                Byte *lend1 = base + sb.lane_start_off[2];
                                Byte *lend2 = base + sb.lane_start_off[3];
                                Byte *lend3 = end;
                                uint32_t s0 = sb.lane_steps[0], s1 = sb.lane_steps[1],
                                         s2 = sb.lane_steps[2], s3 = sb.lane_steps[3];
                                uint32_t common = min({s0, s1, s2, s3});

                                auto emit_one = [&](uint32_t e, Byte *&d, Byte *lend) {
                                    uint32_t ri = e & msk;
                                    uint8_t l = lens[ri];
                                    if (l <= 16) {
                                        if (d + 16 <= lend)
                                            memcpy(d, inl[ri].data(), 16);
                                        else
                                            memcpy(d, inl[ri].data(), size_t(l));
                                        d += l;
                                    } else {
                                        uint32_t fl = llen[ri];
                                        uint32_t take = min(fl, uint32_t(lend - d));
                                        memcpy(d, sp + loff[ri], take);
                                        d += take;
                                    }
                                };

                                for (uint32_t i = 0; i < common; i++) {
                                    uint32_t e0 = ed[x0];
                                    uint32_t e1 = ed[x1];
                                    uint32_t e2 = ed[x2];
                                    uint32_t e3 = ed[x3];
                                    x0 = e0 >> sh;
                                    x1 = e1 >> sh;
                                    x2 = e2 >> sh;
                                    x3 = e3 >> sh;
                                    emit_one(e0, d0, lend0);
                                    emit_one(e1, d1, lend1);
                                    emit_one(e2, d2, lend2);
                                    emit_one(e3, d3, lend3);
                                }
                                auto finish_lane = [&](uint32_t x, Byte *d, Byte *lend, uint32_t rem) {
                                    while (rem--) {
                                        uint32_t e = ed[x];
                                        x = e >> sh;
                                        emit_one(e, d, lend);
                                    }
                                };
                                finish_lane(x0, d0, lend0, s0 - common);
                                finish_lane(x1, d1, lend1, s1 - common);
                                finish_lane(x2, d2, lend2, s2 - common);
                                finish_lane(x3, d3, lend3, s3 - common);
                            } else {
                                // Small block or >32-bit fallback
                                Byte *dst = pre_buf.data();
                                Byte *end = dst + sb.n;
                                const PortStep *st = sb.fused_steps.data();
                                const auto *inl = sb.inline16.data();
                                const auto *lens = sb.rep_lens.data();
                                const auto *loff = sb.long_off.data();
                                const auto *llen = sb.long_len.data();
                                const Byte *sp = sb.spelling.data();
                                uint32_t x = uint32_t(sb.mark);
                                while (dst < end) {
                                    PortStep ps = st[x];
                                    uint32_t ri = ps.ri;
                                    uint8_t l = lens[ri];
                                    if (l <= 16) {
                                        uint32_t take = min(uint32_t(l), uint32_t(end - dst));
                                        memcpy(dst, inl[ri].data(), take);
                                        dst += take;
                                    } else {
                                        uint32_t fl = llen[ri];
                                        uint32_t take = min(fl, uint32_t(end - dst));
                                        memcpy(dst, sp + loff[ri], take);
                                        dst += take;
                                    }
                                    x = ps.next_x;
                                }
                            }
                            auto t1 = Clock::now();
                            finish_simd(pre_buf.data(), size_t(sb.n), sb.crc, dump,
                                        m.bytes_plain_out, fold_acc);
                            auto t2 = Clock::now();
                            m.emit_ms += ms_since(t0, t1);
                            m.deliver_ms += ms_since(t1, t2);
                            m.total_ms += ms_since(t0, t2);
                            m.bytes_grammar_core += sb.packed4_ok
                                                        ? sb.packed_edges.size() * sizeof(uint32_t)
                                                        : sb.fused_steps.size() * sizeof(PortStep);
                            m.bytes_aux_tables +=
                                sb.inline16.size() * 16 + sb.rep_lens.size() +
                                sb.long_off.size() * 8 + sb.spelling.size();
                            m.bytes_pre_rle += size_t(sb.n);
                            m.port_visits += sb.total_visits;
                        }
                        g_evict_sink ^= fold_acc;
                        return m;
                    });
                print_row(row);
            }
        }

        // =========================================================================
        // ROW 1 (SUPPLIED GRAMMAR) x WORKING EVALUATORS (Existing vs Direct-Span)
        // =========================================================================

        // 1a. Supplied x Existing (Reader<8>, prep timed inside!)
        {
            auto row = bench_arm(
                t, "supplied", "existing", "S_ref_packed", rounds, true, evict_buf, expected_plain,
                [&](vector<Byte> *dump) {
                    ArmRow m;
                    uint64_t fold_acc = 0;
                    for (const auto &sb : supplied) {
                        auto t0 = Clock::now();
                        Reader<8> reader(sb.book);
                        vector<pair<int, int>> step(static_cast<size_t>(sb.m));
                        for (auto [y, x, w, label] : sb.output)
                            for (int i = 0; i < w; i++)
                                step[y + i] = {x + i, label};
                        auto t1 = Clock::now();
                        int j = sb.mark, k = 0;
                        uint64_t visits = 0;
                        do {
                            auto [x, id] = step[sb.terminal[j]];
                            reader.visit(id, pre_buf.data() + k);
                            k += sb.book.length(id);
                            j = x;
                            visits++;
                        } while (j != sb.mark);
                        reverse(pre_buf.begin(), pre_buf.begin() + k);
                        for (int i = k; i < sb.n; i++)
                            pre_buf[i] = pre_buf[i - k];
                        auto t2 = Clock::now();
                        finish_simd(pre_buf.data(), size_t(sb.n), sb.crc, dump, m.bytes_plain_out,
                                    fold_acc);
                        auto t3 = Clock::now();
                        m.prep_ms += ms_since(t0, t1);
                        m.emit_ms += ms_since(t1, t2);
                        m.deliver_ms += ms_since(t2, t3);
                        m.total_ms += ms_since(t0, t3);
                        m.bytes_grammar_core += book_bytes(sb.book, sb.output.size()) +
                                                sb.terminal.size() * sizeof(int);
                        m.bytes_aux_tables +=
                            reader_table_bytes(sb.book) + step.size() * sizeof(pair<int, int>);
                        m.bytes_pre_rle += size_t(sb.n) * 2; // write + reverse
                        m.wire_hops += uint64_t(reader.steps);
                        m.rule_calls += uint64_t(reader.calls);
                        m.port_visits += visits;
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }

        // Optional BOUND: pre-prepared Reader<8> (isolates Reader<8> emit from Reader<8> build!)
        if (include_prepped_reader) {
            auto row = bench_arm(
                t, "supplied", "ideal_bound", "BOUND_ref_packed_prepped", rounds, true, evict_buf,
                expected_plain, [&](vector<Byte> *dump) {
                    ArmRow m;
                    uint64_t fold_acc = 0;
                    for (const auto &sb : supplied) {
                        auto t0 = Clock::now();
                        Reader<8> &reader = *sb.prepped_reader;
                        long long s0 = reader.steps, c0 = reader.calls;
                        int j = sb.mark, k = 0;
                        uint64_t visits = 0;
                        do {
                            auto [x, id] = sb.prepped_step[sb.terminal[j]];
                            reader.visit(id, pre_buf.data() + k);
                            k += sb.book.length(id);
                            j = x;
                            visits++;
                        } while (j != sb.mark);
                        reverse(pre_buf.begin(), pre_buf.begin() + k);
                        for (int i = k; i < sb.n; i++)
                            pre_buf[i] = pre_buf[i - k];
                        auto t1 = Clock::now();
                        finish_simd(pre_buf.data(), size_t(sb.n), sb.crc, dump, m.bytes_plain_out,
                                    fold_acc);
                        auto t2 = Clock::now();
                        m.emit_ms += ms_since(t0, t1);
                        m.deliver_ms += ms_since(t1, t2);
                        m.total_ms += ms_since(t0, t2);
                        m.bytes_grammar_core += book_bytes(sb.book, sb.output.size()) +
                                                sb.terminal.size() * sizeof(int);
                        m.bytes_aux_tables += reader_table_bytes(sb.book) +
                                              sb.prepped_step.size() * sizeof(pair<int, int>);
                        m.bytes_pre_rle += size_t(sb.n) * 2;
                        m.wire_hops += uint64_t(reader.steps - s0);
                        m.rule_calls += uint64_t(reader.calls - c0);
                        m.port_visits += visits;
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }

        // 1b. Supplied x Direct_fwd_flat (reused from 1229a0eb: zero Reader<8>, zero reverse(s))
        {
            auto row = bench_arm(
                t, "supplied", "direct_working", "S_direct_fwd_flat", rounds, true, evict_buf,
                expected_plain, [&](vector<Byte> *dump) {
                    ArmRow m;
                    uint64_t fold_acc = 0;
                    for (const auto &sb : supplied) {
                        auto t0 = Clock::now();
                        vector<pair<int, int>> rev_step;
                        if (sb.m > 1) {
                            rev_step.resize(size_t(sb.m));
                            for (auto [y, x, w, label] : sb.output)
                                for (int i = 0; i < w; i++)
                                    rev_step[x + i] = {sb.rev_terminal[y + i], label};
                        }
                        auto t1 = Clock::now();
                        FwdExpander<false> exp{sb.book, nullptr, nullptr, 0, 0};
                        uint64_t visits = 0;
                        if (sb.m == 1) {
                            int root = sb.output[0].label;
                            int rlen = sb.book.length(root);
                            exp.fill_fwd(root, pre_buf.data());
                            for (int i = rlen; i < sb.n; i++)
                                pre_buf[i] = pre_buf[i - rlen];
                            visits = 1;
                        } else {
                            int x = sb.mark, pos = 0;
                            while (pos < sb.n) {
                                auto [nx, label] = rev_step[x];
                                int len = sb.book.length(label);
                                if (pos + len <= sb.n) {
                                    exp.fill_fwd(label, pre_buf.data() + pos);
                                    pos += len;
                                } else {
                                    vector<Byte> tmp(static_cast<size_t>(len));
                                    exp.fill_fwd(label, tmp.data());
                                    memcpy(pre_buf.data() + pos, tmp.data(), size_t(sb.n - pos));
                                    pos = sb.n;
                                }
                                x = nx;
                                visits++;
                            }
                        }
                        auto t2 = Clock::now();
                        finish_simd(pre_buf.data(), size_t(sb.n), sb.crc, dump, m.bytes_plain_out,
                                    fold_acc);
                        auto t3 = Clock::now();
                        m.prep_ms += ms_since(t0, t1);
                        m.emit_ms += ms_since(t1, t2);
                        m.deliver_ms += ms_since(t2, t3);
                        m.total_ms += ms_since(t0, t3);
                        m.bytes_grammar_core += book_bytes(sb.book, sb.output.size()) +
                                                sb.rev_terminal.size() * sizeof(int);
                        m.bytes_aux_tables += rev_step.size() * sizeof(pair<int, int>);
                        m.bytes_pre_rle += size_t(sb.n);
                        m.wire_hops += exp.wire_hops;
                        m.rule_calls += exp.rule_calls;
                        m.port_visits += visits;
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }

        // 1c. Supplied x Direct_fwd_lazy16 (reused from 1229a0eb)
        {
            auto row = bench_arm(
                t, "supplied", "direct_working", "S_direct_fwd_lazy16", rounds, true, evict_buf,
                expected_plain, [&](vector<Byte> *dump) {
                    ArmRow m;
                    uint64_t fold_acc = 0;
                    for (const auto &sb : supplied) {
                        auto t0 = Clock::now();
                        vector<pair<int, int>> rev_step;
                        if (sb.m > 1) {
                            rev_step.resize(size_t(sb.m));
                            for (auto [y, x, w, label] : sb.output)
                                for (int i = 0; i < w; i++)
                                    rev_step[x + i] = {sb.rev_terminal[y + i], label};
                        }
                        vector<uint8_t> memo_ok(sb.book.r.size(), 0);
                        vector<array<Byte, 16>> memo16(sb.book.r.size());
                        auto t1 = Clock::now();
                        FwdExpander<true> exp{sb.book, &memo_ok, &memo16, 0, 0};
                        uint64_t visits = 0;
                        if (sb.m == 1) {
                            int root = sb.output[0].label;
                            int rlen = sb.book.length(root);
                            exp.fill_fwd(root, pre_buf.data());
                            for (int i = rlen; i < sb.n; i++)
                                pre_buf[i] = pre_buf[i - rlen];
                            visits = 1;
                        } else {
                            int x = sb.mark, pos = 0;
                            while (pos < sb.n) {
                                auto [nx, label] = rev_step[x];
                                int len = sb.book.length(label);
                                if (pos + len <= sb.n) {
                                    exp.fill_fwd(label, pre_buf.data() + pos);
                                    pos += len;
                                } else {
                                    vector<Byte> tmp(static_cast<size_t>(len));
                                    exp.fill_fwd(label, tmp.data());
                                    memcpy(pre_buf.data() + pos, tmp.data(), size_t(sb.n - pos));
                                    pos = sb.n;
                                }
                                x = nx;
                                visits++;
                            }
                        }
                        auto t2 = Clock::now();
                        finish_simd(pre_buf.data(), size_t(sb.n), sb.crc, dump, m.bytes_plain_out,
                                    fold_acc);
                        auto t3 = Clock::now();
                        m.prep_ms += ms_since(t0, t1);
                        m.emit_ms += ms_since(t1, t2);
                        m.deliver_ms += ms_since(t2, t3);
                        m.total_ms += ms_since(t0, t3);
                        uint64_t filled = 0;
                        for (auto ok : memo_ok)
                            filled += ok;
                        m.bytes_grammar_core += book_bytes(sb.book, sb.output.size()) +
                                                sb.rev_terminal.size() * sizeof(int);
                        m.bytes_aux_tables += rev_step.size() * sizeof(pair<int, int>) +
                                              memo_ok.size() + filled * 16;
                        m.bytes_pre_rle += size_t(sb.n);
                        m.wire_hops += exp.wire_hops;
                        m.rule_calls += exp.rule_calls;
                        m.port_visits += visits;
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }

        // 1d. Supplied x Direct_report_inline16 (working writer: prep timed inside! t > 0)
        if (t > 0) {
            auto row = bench_arm(
                t, "supplied", "direct_working", "S_direct_report_inline16_fused", rounds, true,
                evict_buf, expected_plain, [&](vector<Byte> *dump) {
                    ArmRow m;
                    m.dep_loads_per_visit = 2;
                    uint64_t fold_acc = 0;
                    for (const auto &sb : supplied) {
                        auto t0 = Clock::now();
                        size_t nrep = sb.output.size();
                        vector<array<Byte, 16>> inl;
                        vector<uint8_t> lens;
                        vector<uint32_t> loff, llen;
                        vector<Byte> sp;
                        vector<uint32_t> packed;
                        vector<PortStep> fused;
                        bool p4 = false;
                        uint32_t sh = 0, msk = 0;
                        FwdExpander<false> exp{sb.book, nullptr, nullptr, 0, 0};
                        if (sb.m > 1) {
                            inl.resize(nrep);
                            lens.resize(nrep);
                            loff.resize(nrep, 0);
                            llen.resize(nrep, 0);
                            while ((1u << sh) < nrep)
                                sh++;
                            uint32_t mb = 0;
                            while ((1u << mb) < uint32_t(sb.m))
                                mb++;
                            p4 = (sh + mb <= 32);
                            msk = sh ? ((1u << sh) - 1u) : 0u;
                            if (p4)
                                packed.resize(size_t(sb.m));
                            else
                                fused.resize(size_t(sb.m));
                            for (size_t ri = 0; ri < nrep; ri++) {
                                auto [y, x, w, label] = sb.output[ri];
                                int len = sb.book.length(label);
                                if (len <= 16) {
                                    exp.fill_fwd(label, inl[ri].data());
                                    lens[ri] = uint8_t(len);
                                } else {
                                    uint32_t off = uint32_t(sp.size());
                                    sp.resize(off + size_t(len));
                                    exp.fill_fwd(label, sp.data() + off);
                                    lens[ri] = 255;
                                    loff[ri] = off;
                                    llen[ri] = uint32_t(len);
                                }
                                if (p4) {
                                    for (int i = 0; i < w; i++)
                                        packed[x + i] =
                                            (uint32_t(sb.rev_terminal[y + i]) << sh) |
                                            uint32_t(ri);
                                } else {
                                    for (int i = 0; i < w; i++)
                                        fused[x + i] = {uint32_t(sb.rev_terminal[y + i]),
                                                        uint32_t(ri)};
                                }
                            }
                        }
                        auto t1 = Clock::now();
                        uint64_t visits = 0;
                        if (sb.m == 1) {
                            int root = sb.output[0].label;
                            int rlen = sb.book.length(root);
                            exp.fill_fwd(root, pre_buf.data());
                            for (int i = rlen; i < sb.n; i++)
                                pre_buf[i] = pre_buf[i - rlen];
                            visits = 1;
                        } else if (p4) {
                            Byte *dst = pre_buf.data(), *end = dst + sb.n;
                            uint32_t x = uint32_t(sb.mark);
                            while (dst < end) {
                                uint32_t e = packed[x];
                                uint32_t ri = e & msk;
                                uint8_t l = lens[ri];
                                if (l <= 16) {
                                    memcpy(dst, inl[ri].data(), 16);
                                    dst += l;
                                } else {
                                    uint32_t take = min(llen[ri], uint32_t(end - dst));
                                    memcpy(dst, sp.data() + loff[ri], take);
                                    dst += take;
                                }
                                x = e >> sh;
                                visits++;
                            }
                        } else {
                            Byte *dst = pre_buf.data(), *end = dst + sb.n;
                            uint32_t x = uint32_t(sb.mark);
                            while (dst < end) {
                                PortStep ps = fused[x];
                                uint32_t ri = ps.ri;
                                uint8_t l = lens[ri];
                                if (l <= 16) {
                                    memcpy(dst, inl[ri].data(), 16);
                                    dst += l;
                                } else {
                                    uint32_t take = min(llen[ri], uint32_t(end - dst));
                                    memcpy(dst, sp.data() + loff[ri], take);
                                    dst += take;
                                }
                                x = ps.next_x;
                                visits++;
                            }
                        }
                        auto t2 = Clock::now();
                        finish_simd(pre_buf.data(), size_t(sb.n), sb.crc, dump, m.bytes_plain_out,
                                    fold_acc);
                        auto t3 = Clock::now();
                        m.prep_ms += ms_since(t0, t1);
                        m.emit_ms += ms_since(t1, t2);
                        m.deliver_ms += ms_since(t2, t3);
                        m.total_ms += ms_since(t0, t3);
                        m.bytes_grammar_core += book_bytes(sb.book, sb.output.size()) +
                                                sb.rev_terminal.size() * sizeof(int);
                        m.bytes_aux_tables +=
                            (p4 ? packed.size() * 4 : fused.size() * sizeof(PortStep)) +
                            inl.size() * 16 + lens.size() + loff.size() * 8 + sp.size();
                        m.bytes_pre_rle += size_t(sb.n);
                        m.wire_hops += exp.wire_hops;
                        m.rule_calls += exp.rule_calls;
                        m.port_visits += visits;
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }

        // Free supplied before running Real row to keep peak RSS modest.
        supplied.clear();
        supplied.shrink_to_fit();

        // =========================================================================
        // ROW 2 (REAL GRAMMAR) x WORKING EVALUATORS (Existing vs Direct-Span)
        // =========================================================================

        // 2a. Real x Existing (Reader<8> + matched AVX2 RLE1 + PCLMUL CRC)
        {
            auto row = bench_arm(
                t, "real", "existing", "R_ref_packed", rounds, false, evict_buf, expected_plain,
                [&](vector<Byte> *dump) {
                    ArmRow m;
                    uint64_t fold_acc = 0;
                    for (const auto &b : blocks) {
                        auto t0 = Clock::now();
                        SourceBoth u(b, t, false);
                        auto t1 = Clock::now();
                        Solver p(move(u.g));
                        auto t2 = Clock::now();
                        Reader<8> reader(p.book);
                        int nm = int(u.terminal.size());
                        vector<pair<int, int>> step(static_cast<size_t>(nm));
                        for (auto [y, x, w, label] : p.output)
                            for (int i = 0; i < w; i++)
                                step[y + i] = {x + i, label};
                        auto t3 = Clock::now();
                        int j = u.mark, k = 0;
                        uint64_t visits = 0;
                        do {
                            auto [x, id] = step[u.terminal[j]];
                            reader.visit(id, pre_buf.data() + k);
                            k += p.book.length(id);
                            j = x;
                            visits++;
                        } while (j != u.mark);
                        reverse(pre_buf.begin(), pre_buf.begin() + k);
                        for (int i = k; i < b.n; i++)
                            pre_buf[i] = pre_buf[i - k];
                        auto t4 = Clock::now();
                        finish_simd(pre_buf.data(), size_t(b.n), b.crc, dump, m.bytes_plain_out,
                                    fold_acc);
                        auto t5 = Clock::now();
                        m.setup_ms += ms_since(t0, t1);
                        m.construct_ms += ms_since(t1, t2);
                        m.prep_ms += ms_since(t2, t3);
                        m.emit_ms += ms_since(t3, t4);
                        m.deliver_ms += ms_since(t4, t5);
                        m.total_ms += ms_since(t0, t5);
                        m.bytes_grammar_core +=
                            book_bytes(p.book, p.output.size()) + u.terminal.size() * sizeof(int);
                        m.bytes_aux_tables +=
                            reader_table_bytes(p.book) + step.size() * sizeof(pair<int, int>);
                        m.bytes_pre_rle += size_t(b.n) * 2;
                        m.wire_hops += uint64_t(reader.steps);
                        m.rule_calls += uint64_t(reader.calls);
                        m.port_visits += visits;
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }

        // 2b. Real x Direct_fwd_flat (matched AVX2 RLE1 + PCLMUL CRC)
        {
            auto row = bench_arm(
                t, "real", "direct_working", "R_direct_fwd_flat", rounds, false, evict_buf,
                expected_plain, [&](vector<Byte> *dump) {
                    ArmRow m;
                    uint64_t fold_acc = 0;
                    for (const auto &b : blocks) {
                        auto t0 = Clock::now();
                        SourceBoth u(b, t, true);
                        auto t1 = Clock::now();
                        Solver p(move(u.g));
                        auto t2 = Clock::now();
                        int nm = int(u.rev_terminal.size());
                        vector<pair<int, int>> rev_step;
                        if (nm > 1) {
                            rev_step.resize(size_t(nm));
                            for (auto [y, x, w, label] : p.output)
                                for (int i = 0; i < w; i++)
                                    rev_step[x + i] = {u.rev_terminal[y + i], label};
                        }
                        auto t3 = Clock::now();
                        FwdExpander<false> exp{p.book, nullptr, nullptr, 0, 0};
                        uint64_t visits = 0;
                        if (nm == 1) {
                            int root = p.output[0].label;
                            int rlen = p.book.length(root);
                            exp.fill_fwd(root, pre_buf.data());
                            for (int i = rlen; i < b.n; i++)
                                pre_buf[i] = pre_buf[i - rlen];
                            visits = 1;
                        } else {
                            int x = u.mark, pos = 0;
                            while (pos < b.n) {
                                auto [nx, label] = rev_step[x];
                                int len = p.book.length(label);
                                if (pos + len <= b.n) {
                                    exp.fill_fwd(label, pre_buf.data() + pos);
                                    pos += len;
                                } else {
                                    vector<Byte> tmp(static_cast<size_t>(len));
                                    exp.fill_fwd(label, tmp.data());
                                    memcpy(pre_buf.data() + pos, tmp.data(), size_t(b.n - pos));
                                    pos = b.n;
                                }
                                x = nx;
                                visits++;
                            }
                        }
                        auto t4 = Clock::now();
                        finish_simd(pre_buf.data(), size_t(b.n), b.crc, dump, m.bytes_plain_out,
                                    fold_acc);
                        auto t5 = Clock::now();
                        m.setup_ms += ms_since(t0, t1);
                        m.construct_ms += ms_since(t1, t2);
                        m.prep_ms += ms_since(t2, t3);
                        m.emit_ms += ms_since(t3, t4);
                        m.deliver_ms += ms_since(t4, t5);
                        m.total_ms += ms_since(t0, t5);
                        m.bytes_grammar_core += book_bytes(p.book, p.output.size()) +
                                                u.rev_terminal.size() * sizeof(int);
                        m.bytes_aux_tables += rev_step.size() * sizeof(pair<int, int>);
                        m.bytes_pre_rle += size_t(b.n);
                        m.wire_hops += exp.wire_hops;
                        m.rule_calls += exp.rule_calls;
                        m.port_visits += visits;
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }

        // 2c. Real x Direct_report_inline16_fused (t > 0, matched AVX2 RLE1 + PCLMUL CRC)
        if (t > 0) {
            auto row = bench_arm(
                t, "real", "direct_working", "R_direct_report_inline16_fused", rounds, false,
                evict_buf, expected_plain, [&](vector<Byte> *dump) {
                    ArmRow m;
                    m.dep_loads_per_visit = 2;
                    uint64_t fold_acc = 0;
                    for (const auto &b : blocks) {
                        auto t0 = Clock::now();
                        SourceBoth u(b, t, true);
                        auto t1 = Clock::now();
                        Solver p(move(u.g));
                        auto t2 = Clock::now();
                        int nm = int(u.rev_terminal.size());
                        size_t nrep = p.output.size();
                        vector<array<Byte, 16>> inl;
                        vector<uint8_t> lens;
                        vector<uint32_t> loff, llen;
                        vector<Byte> sp;
                        vector<uint32_t> packed;
                        vector<PortStep> fused;
                        bool p4 = false;
                        uint32_t sh = 0, msk = 0;
                        FwdExpander<false> exp{p.book, nullptr, nullptr, 0, 0};
                        if (nm > 1) {
                            inl.resize(nrep);
                            lens.resize(nrep);
                            loff.resize(nrep, 0);
                            llen.resize(nrep, 0);
                            while ((1u << sh) < nrep)
                                sh++;
                            uint32_t mb = 0;
                            while ((1u << mb) < uint32_t(nm))
                                mb++;
                            p4 = (sh + mb <= 32);
                            msk = sh ? ((1u << sh) - 1u) : 0u;
                            if (p4)
                                packed.resize(size_t(nm));
                            else
                                fused.resize(size_t(nm));
                            for (size_t ri = 0; ri < nrep; ri++) {
                                auto [y, x, w, label] = p.output[ri];
                                int len = p.book.length(label);
                                if (len <= 16) {
                                    exp.fill_fwd(label, inl[ri].data());
                                    lens[ri] = uint8_t(len);
                                } else {
                                    uint32_t off = uint32_t(sp.size());
                                    sp.resize(off + size_t(len));
                                    exp.fill_fwd(label, sp.data() + off);
                                    lens[ri] = 255;
                                    loff[ri] = off;
                                    llen[ri] = uint32_t(len);
                                }
                                if (p4) {
                                    for (int i = 0; i < w; i++)
                                        packed[x + i] =
                                            (uint32_t(u.rev_terminal[y + i]) << sh) | uint32_t(ri);
                                } else {
                                    for (int i = 0; i < w; i++)
                                        fused[x + i] = {uint32_t(u.rev_terminal[y + i]),
                                                        uint32_t(ri)};
                                }
                            }
                        }
                        auto t3 = Clock::now();
                        uint64_t visits = 0;
                        if (nm == 1) {
                            int root = p.output[0].label;
                            int rlen = p.book.length(root);
                            exp.fill_fwd(root, pre_buf.data());
                            for (int i = rlen; i < b.n; i++)
                                pre_buf[i] = pre_buf[i - rlen];
                            visits = 1;
                        } else if (p4) {
                            Byte *dst = pre_buf.data(), *end = dst + b.n;
                            uint32_t x = uint32_t(u.mark);
                            while (dst < end) {
                                uint32_t e = packed[x];
                                uint32_t ri = e & msk;
                                uint8_t l = lens[ri];
                                if (l <= 16) {
                                    memcpy(dst, inl[ri].data(), 16);
                                    dst += l;
                                } else {
                                    uint32_t take = min(llen[ri], uint32_t(end - dst));
                                    memcpy(dst, sp.data() + loff[ri], take);
                                    dst += take;
                                }
                                x = e >> sh;
                                visits++;
                            }
                        } else {
                            Byte *dst = pre_buf.data(), *end = dst + b.n;
                            uint32_t x = uint32_t(u.mark);
                            while (dst < end) {
                                PortStep ps = fused[x];
                                uint32_t ri = ps.ri;
                                uint8_t l = lens[ri];
                                if (l <= 16) {
                                    memcpy(dst, inl[ri].data(), 16);
                                    dst += l;
                                } else {
                                    uint32_t take = min(llen[ri], uint32_t(end - dst));
                                    memcpy(dst, sp.data() + loff[ri], take);
                                    dst += take;
                                }
                                x = ps.next_x;
                                visits++;
                            }
                        }
                        auto t4 = Clock::now();
                        finish_simd(pre_buf.data(), size_t(b.n), b.crc, dump, m.bytes_plain_out,
                                    fold_acc);
                        auto t5 = Clock::now();
                        m.setup_ms += ms_since(t0, t1);
                        m.construct_ms += ms_since(t1, t2);
                        m.prep_ms += ms_since(t2, t3);
                        m.emit_ms += ms_since(t3, t4);
                        m.deliver_ms += ms_since(t4, t5);
                        m.total_ms += ms_since(t0, t5);
                        m.bytes_grammar_core += book_bytes(p.book, p.output.size()) +
                                                u.rev_terminal.size() * sizeof(int);
                        m.bytes_aux_tables +=
                            (p4 ? packed.size() * 4 : fused.size() * sizeof(PortStep)) +
                            inl.size() * 16 + lens.size() + loff.size() * 8 + sp.size();
                        m.bytes_pre_rle += size_t(b.n);
                        m.wire_hops += exp.wire_hops;
                        m.rule_calls += exp.rule_calls;
                        m.port_visits += visits;
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }

        // 2d. Bridge row: Real x Existing with 1229a0eb's scalar RLE1+CRC (ties directly to 1229a0eb)
        {
            auto row = bench_arm(
                t, "real", "bridge_scalar", "R_ref_packed_scalar_deliv", max(1, rounds / 2), false,
                evict_buf, expected_plain, [&](vector<Byte> *dump) {
                    ArmRow m;
                    uint64_t fold_acc = 0;
                    for (const auto &b : blocks) {
                        auto t0 = Clock::now();
                        SourceBoth u(b, t, false);
                        auto t1 = Clock::now();
                        Solver p(move(u.g));
                        auto t2 = Clock::now();
                        Reader<8> reader(p.book);
                        int nm = int(u.terminal.size());
                        vector<pair<int, int>> step(static_cast<size_t>(nm));
                        for (auto [y, x, w, label] : p.output)
                            for (int i = 0; i < w; i++)
                                step[y + i] = {x + i, label};
                        auto t3 = Clock::now();
                        int j = u.mark, k = 0;
                        uint64_t visits = 0;
                        do {
                            auto [x, id] = step[u.terminal[j]];
                            reader.visit(id, pre_buf.data() + k);
                            k += p.book.length(id);
                            j = x;
                            visits++;
                        } while (j != u.mark);
                        reverse(pre_buf.begin(), pre_buf.begin() + k);
                        for (int i = k; i < b.n; i++)
                            pre_buf[i] = pre_buf[i - k];
                        auto t4 = Clock::now();
                        uint32_t crc = 0;
                        uint64_t fold = 0;
                        scalar_unrle_crc_fold(pre_buf.data(), size_t(b.n), scalar_out, crc, fold);
                        assert(crc == b.crc);
                        m.bytes_plain_out += scalar_out.size();
                        fold_acc += fold;
                        if (dump)
                            dump->insert(dump->end(), scalar_out.begin(), scalar_out.end());
                        auto t5 = Clock::now();
                        m.setup_ms += ms_since(t0, t1);
                        m.construct_ms += ms_since(t1, t2);
                        m.prep_ms += ms_since(t2, t3);
                        m.emit_ms += ms_since(t3, t4);
                        m.deliver_ms += ms_since(t4, t5);
                        m.total_ms += ms_since(t0, t5);
                        m.bytes_grammar_core +=
                            book_bytes(p.book, p.output.size()) + u.terminal.size() * sizeof(int);
                        m.bytes_aux_tables +=
                            reader_table_bytes(p.book) + step.size() * sizeof(pair<int, int>);
                        m.bytes_pre_rle += size_t(b.n) * 2;
                        m.wire_hops += uint64_t(reader.steps);
                        m.rule_calls += uint64_t(reader.calls);
                        m.port_visits += visits;
                    }
                    g_evict_sink ^= fold_acc;
                    return m;
                });
            print_row(row);
        }
    }

    mibz2_rle_buf_free(rle_buf);
    return 0;
}

// Cold-per-block 256 KiB (1,024-set, 4-way, 64 B write-allocate LRU) named-stream fill
// model + exact T120 (piece coding) vs T124 (2+1 sweep, SWEEP.md / PR #3012) overlap audit.
#define main lane_main
#include "lane_reuse.cpp"
#undef main
#include "valleys.hpp"

#include <cstdio>
#include <cstring>
#include <string>

struct LRU256K {
    static constexpr int SETS = 1024, WAYS = 4;
    std::array<std::array<std::uint64_t, WAYS>, SETS> tag{};
    std::array<std::array<std::uint64_t, WAYS>, SETS> stamp{};
    std::uint64_t clock = 0;

    bool miss(std::uint64_t addr) {
        std::uint64_t line = addr >> 6;
        int s = int(line & (SETS - 1));
        auto& t = tag[s];
        auto& st = stamp[s];
        ++clock;
        int victim = 0;
        for (int i = 0; i < WAYS; ++i) {
            if (t[i] == line + 1ULL) { st[i] = clock; return false; }
            if (st[i] < st[victim]) victim = i;
        }
        t[victim] = line + 1ULL;
        st[victim] = clock;
        return true;
    }
};

static bool is_admitted_block(int idx) {
    return idx == 0 || idx == 2 || idx == 85 || idx == 143 || idx == 207 || idx == 210;
}

struct ArmFills {
    std::uint64_t form = 0, walk_edge = 0, walk_rank = 0, walk_word = 0, walk_out = 0;
    std::uint64_t total() const { return form + walk_edge + walk_rank + walk_word + walk_out; }
    std::uint64_t walk_total() const { return walk_edge + walk_rank + walk_word + walk_out; }
};

struct SweepResult {
    int used = 0;
    int starts = 0, spills = 0;
    vector<Arm> pkts;
    vector<int> cut_row; // starting row x for each cut ID
    vector<int> row_is_cut; // 1 if row x is a cut start
    // Build fills (matching valleys.cpp 21i model)
    std::uint64_t form_fills = 0;
    // Walk fills from same continuing LRU
    ArmFills fills;
};

static SweepResult run_sweep_21i(const Column& c, const Graph& g,
                                 const vector<int>& seg_order) {
    const int m = g.m;
    assert(m < (1 << 18) && g.dict.entries.size() <= 2048);
    constexpr int LEFT = 2, RIGHT = 1, STRIDE = 8;
    Packets p(m, STRIDE);
    vector<int> cut_row(m, -1);
    vector<int> row_is_cut(m, 0);
    for (int a = 0; a < A; ++a) {
        cut_row[a] = g.anchor[a];
        row_is_cut[g.anchor[a]] = 1;
    }

    // Disjoint region bases (64B-aligned, same set origin across arms)
    constexpr std::uint64_t BASE_PKT  = 0ULL << 32;
    constexpr std::uint64_t BASE_AUX  = 1ULL << 32;
    constexpr std::uint64_t BASE_LBL  = 2ULL << 32;
    constexpr std::uint64_t BASE_TOP  = 3ULL << 32;
    constexpr std::uint64_t BASE_IDX  = 4ULL << 32;
    constexpr std::uint64_t BASE_DICT = 5ULL << 32;
    constexpr std::uint64_t BASE_LONG = 6ULL << 32;
    constexpr std::uint64_t BASE_OUT  = 7ULL << 32;

    LRU256K cache;
    std::uint64_t f_form = 0;

    vector<int> l;
    l.reserve(m);
    array<int, 257> next{};
    for (auto r : c.runs) {
        int n = r.len <= 16 ? r.len : (c.primary >= r.source && c.primary < r.source + r.len);
        l.insert(l.end(), n, r.symbol);
        next[r.symbol + 1] += n;
    }
    assert(int(l.size()) == m);
    for (int i = 0; i < 256; ++i) next[i + 1] += next[i];

    const int nb = int(g.dict.spans.size());
    for (int x = 0; x < m; x += 64) f_form += cache.miss(BASE_LBL + std::uint64_t(x));
    for (int i = 0; i < nb; ++i) f_form += cache.miss(BASE_TOP + std::uint64_t(i) * 8);
    for (int j = 0; j < nb; ++j) {
        f_form += cache.miss(BASE_TOP + std::uint64_t(g.dict.by_bottom[j]) * 8);
        f_form += cache.miss(BASE_IDX + std::uint64_t(j) * 4);
    }

    vector<std::uint32_t> narrow(m, 0);
    vector<int> seen(m, 0);
    int starts = 0, spills = 0;

    auto take = [&](int z, Arm& a, bool present) -> bool {
        if (!present) { assert(!seen[z]++); return false; }
        f_form += cache.miss(BASE_AUX + std::uint64_t(z) * 4);
        assert(seen[z]++ == 1);
        a = Arm::parse(narrow[z], 2);
        return true;
    };
    auto send = [&](int z, Arm a) {
        assert(seen[z] == 1 && a.n <= 1);
        f_form += cache.miss(BASE_AUX + std::uint64_t(z) * 4);
        narrow[z] = std::uint32_t(a.bits(2));
    };
    auto finish = [&](Arm u, int end) {
        f_form += cache.miss(BASE_PKT + std::uint64_t(u.id) * STRIDE);
        int x = u.id; u.id = end; p.seal(x, u);
    };

    vector<int> pos;
    pos.reserve(nb);
    int count = 0;
    array<int, 256> incoming{};
    for (auto [lo, n, h] : g.dict.spans) {
        int b = g.dict.entries[h].bytes.back();
        if (count == next[b]) incoming[b] = int(pos.size());
        pos.push_back(count); count += n;
    }

    int cursor = 0, jj = 0;
    for (int b : g.dict.by_bottom) {
        f_form += cache.miss(BASE_IDX + std::uint64_t(jj++) * 4);
        f_form += cache.miss(BASE_TOP + std::uint64_t(b) * 8);
        auto [lo, n, h] = g.dict.spans[b];
        assert(lo == cursor);
        for (int x = lo; x < lo + n; ++x) {
            ++cursor;
            f_form += cache.miss(BASE_LBL + std::uint64_t(x));
            int d = next[l[x]], k = pos[b] + x - lo;
            Arm u, v;
            int& q = incoming[l[x]];
            f_form += cache.miss(BASE_TOP + std::uint64_t(q) * 8);
            auto [base, width, last] = g.dict.spans[q];
            int rel = d - pos[q];
            bool up = take(d, u, base + rel < x);
            if (up) u.push(last);
            if (rel + 1 == width) ++q;
            bool down = take(k, v, k < next[g.dict.entries[h].bytes.back()]);
            ++next[l[x]];

            auto forward = [&](Arm a) {
                assert(a.n && a.h[a.n - 1] == h);
                --a.n;
                send(k, a);
            };

            int mark = g.bar[x];
            if (mark >= 0 || (!up && !down)) {
                if (mark < 0) {
                    mark = p.used++;
                    ++starts;
                    cut_row[mark] = x;
                    row_is_cut[x] = 1;
                }
                if (up) finish(u, mark);
                else send(d, Arm{mark});
                u = Arm{mark}; u.push(h);
                if (down) {
                    for (int j = 0; j < v.n; ++j) u.push(v.h[j]);
                    finish(u, v.id);
                } else forward(u);
            } else if (up && down) {
                u.push(h);
                for (int j = 0; j < v.n; ++j) u.push(v.h[j]);
                finish(u, v.id);
            } else if (up) {
                if (u.n == LEFT) {
                    int cut = p.used++;
                    ++spills;
                    cut_row[cut] = x;
                    row_is_cut[x] = 1;
                    finish(u, cut);
                    u = Arm{cut};
                }
                u.push(h);
                forward(u);
            } else {
                v.prepend(h);
                if (v.n > RIGHT) {
                    int cut = p.used++;
                    ++spills;
                    cut_row[cut] = x;
                    row_is_cut[x] = 1;
                    int end = v.id;
                    v.id = cut;
                    finish(v, end);
                    v = Arm{cut};
                }
                send(d, v);
            }
        }
    }
    assert(cursor == m && p.used == A + starts + spills);

    SweepResult res;
    res.used = p.used;
    res.starts = starts;
    res.spills = spills;
    res.pkts.resize(p.used);
    for (int u = 0; u < p.used; ++u) res.pkts[u] = p.read(u);
    cut_row.resize(p.used);
    res.cut_row = std::move(cut_row);
    res.row_is_cut = std::move(row_is_cut);
    res.form_fills = f_form;
    res.fills.form = f_form;

    // Replay 4-lane walk on 2+1 packets from the same continuing 256 KiB cache
    // Segments in text order: seg_order holds anchor indices 0..15 sorted by g.pos[g.anchor[a]]
    int next_seg = 0;
    array<int, K> cid{}, live{};
    array<std::uint64_t, K> cur_out{};
    for (int lane = 0; lane < K; ++lane) {
        int a = seg_order[next_seg++];
        cid[lane] = a;
        cur_out[lane] = BASE_OUT + std::uint64_t(g.pos[g.anchor[a]]);
        live[lane] = 1;
    }
    int alive = K;
    int total_words = 0;
    while (alive) {
        for (int lane = 0; lane < K; ++lane) {
            if (!live[lane]) continue;
            int u = cid[lane];
            res.fills.walk_edge += cache.miss(BASE_PKT + std::uint64_t(u) * STRIDE);
            const Arm& pk = res.pkts[u];
            for (int z = 0; z < pk.n; ++z) {
                int h = pk.h[z];
                const auto& ent = g.dict.entries[h];
                if (ent.bytes.size() <= 16)
                    res.fills.walk_word += cache.miss(BASE_DICT + std::uint64_t(h) * 16);
                else
                    for (std::uint64_t a = BASE_LONG + ent.off;
                         a < BASE_LONG + ent.off + ent.bytes.size(); a += 64)
                        res.fills.walk_word += cache.miss(a);
                std::uint64_t end = cur_out[lane] + ent.bytes.size();
                for (std::uint64_t a = (cur_out[lane] + 63) & ~63ULL; a < end; a += 64)
                    res.fills.walk_out += cache.miss(a);
                cur_out[lane] = end;
                ++total_words;
            }
            int nxt = pk.id;
            if (nxt < A) {
                if (next_seg < A) {
                    int a = seg_order[next_seg++];
                    cid[lane] = a;
                    cur_out[lane] = BASE_OUT + std::uint64_t(g.pos[g.anchor[a]]);
                } else {
                    live[lane] = 0;
                    --alive;
                }
            } else {
                cid[lane] = nxt;
            }
        }
    }
    assert(total_words == m);
    return res;
}

static bool same_pkt_codes(const Arm& a, const Arm& b) {
    if (a.n != b.n) return false;
    for (int i = 0; i < a.n; ++i) if (a.h[i] != b.h[i]) return false;
    return true;
}

int main(int argc, char** argv) {
    bool only_admitted = false;
    vector<std::string> files;
    for (int i = 1; i < argc; ++i) {
        std::string a = argv[i];
        if (a == "--only-admitted") only_admitted = true;
        else files.push_back(a);
    }
    if (files.empty()) return 2;

    ArmFills f_plain, f_h7, f_psep, f_pip, f_ph7, f_21i, f_21i_piece;
    std::uint64_t tot_m = 0, tot_pieces = 0, tot_21i_pkts = 0;
    std::uint64_t tot_good_gaps = 0;
    std::uint64_t gap_both_cut = 0, gap_both_interior = 0, gap_mixed = 0;
    std::uint64_t pkt_good_disc = 0, pkt_good_rank = 0;
    std::uint64_t pkt_same_codes_disc = 0, pkt_same_codes_rank = 0;
    int blocks = 0, large_idx = 0;

    constexpr std::uint64_t BASE_EDGE = 0ULL << 32;
    constexpr std::uint64_t BASE_REC  = 1ULL << 32;
    constexpr std::uint64_t BASE_BITS = 2ULL << 32;
    constexpr std::uint64_t BASE_CNT  = 3ULL << 32;
    constexpr std::uint64_t BASE_ESC  = 4ULL << 32;
    constexpr std::uint64_t BASE_DICT = 5ULL << 32;
    constexpr std::uint64_t BASE_LONG = 6ULL << 32;
    constexpr std::uint64_t BASE_OUT  = 7ULL << 32;

    for (const auto& fn : files) {
        std::ifstream src(fn, std::ios::binary);
        vector<Byte> data((std::istreambuf_iterator<char>(src)), {});
        Reader in{data, 0};
        std::uint64_t win = 0;
        while (in.bit + 48 < data.size() * 8) {
            win = ((win << 1) | in.read(1)) & 0xffffffffffffULL;
            if (win != 0x314159265359ULL) continue;
            Column c;
            try { c = unpack(in); } catch (Incomplete&) { break; }
            win = 0;
            if (c.n < 65536) continue;
            int this_idx = large_idx++;
            if (only_admitted && !is_admitted_block(this_idx)) continue;

            Graph g(c);
            ++blocks;
            const int m = g.m;
            tot_m += m;

            // Segments in text order (anchor indices 0..15)
            vector<int> seg_order(A);
            std::iota(seg_order.begin(), seg_order.end(), 0);
            std::sort(seg_order.begin(), seg_order.end(),
                      [&](int a, int b) { return g.pos[g.anchor[a]] < g.pos[g.anchor[b]]; });

            // Lane-interleaved visit order (matching cliff.cpp and inband_ir.cpp)
            vector<int> order, lane_of;
            order.reserve(m); lane_of.reserve(m);
            {
                int next = 0;
                array<int, K> x{}, live{};
                for (int l = 0; l < K; ++l) { x[l] = g.anchor[seg_order[next++]]; live[l] = 1; }
                int alive = K;
                while (alive) {
                    for (int l = 0; l < K; ++l) {
                        if (!live[l]) continue;
                        order.push_back(x[l]); lane_of.push_back(l);
                        int y = g.f[x[l]];
                        if (g.bar[y] >= 0) {
                            if (next < A) x[l] = g.anchor[seg_order[next++]];
                            else { live[l] = 0; --alive; }
                        } else x[l] = y;
                    }
                }
                assert(int(order.size()) == m);
            }

            // Build exact piece IDs (source-row tag rule, singleton anchor cut-out)
            vector<int> piece(m);
            int num_pieces = 0;
            {
                int p = -1;
                for (int x = 0; x < m; ++x) {
                    bool join = x > 0 && g.f[x] == g.f[x - 1] + 1
                                && g.dict.code[x] == g.dict.code[x - 1]
                                && g.bar[x] < 0 && g.bar[x - 1] < 0;
                    if (!join) ++p;
                    else ++tot_good_gaps;
                    piece[x] = p;
                }
                num_pieces = p + 1;
                tot_pieces += num_pieces;
            }

            // Build exact piece x header7 escape map
            int bits = 1;
            while ((1 << bits) < m) ++bits;
            std::uint32_t mask = (1u << bits) - 1u;
            vector<std::uint32_t> prec(num_pieces);
            for (int x = 0; x < m; ++x) {
                if (x == 0 || piece[x] != piece[x - 1]) {
                    std::uint32_t r = (std::uint32_t(g.dict.code[x]) << bits)
                                    | ((std::uint32_t(g.f[x]) - std::uint32_t(x)) & mask)
                                    | (g.bar[x] >= 0 ? (1u << 31) : 0u);
                    prec[piece[x]] = r;
                }
            }
            vector<int> ph7_esc_idx(num_pieces, -1);
            int ph7_esc_n = 0;
            for (int grp = 0; grp * 7 < num_pieces; ++grp) {
                int lo = grp * 7, hi = std::min(num_pieces, lo + 7);
                std::uint32_t best = 0; int bestc = -1;
                for (int i = lo; i < hi; ++i) {
                    if (prec[i] >> 31) continue;
                    std::uint32_t k = prec[i] >> 15; int cc = 0;
                    for (int j = lo; j < hi; ++j) cc += !(prec[j] >> 31) && (prec[j] >> 15) == k;
                    if (cc > bestc) { bestc = cc; best = k; }
                }
                for (int i = lo; i < hi; ++i) {
                    if ((prec[i] >> 31) || (prec[i] >> 15) != best)
                        ph7_esc_idx[i] = ph7_esc_n++;
                }
            }

            // Build exact header7 escape map (on raw rows)
            int M_h7 = 8 * ((m - 1) / 7) + ((m - 1) % 7) + 8;
            int h7_bits = 1; while ((1 << h7_bits) < M_h7) ++h7_bits;
            vector<std::uint32_t> h7v(m);
            auto h7p = [](int x) { return 8 * (x / 7) + (x % 7); };
            for (int x = 0; x < m; ++x)
                h7v[x] = (std::uint32_t(g.dict.code[x]) << h7_bits) | std::uint32_t(h7p(g.f[x]))
                       | (g.bar[x] >= 0 ? (1u << 31) : 0u);
            vector<int> h7_esc_idx(m, -1);
            int h7_esc_n = 0;
            for (int grp = 0; grp * 7 < m; ++grp) {
                int lo = grp * 7, hi = std::min(m, lo + 7);
                std::uint32_t best = 0; int bestc = -1;
                for (int i = lo; i < hi; ++i) {
                    if (h7v[i] >> 31) continue;
                    std::uint32_t k = h7v[i] >> 15; int cc = 0;
                    for (int j = lo; j < hi; ++j) cc += !(h7v[j] >> 31) && (h7v[j] >> 15) == k;
                    if (cc > bestc) { bestc = cc; best = k; }
                }
                for (int i = lo; i < hi; ++i) {
                    if ((h7v[i] >> 31) || (h7v[i] >> 15) != best)
                        h7_esc_idx[i] = h7_esc_n++;
                }
            }

            // Helper to simulate word + output fills for visit x
            auto sim_emit = [&](LRU256K& cache, int x, int l, array<std::uint64_t, K>& cursor, ArmFills& F) {
                if (g.bar[x] >= 0) cursor[l] = BASE_OUT + std::uint64_t(g.pos[x]);
                int h = g.dict.code[x];
                const auto& ent = g.dict.entries[h];
                if (ent.bytes.size() <= 16)
                    F.walk_word += cache.miss(BASE_DICT + std::uint64_t(h) * 16);
                else
                    for (std::uint64_t a = BASE_LONG + ent.off;
                         a < BASE_LONG + ent.off + ent.bytes.size(); a += 64)
                        F.walk_word += cache.miss(a);
                std::uint64_t end = cursor[l] + g.len[x];
                for (std::uint64_t a = (cursor[l] + 63) & ~63ULL; a < end; a += 64)
                    F.walk_out += cache.miss(a);
                cursor[l] = end;
            };

            // 1. Plain Open (cold L2 at walk start; formation = 0 extra beyond common wiring)
            {
                LRU256K cache;
                array<std::uint64_t, K> cur{};
                for (size_t v = 0; v < order.size(); ++v) {
                    int x = order[v], l = lane_of[v];
                    f_plain.walk_edge += cache.miss(BASE_EDGE + std::uint64_t(x) * 4);
                    sim_emit(cache, x, l, cur, f_plain);
                }
            }
            // 2. header7 (pack from edge[] + walk)
            {
                LRU256K cache;
                for (int x = 0; x < m; ++x) {
                    f_h7.form += cache.miss(BASE_EDGE + std::uint64_t(x) * 4);
                    int y = h7p(x);
                    f_h7.form += cache.miss(BASE_REC + std::uint64_t(y) * 2);
                    if ((x % 7) == 0) f_h7.form += cache.miss(BASE_REC + std::uint64_t(y | 7) * 2);
                    if (h7_esc_idx[x] >= 0) f_h7.form += cache.miss(BASE_ESC + std::uint64_t(h7_esc_idx[x]) * 4);
                }
                array<std::uint64_t, K> cur{};
                for (size_t v = 0; v < order.size(); ++v) {
                    int x = order[v], l = lane_of[v];
                    int y = h7p(x);
                    f_h7.walk_edge += cache.miss(BASE_REC + std::uint64_t(y) * 2);
                    if (h7_esc_idx[x] >= 0)
                        f_h7.walk_edge += cache.miss(BASE_ESC + std::uint64_t(h7_esc_idx[x]) * 4);
                    else
                        f_h7.walk_edge += cache.miss(BASE_REC + std::uint64_t(y | 7) * 2);
                    sim_emit(cache, x, l, cur, f_h7);
                }
            }
            // 3. piece_sep (out-of-place form + walk)
            {
                LRU256K cache;
                for (int x = 0; x < m; ++x) {
                    f_psep.form += cache.miss(BASE_EDGE + std::uint64_t(x) * 4);
                    if (x == 0 || piece[x] != piece[x - 1])
                        f_psep.form += cache.miss(BASE_REC + std::uint64_t(piece[x]) * 4);
                    if ((x & 63) == 63 || x == m - 1) {
                        int w = x >> 6;
                        f_psep.form += cache.miss(BASE_BITS + std::uint64_t(w) * 8);
                        f_psep.form += cache.miss(BASE_CNT + std::uint64_t(w) * 4);
                    }
                }
                array<std::uint64_t, K> cur{};
                for (size_t v = 0; v < order.size(); ++v) {
                    int x = order[v], l = lane_of[v];
                    int w = x >> 6;
                    f_psep.walk_rank += cache.miss(BASE_BITS + std::uint64_t(w) * 8);
                    f_psep.walk_rank += cache.miss(BASE_CNT + std::uint64_t(w) * 4);
                    f_psep.walk_edge += cache.miss(BASE_REC + std::uint64_t(piece[x]) * 4);
                    sim_emit(cache, x, l, cur, f_psep);
                }
            }
            // 4. piece_ip (in-place form into BASE_EDGE + walk)
            {
                LRU256K cache;
                for (int x = 0; x < m; ++x) {
                    f_pip.form += cache.miss(BASE_EDGE + std::uint64_t(x) * 4);
                    if (x == 0 || piece[x] != piece[x - 1])
                        f_pip.form += cache.miss(BASE_EDGE + std::uint64_t(piece[x]) * 4);
                    if ((x & 63) == 63 || x == m - 1) {
                        int w = x >> 6;
                        f_pip.form += cache.miss(BASE_BITS + std::uint64_t(w) * 8);
                        f_pip.form += cache.miss(BASE_CNT + std::uint64_t(w) * 4);
                    }
                }
                array<std::uint64_t, K> cur{};
                for (size_t v = 0; v < order.size(); ++v) {
                    int x = order[v], l = lane_of[v];
                    int w = x >> 6;
                    f_pip.walk_rank += cache.miss(BASE_BITS + std::uint64_t(w) * 8);
                    f_pip.walk_rank += cache.miss(BASE_CNT + std::uint64_t(w) * 4);
                    f_pip.walk_edge += cache.miss(BASE_EDGE + std::uint64_t(piece[x]) * 4);
                    sim_emit(cache, x, l, cur, f_pip);
                }
            }
            // 5. piece_h7 (fused single-pass form + walk)
            {
                LRU256K cache;
                for (int x = 0; x < m; ++x) {
                    f_ph7.form += cache.miss(BASE_EDGE + std::uint64_t(x) * 4);
                    if (x == 0 || piece[x] != piece[x - 1]) {
                        int p = piece[x];
                        int y = h7p(p);
                        f_ph7.form += cache.miss(BASE_REC + std::uint64_t(y) * 2);
                        if ((p % 7) == 0) f_ph7.form += cache.miss(BASE_REC + std::uint64_t(y | 7) * 2);
                        if (ph7_esc_idx[p] >= 0) f_ph7.form += cache.miss(BASE_ESC + std::uint64_t(ph7_esc_idx[p]) * 4);
                    }
                    if ((x & 63) == 63 || x == m - 1) {
                        int w = x >> 6;
                        f_ph7.form += cache.miss(BASE_BITS + std::uint64_t(w) * 8);
                        f_ph7.form += cache.miss(BASE_CNT + std::uint64_t(w) * 4);
                    }
                }
                array<std::uint64_t, K> cur{};
                for (size_t v = 0; v < order.size(); ++v) {
                    int x = order[v], l = lane_of[v];
                    int w = x >> 6;
                    f_ph7.walk_rank += cache.miss(BASE_BITS + std::uint64_t(w) * 8);
                    f_ph7.walk_rank += cache.miss(BASE_CNT + std::uint64_t(w) * 4);
                    int p = piece[x];
                    int y = h7p(p);
                    f_ph7.walk_edge += cache.miss(BASE_REC + std::uint64_t(y) * 2);
                    if (ph7_esc_idx[p] >= 0)
                        f_ph7.walk_edge += cache.miss(BASE_ESC + std::uint64_t(ph7_esc_idx[p]) * 4);
                    else
                        f_ph7.walk_edge += cache.miss(BASE_REC + std::uint64_t(y | 7) * 2);
                    sim_emit(cache, x, l, cur, f_ph7);
                }
            }

            // 6. T124 2+1 sweep + overlap analysis
            SweepResult sw = run_sweep_21i(c, g, seg_order);
            tot_21i_pkts += sw.used;
            f_21i.form += sw.fills.form;
            f_21i.walk_edge += sw.fills.walk_edge;
            f_21i.walk_word += sw.fills.walk_word;
            f_21i.walk_out += sw.fills.walk_out;

            // Structural overlap 1: where do T120 good gaps land in T124?
            for (int x = 1; x < m; ++x) {
                if (piece[x] == piece[x - 1]) {
                    int c0 = sw.row_is_cut[x - 1], c1 = sw.row_is_cut[x];
                    if (c0 && c1) ++gap_both_cut;
                    else if (!c0 && !c1) ++gap_both_interior;
                    else ++gap_mixed;
                }
            }
            // Structural overlap 2a: piece-codability of 2+1 packets in discovery ID order
            vector<int> pkt_piece(sw.used);
            {
                int pp = -1;
                for (int u = 0; u < sw.used; ++u) {
                    bool same_c = (u >= A + 1) && same_pkt_codes(sw.pkts[u], sw.pkts[u - 1]);
                    if (same_c) ++pkt_same_codes_disc;
                    bool join = same_c && sw.pkts[u].id == sw.pkts[u - 1].id + 1
                                && sw.pkts[u].id >= A && sw.pkts[u - 1].id >= A;
                    if (!join) ++pp;
                    else ++pkt_good_disc;
                    pkt_piece[u] = pp;
                }
            }
            // Structural overlap 2b: piece-codability of 2+1 packets in rank-sorted cut-row order
            {
                vector<int> rk(sw.used);
                std::iota(rk.begin(), rk.end(), 0);
                std::sort(rk.begin(), rk.end(),
                          [&](int a, int b) { return sw.cut_row[a] < sw.cut_row[b]; });
                vector<int> inv_rk(sw.used);
                for (int i = 0; i < sw.used; ++i) inv_rk[rk[i]] = i;
                for (int i = 1; i < sw.used; ++i) {
                    int u0 = rk[i - 1], u1 = rk[i];
                    if (u0 < A || u1 < A) continue;
                    bool same_c = same_pkt_codes(sw.pkts[u0], sw.pkts[u1]);
                    if (same_c) ++pkt_same_codes_rank;
                    if (same_c && inv_rk[sw.pkts[u1].id] == inv_rk[sw.pkts[u0].id] + 1)
                        ++pkt_good_rank;
                }
            }
            // Theoretical walk-only ceiling of piece-coded 2+1 packets (discovery order, 8B/piece + rank)
            {
                LRU256K cache;
                int next_seg = 0;
                array<int, K> cid{}, live{};
                array<std::uint64_t, K> cur_out{};
                for (int lane = 0; lane < K; ++lane) {
                    int a = seg_order[next_seg++];
                    cid[lane] = a;
                    cur_out[lane] = BASE_OUT + std::uint64_t(g.pos[g.anchor[a]]);
                    live[lane] = 1;
                }
                int alive = K;
                while (alive) {
                    for (int lane = 0; lane < K; ++lane) {
                        if (!live[lane]) continue;
                        int u = cid[lane];
                        int w = u >> 6;
                        f_21i_piece.walk_rank += cache.miss(BASE_BITS + std::uint64_t(w) * 8);
                        f_21i_piece.walk_rank += cache.miss(BASE_CNT + std::uint64_t(w) * 4);
                        f_21i_piece.walk_edge += cache.miss(BASE_REC + std::uint64_t(pkt_piece[u]) * 8);
                        const Arm& pk = sw.pkts[u];
                        for (int z = 0; z < pk.n; ++z) {
                            int h = pk.h[z];
                            const auto& ent = g.dict.entries[h];
                            if (ent.bytes.size() <= 16)
                                f_21i_piece.walk_word += cache.miss(BASE_DICT + std::uint64_t(h) * 16);
                            else
                                for (std::uint64_t a = BASE_LONG + ent.off;
                                     a < BASE_LONG + ent.off + ent.bytes.size(); a += 64)
                                    f_21i_piece.walk_word += cache.miss(a);
                            std::uint64_t end = cur_out[lane] + ent.bytes.size();
                            for (std::uint64_t a = (cur_out[lane] + 63) & ~63ULL; a < end; a += 64)
                                f_21i_piece.walk_out += cache.miss(a);
                            cur_out[lane] = end;
                        }
                        int nxt = pk.id;
                        if (nxt < A) {
                            if (next_seg < A) {
                                int a = seg_order[next_seg++];
                                cid[lane] = a;
                                cur_out[lane] = BASE_OUT + std::uint64_t(g.pos[g.anchor[a]]);
                            } else { live[lane] = 0; --alive; }
                        } else cid[lane] = nxt;
                    }
                }
            }
        }
    }

    std::printf("corpus=%s blocks=%d m=%llu pieces=%llu (%.4f) pkts_21i=%llu (%.4f)\n",
                only_admitted ? "admitted6" : "wikidata233", blocks,
                (unsigned long long)tot_m, (unsigned long long)tot_pieces, double(tot_pieces) / tot_m,
                (unsigned long long)tot_21i_pkts, double(tot_21i_pkts) / tot_m);

    auto show = [&](const char* name, const ArmFills& F) {
        std::printf("%-12s form=%10llu walk_edge=%10llu walk_rank=%10llu walk_word=%10llu walk_out=%10llu walk_tot=%10llu total=%10llu (edge+rank/v=%.4f, tot/v=%.4f)\n",
                    name, (unsigned long long)F.form, (unsigned long long)F.walk_edge,
                    (unsigned long long)F.walk_rank, (unsigned long long)F.walk_word,
                    (unsigned long long)F.walk_out, (unsigned long long)F.walk_total(),
                    (unsigned long long)F.total(),
                    double(F.walk_edge + F.walk_rank) / tot_m, double(F.total()) / tot_m);
    };
    show("plain", f_plain);
    show("header7", f_h7);
    show("piece_sep", f_psep);
    show("piece_ip", f_pip);
    show("piece_h7", f_ph7);
    show("sweep_21i", f_21i);
    show("21i+piece_w", f_21i_piece);

    std::printf("\n=== T120 x T124 Structural Overlap ===\n");
    std::printf("T120 good gaps: %llu (%.2f%% of m)\n",
                (unsigned long long)tot_good_gaps, 100.0 * tot_good_gaps / tot_m);
    std::printf("  both rows are 2+1 cuts:      %llu (%.2f%% of good gaps)\n",
                (unsigned long long)gap_both_cut, 100.0 * gap_both_cut / tot_good_gaps);
    std::printf("  both rows are 2+1 interiors: %llu (%.2f%% of good gaps)\n",
                (unsigned long long)gap_both_interior, 100.0 * gap_both_interior / tot_good_gaps);
    std::printf("  one cut, one interior:       %llu (%.2f%% of good gaps)\n",
                (unsigned long long)gap_mixed, 100.0 * gap_mixed / tot_good_gaps);
    std::printf("T124 2+1 packets piece-codability (out of %llu packets):\n", (unsigned long long)tot_21i_pkts);
    std::printf("  discovery ID order: same_codes=%llu (%.2f%%), good_gaps=%llu (%.2f%% -> %llu pieces, %.2f%% of 21i)\n",
                (unsigned long long)pkt_same_codes_disc, 100.0 * pkt_same_codes_disc / tot_21i_pkts,
                (unsigned long long)pkt_good_disc, 100.0 * pkt_good_disc / tot_21i_pkts,
                (unsigned long long)(tot_21i_pkts - pkt_good_disc),
                100.0 * (tot_21i_pkts - pkt_good_disc) / tot_21i_pkts);
    std::printf("  rank-sorted order:  same_codes=%llu (%.2f%%), good_gaps=%llu (%.2f%% -> %llu pieces, %.2f%% of 21i)\n",
                (unsigned long long)pkt_same_codes_rank, 100.0 * pkt_same_codes_rank / tot_21i_pkts,
                (unsigned long long)pkt_good_rank, 100.0 * pkt_good_rank / tot_21i_pkts,
                (unsigned long long)(tot_21i_pkts - pkt_good_rank),
                100.0 * (tot_21i_pkts - pkt_good_rank) / tot_21i_pkts);
    return !blocks;
}

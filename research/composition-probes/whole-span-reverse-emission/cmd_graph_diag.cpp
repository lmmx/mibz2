#include "differences/demand.hpp"
#include "diagonal/test.hpp"
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstring>
#include <iomanip>
#include <iostream>
#include <tuple>
#include <vector>

using namespace crossing;

struct Cmd { int lo, hi, dx; };
struct Literal { int lo, hi, byte; };
struct Program {
    int n;
    vector<Cmd> commands;
    vector<Literal> literals;
    vector<std::pair<int,int>> merged_lits; // maximal contiguous literal intervals
};

Program build_program(const Column& c) {
    const auto plan = project(c, counts(c));
    assert(!plan.unfinished);
    crossing::Stats stats;
    Segments segments(c, plan, false, stats);
    Extremal transport(stats);
    assert(transport.run(segments));
    auto& items = transport.items;
    Program p{plan.output, {}, {}, {}};
    int pos = 0, head = stats.root;
    for (size_t i = 0; i < items.size(); ++i) {
        auto& item = items[head];
        item.offset = pos;
        pos += item.width;
        head = item.next;
        const auto& lit = items[head];
        if (lit.height) {
            p.literals.push_back({pos, pos + lit.height, lit.label});
            if (!p.merged_lits.empty() && p.merged_lits.back().second == pos)
                p.merged_lits.back().second = pos + lit.height;
            else
                p.merged_lits.push_back({pos, pos + lit.height});
        }
        pos += lit.height;
    }
    assert(pos == p.n && head == stats.root);
    for (size_t i = 0; i < items.size(); ++i) {
        const auto& item = items[head];
        if (item.width) {
            int src = items.at(item.donor).offset + item.add;
            p.commands.push_back({item.offset, item.offset + item.width, src - item.offset});
        }
        head = item.next;
    }
    return p;
}

inline Bytes init_literals(const Program& p) {
    Bytes out(p.n, 0xc7);
    for (auto lit : p.literals)
        std::memset(out.data() + lit.lo, lit.byte, size_t(lit.hi - lit.lo));
    return out;
}

inline void fill_periodic_left_exact(uint8_t* out, int lo, int p, int dx) {
    int total = p - lo;
    if (dx == 1) { std::memset(out + lo, out[p], size_t(total)); return; }
    int filled = 0, chunk = dx;
    while (filled < total) {
        int take = std::min(chunk, total - filled);
        int dst = p - filled - take;
        std::memcpy(out + dst, out + dst + chunk, size_t(take));
        filled += take;
        if (take == chunk) chunk <<= 1;
    }
}

inline void fill_periodic_right_exact(uint8_t* out, int q, int hi, int d) {
    int total = hi - q;
    if (d == 1) { std::memset(out + q, out[q - 1], size_t(total)); return; }
    int filled = 0, chunk = d;
    while (filled < total) {
        int take = std::min(chunk, total - filled);
        int dst = q + filled;
        std::memcpy(out + dst, out + dst - chunk, size_t(take));
        filled += take;
        if (take == chunk) chunk <<= 1;
    }
}

inline void exec_whole_cmd(uint8_t* out, const Cmd& cmd) {
    int w = cmd.hi - cmd.lo;
    int dx = cmd.dx;
    int adx = dx > 0 ? dx : -dx;
    if (w <= adx) {
        std::memcpy(out + cmd.lo, out + cmd.lo + dx, size_t(w));
    } else if (dx > 0) {
        // Seed is [cmd.hi, cmd.hi + dx) already ready! Wait: verify!
        // S_i = [lo + dx, hi + dx). S_i \ C_i = [hi, hi + dx), width = dx!
        // Since all other overlapping commands finished, [hi, hi + dx) is 100% ready!
        fill_periodic_left_exact(out, cmd.lo, cmd.hi, dx);
    } else {
        // S_i = [lo - d, hi - d). S_i \ C_i = [lo - d, lo), width = d!
        fill_periodic_right_exact(out, cmd.lo, cmd.hi, adx);
    }
}

struct Hits {
    struct Source { int lo, hi, id; };
    vector<Source> sources;
    vector<int> max_end;
    int base = 1;
    explicit Hits(const vector<Cmd>& cmds, const vector<int>& subset) {
        sources.reserve(subset.size());
        for (int id : subset) {
            const Cmd& c = cmds[id];
            sources.push_back({c.lo + c.dx, c.hi + c.dx, id});
        }
        std::sort(sources.begin(), sources.end(), [](const Source& a, const Source& b) {
            return std::tie(a.lo, a.id) < std::tie(b.lo, b.id);
        });
        while (base < int(sources.size())) base *= 2;
        max_end.assign(2 * base, -1);
        for (int j = 0; j < int(sources.size()); ++j) max_end[base + j] = sources[j].hi;
        for (int j = base - 1; j >= 1; --j) max_end[j] = std::max(max_end[2 * j], max_end[2 * j + 1]);
    }
    template <class Fn>
    void query_span(int a, int b, long long& nodes, Fn&& fn) const {
        if (sources.empty()) return;
        auto end = std::lower_bound(sources.begin(), sources.end(), b,
                                    [](const Source& s, int x) { return s.lo < x; });
        int limit = int(end - sources.begin());
        if (limit == 0 || max_end[1] <= a) { ++nodes; return; }
        struct Node { int j, l, h; };
        Node st[64];
        int sp = 0;
        st[sp++] = {1, 0, base};
        while (sp > 0) {
            Node cur = st[--sp];
            ++nodes;
            if (cur.l >= limit || max_end[cur.j] <= a) continue;
            if (cur.h == cur.l + 1) { fn(cur.l); continue; }
            int mid = cur.l + (cur.h - cur.l) / 2;
            if (mid < limit && max_end[2 * cur.j + 1] > a) st[sp++] = {2 * cur.j + 1, mid, cur.h};
            if (max_end[2 * cur.j] > a) st[sp++] = {2 * cur.j, cur.l, mid};
        }
    }
};

// Tarjan SCC on command dependency graph G_cmd (edge j -> i means C_j overlaps S_i, j != i)
struct CmdGraphResult {
    long long cmds = 0;
    long long edges = 0;
    long long self_loops = 0;
    long long kahn_cmds = 0;
    long long kahn_bytes = 0;
    long long scc_cmds = 0;       // commands in non-trivial SCCs (size >= 2)
    long long scc_bytes = 0;
    long long scc_count = 0;      // number of non-trivial SCCs
    long long max_scc = 0;
    long long downstream_cmds = 0; // acyclic commands waiting on an SCC
    long long downstream_bytes = 0;
    // Hybrid evaluator: Kahn + exact ws-period ONLY on non-trivial SCCs + resume Kahn!
    long long hyb_whole_copies = 0;
    long long hyb_whole_bytes = 0;
    long long hyb_ws_queries = 0;
    long long hyb_ws_hits = 0;
    long long hyb_ws_nodes = 0;
    long long hyb_ws_bytes = 0;
    long long hyb_ws_closures = 0;
    // Also ws-merged-lit (full reverse span starting from merged_lits)
    long long wsm_queries = 0;
    long long wsm_hits = 0;
    long long wsm_nodes = 0;
    long long wsm_closures = 0;
    long long wsm_steps_saved = 0;
    long long wsm_period_bytes = 0;
    long long merged_lit_count = 0;
};

// Build command dependency graph & run exact Kahn + SCC-local ws-period + Kahn resume!
CmdGraphResult analyze_and_eval(const Program& p, const Bytes& expected) {
    CmdGraphResult res;
    const auto& q = p.commands;
    int R = int(q.size());
    res.cmds = R;
    res.merged_lit_count = int(p.merged_lits.size());

    // 0. Check ws-merged-lit (full reverse span from merged_lits)
    {
        vector<int> all_ids(R);
        for (int i = 0; i < R; ++i) all_ids[i] = i;
        Hits hits(q, all_ids);
        Bytes out = init_literals(p);
        uint8_t* buf = out.data();
        struct RS { int lo, hi, skip; };
        vector<RS> st;
        st.reserve(p.merged_lits.size() + 1024);
        for (auto [lo, hi] : p.merged_lits) st.push_back({lo, hi, -1});
        long long written = 0;
        while (!st.empty()) {
            RS cur = st.back(); st.pop_back();
            ++res.wsm_queries;
            hits.query_span(cur.lo, cur.hi, res.wsm_nodes, [&](int si) {
                const auto& s = hits.sources[si];
                if (s.id == cur.skip) return;
                const Cmd& cmd = q[s.id];
                int p_lo = std::max(cur.lo, s.lo), p_hi = std::min(cur.hi, s.hi);
                int w = p_hi - p_lo, dx = cmd.dx, adx = dx > 0 ? dx : -dx;
                ++res.wsm_hits;
                if (dx > 0 && w == dx && p_lo - dx > cmd.lo) {
                    int fl = p_lo - cmd.lo;
                    fill_periodic_left_exact(buf, cmd.lo, p_lo, dx);
                    written += fl; ++res.wsm_closures;
                    res.wsm_steps_saved += (fl + dx - 1) / dx - 1;
                    res.wsm_period_bytes += fl;
                    st.push_back({cmd.lo, p_lo, s.id});
                    return;
                }
                if (dx < 0 && w == adx && p_hi + adx < cmd.hi) {
                    int fl = cmd.hi - p_hi;
                    fill_periodic_right_exact(buf, p_hi, cmd.hi, adx);
                    written += fl; ++res.wsm_closures;
                    res.wsm_steps_saved += (fl + adx - 1) / adx - 1;
                    res.wsm_period_bytes += fl;
                    st.push_back({p_hi, cmd.hi, s.id});
                    return;
                }
                int d_lo = p_lo - dx, d_hi = p_hi - dx;
                std::memcpy(buf + d_lo, buf + p_lo, size_t(w));
                written += w;
                st.push_back({d_lo, d_hi, -1});
            });
        }
        assert(out == expected);
        long long E = 0; for (auto& c : q) E += c.hi - c.lo;
        assert(written == E);
    }

    // 1. Build reverse adjacency list rev[j] = { i != j : C_j overlaps S_i }
    //    using sorted disjoint C_0..C_{R-1}!
    vector<int> indeg(R, 0);
    vector<int> out_cnt(R, 0);
    // First pass: count edges for flat CSR
    vector<std::pair<int,int>> edge_list;
    edge_list.reserve(size_t(R) * 2);
    for (int i = 0; i < R; ++i) {
        int s_lo = q[i].lo + q[i].dx;
        int s_hi = q[i].hi + q[i].dx;
        if (s_lo < q[i].hi && s_hi > q[i].lo) ++res.self_loops;
        // First command j with q[j].hi > s_lo
        auto it = std::upper_bound(q.begin(), q.end(), s_lo,
                                   [](int x, const Cmd& c) { return x < c.hi; });
        int j = int(it - q.begin());
        while (j < R && q[j].lo < s_hi) {
            if (j != i) {
                edge_list.push_back({j, i});
                ++indeg[i];
                ++out_cnt[j];
            }
            ++j;
        }
    }
    res.edges = int(edge_list.size());
    vector<int> rev_off(R + 1, 0);
    for (int j = 0; j < R; ++j) rev_off[j + 1] = rev_off[j] + out_cnt[j];
    vector<int> rev_dst(edge_list.size());
    vector<int> cur_pos = rev_off;
    for (auto [j, i] : edge_list) rev_dst[cur_pos[j]++] = i;

    // 2. Tarjan SCC on G_cmd (directed j -> i) to classify DAG vs SCCs exactly!
    // Iterative Tarjan to avoid recursion stack overflow on large R.
    vector<int> disc(R, -1), low(R, 0), comp(R, -1);
    vector<uint8_t> on_st(R, 0);
    vector<int> tarjan_st;
    vector<vector<int>> sccs;
    int timer = 0;
    struct Frame { int u, ei; };
    vector<Frame> dfs;
    for (int start = 0; start < R; ++start) {
        if (disc[start] != -1) continue;
        disc[start] = low[start] = timer++;
        tarjan_st.push_back(start);
        on_st[start] = 1;
        dfs.push_back({start, rev_off[start]});
        while (!dfs.empty()) {
            auto& f = dfs.back();
            int u = f.u;
            if (f.ei < rev_off[u + 1]) {
                int v = rev_dst[f.ei++];
                if (disc[v] == -1) {
                    disc[v] = low[v] = timer++;
                    tarjan_st.push_back(v);
                    on_st[v] = 1;
                    dfs.push_back({v, rev_off[v]});
                } else if (on_st[v]) {
                    low[u] = std::min(low[u], disc[v]);
                }
            } else {
                if (low[u] == disc[u]) {
                    int cid = int(sccs.size());
                    sccs.emplace_back();
                    while (true) {
                        int w = tarjan_st.back();
                        tarjan_st.pop_back();
                        on_st[w] = 0;
                        comp[w] = cid;
                        sccs.back().push_back(w);
                        if (w == u) break;
                    }
                }
                dfs.pop_back();
                if (!dfs.empty()) low[dfs.back().u] = std::min(low[dfs.back().u], low[u]);
            }
        }
    }

    // 3. Evaluate in reverse topological order of SCC DAG!
    // Note: Tarjan emits SCCs in REVERSE topological order of edges j -> i
    // (i.e. sinks first, sources last). So iterating sccs from back to front
    // gives topological order: EVERY donor SCC finishes BEFORE any dependent SCC!
    Bytes out = init_literals(p);
    uint8_t* buf = out.data();
    vector<uint8_t> done_cmd(R, 0);
    // Also count pure initial Kahn peel separately for diagnostics!
    {
        vector<int> deg = indeg;
        vector<int> qk;
        for (int i = 0; i < R; ++i) if (deg[i] == 0) qk.push_back(i);
        size_t head = 0;
        while (head < qk.size()) {
            int u = qk[head++];
            ++res.kahn_cmds;
            res.kahn_bytes += (q[u].hi - q[u].lo);
            for (int e = rev_off[u]; e < rev_off[u + 1]; ++e) {
                int v = rev_dst[e];
                if (--deg[v] == 0) qk.push_back(v);
            }
        }
    }

    long long total_written = 0;
    for (int cid = int(sccs.size()) - 1; cid >= 0; --cid) {
        const auto& members = sccs[cid];
        if (members.size() == 1) {
            int id = members[0];
            exec_whole_cmd(buf, q[id]);
            done_cmd[id] = 1;
            int w = q[id].hi - q[id].lo;
            total_written += w;
            ++res.hyb_whole_copies;
            res.hyb_whole_bytes += w;
        } else {
            ++res.scc_count;
            res.scc_cmds += int(members.size());
            res.max_scc = std::max<long long>(res.max_scc, int(members.size()));
            // Sort SCC commands by lo so we can find the EXACT ready complement intervals!
            vector<int> sorted_m = members;
            std::sort(sorted_m.begin(), sorted_m.end(), [&](int a, int b) { return q[a].lo < q[b].lo; });
            long long scc_b = 0;
            for (int id : sorted_m) scc_b += (q[id].hi - q[id].lo);
            res.scc_bytes += scc_b;

            // Every byte OUTSIDE union_{id in sorted_m} C_id that is needed by S_id is ALREADY WRITTEN!
            // Because we process SCCs in topological order, ALL other commands with C_j overlapping S_id
            // have ALREADY completed!
            // Build Hits ONLY over sorted_m!
            Hits scc_hits(q, sorted_m);
            // Compute the union of donor intervals [s_lo, s_hi) of sorted_m, then subtract union of C_id (id in sorted_m)!
            // Every remaining interval in (union S_id) \ (union C_id) is ALREADY READY!
            vector<std::pair<int,int>> donor_union;
            donor_union.reserve(sorted_m.size());
            for (int id : sorted_m) donor_union.push_back({q[id].lo + q[id].dx, q[id].hi + q[id].dx});
            std::sort(donor_union.begin(), donor_union.end());
            vector<std::pair<int,int>> merged_donors;
            for (auto [l, r] : donor_union) {
                if (!merged_donors.empty() && merged_donors.back().second >= l)
                    merged_donors.back().second = std::max(merged_donors.back().second, r);
                else
                    merged_donors.push_back({l, r});
            }
            // Subtract disjoint sorted C_id (id in sorted_m) from merged_donors -> initial ready spans!
            struct RS { int lo, hi, skip; };
            vector<RS> st;
            size_t ci = 0;
            for (auto [dl, dr] : merged_donors) {
                int pos = dl;
                while (ci < sorted_m.size() && q[sorted_m[ci]].hi <= pos) ++ci;
                size_t k = ci;
                while (k < sorted_m.size() && q[sorted_m[k]].lo < dr) {
                    int cl = q[sorted_m[k]].lo, ch = q[sorted_m[k]].hi;
                    if (pos < cl) st.push_back({pos, cl, -1});
                    pos = std::max(pos, ch);
                    if (pos >= dr) break;
                    ++k;
                }
                if (pos < dr) st.push_back({pos, dr, -1});
            }

            long long scc_written = 0;
            while (!st.empty()) {
                RS cur = st.back(); st.pop_back();
                ++res.hyb_ws_queries;
                scc_hits.query_span(cur.lo, cur.hi, res.hyb_ws_nodes, [&](int si) {
                    const auto& s = scc_hits.sources[si];
                    if (s.id == cur.skip) return;
                    const Cmd& cmd = q[s.id];
                    int p_lo = std::max(cur.lo, s.lo), p_hi = std::min(cur.hi, s.hi);
                    int w = p_hi - p_lo, dx = cmd.dx, adx = dx > 0 ? dx : -dx;
                    ++res.hyb_ws_hits;
                    if (dx > 0 && w == dx && p_lo - dx > cmd.lo) {
                        int fl = p_lo - cmd.lo;
                        fill_periodic_left_exact(buf, cmd.lo, p_lo, dx);
                        scc_written += fl; ++res.hyb_ws_closures;
                        st.push_back({cmd.lo, p_lo, s.id});
                        return;
                    }
                    if (dx < 0 && w == adx && p_hi + adx < cmd.hi) {
                        int fl = cmd.hi - p_hi;
                        fill_periodic_right_exact(buf, p_hi, cmd.hi, adx);
                        scc_written += fl; ++res.hyb_ws_closures;
                        st.push_back({p_hi, cmd.hi, s.id});
                        return;
                    }
                    int d_lo = p_lo - dx, d_hi = p_hi - dx;
                    std::memcpy(buf + d_lo, buf + p_lo, size_t(w));
                    scc_written += w;
                    st.push_back({d_lo, d_hi, -1});
                });
            }
            assert(scc_written == scc_b);
            res.hyb_ws_bytes += scc_written;
            total_written += scc_written;
            for (int id : sorted_m) done_cmd[id] = 1;
        }
    }
    res.downstream_cmds = R - res.kahn_cmds - res.scc_cmds;
    long long E = 0; for (auto& c : q) E += c.hi - c.lo;
    res.downstream_bytes = E - res.kahn_bytes - res.scc_bytes;
    assert(total_written == E);
    assert(out == expected);
    return res;
}

int main(int argc, char** argv) {
    // 1. Check all 11,807 synthetic cases
    int tiny = 0;
    long long syn_cmds = 0, syn_scc_cmds = 0, syn_whole = 0, syn_ws_hits = 0;
    synthetic([&](const Column& c) {
        Dense d(c);
        if (d.period != c.n) return;
        auto e = d.scalar(c.primary);
        if (!e) return;
        auto p = build_program(c);
        auto r = analyze_and_eval(p, *e);
        syn_cmds += r.cmds; syn_scc_cmds += r.scc_cmds;
        syn_whole += r.hyb_whole_copies; syn_ws_hits += r.hyb_ws_hits;
        ++tiny;
    });
    std::cout << "SYN_SCC," << tiny << ',' << syn_cmds << ',' << syn_scc_cmds
              << ',' << syn_whole << ',' << syn_ws_hits << '\n';

    // 2. Check Fibonacci k=8..24
    vector<int> f{0, 1};
    for (int k = 2; k <= 24; ++k) {
        f.push_back(f[k - 1] + f[k - 2]);
        if (k >= 8) {
            int n = f[k], d = f[k - 2];
            int s = (k % 2) ? d : (n - d);
            Bytes l(s, 1); l.resize(n, 0);
            auto c = from(l, 0);
            Dense dense(c);
            auto expected = dense.scalar(0);
            auto p = build_program(c);
            auto r = analyze_and_eval(p, *expected);
            if (k == 8 || k == 16 || k == 24)
                std::cout << "FIB_SCC," << k << ',' << n << ',' << r.cmds << ',' << r.scc_cmds
                          << ',' << r.hyb_whole_copies << ',' << r.hyb_ws_queries << ',' << r.hyb_ws_hits << '\n';
        }
    }

    if (argc < 2) return 0;

    // 3. All 431 Wikidata blocks
    long long tot_cmds = 0, tot_edges = 0, tot_self = 0, tot_mlits = 0;
    long long tot_kahn_c = 0, tot_kahn_b = 0, tot_scc_c = 0, tot_scc_b = 0, tot_scc_n = 0;
    long long tot_dn_c = 0, tot_dn_b = 0;
    long long tot_hyb_wc = 0, tot_hyb_wb = 0, tot_hyb_wq = 0, tot_hyb_wh = 0, tot_hyb_wn = 0, tot_hyb_wbytes = 0, tot_hyb_wcl = 0;
    long long tot_wsm_q = 0, tot_wsm_h = 0, tot_wsm_n = 0, tot_wsm_cl = 0, tot_wsm_ss = 0, tot_wsm_pb = 0;
    long long max_scc = 0;
    int zero_scc_blocks = 0;

    for (int block = 0; block < 431; ++block) {
        const auto name = stem(argv[1], block);
        const auto c = read(name);
        auto ref = file(name + ".block");
        Bytes expected(ref.begin() + 4, ref.end());
        assert(crc(expected) == c.crc);
        auto p = build_program(c);
        auto r = analyze_and_eval(p, expected);
        tot_cmds += r.cmds; tot_edges += r.edges; tot_self += r.self_loops; tot_mlits += r.merged_lit_count;
        tot_kahn_c += r.kahn_cmds; tot_kahn_b += r.kahn_bytes;
        tot_scc_c += r.scc_cmds; tot_scc_b += r.scc_bytes; tot_scc_n += r.scc_count;
        tot_dn_c += r.downstream_cmds; tot_dn_b += r.downstream_bytes;
        tot_hyb_wc += r.hyb_whole_copies; tot_hyb_wb += r.hyb_whole_bytes;
        tot_hyb_wq += r.hyb_ws_queries; tot_hyb_wh += r.hyb_ws_hits;
        tot_hyb_wn += r.hyb_ws_nodes; tot_hyb_wbytes += r.hyb_ws_bytes; tot_hyb_wcl += r.hyb_ws_closures;
        tot_wsm_q += r.wsm_queries; tot_wsm_h += r.wsm_hits; tot_wsm_n += r.wsm_nodes;
        tot_wsm_cl += r.wsm_closures; tot_wsm_ss += r.wsm_steps_saved; tot_wsm_pb += r.wsm_period_bytes;
        max_scc = std::max(max_scc, r.max_scc);
        if (r.scc_cmds == 0) ++zero_scc_blocks;
    }

    std::cout << "WIKI_431_WSM_MERGED_LIT," << tot_mlits << ',' << tot_wsm_q << ',' << tot_wsm_h
              << ',' << tot_wsm_n << ',' << tot_wsm_cl << ',' << tot_wsm_ss << ',' << tot_wsm_pb << '\n';
    std::cout << "WIKI_431_CMD_GRAPH,cmds=" << tot_cmds << ",edges=" << tot_edges << ",self_loops=" << tot_self
              << ",zero_scc_blocks=" << zero_scc_blocks << "/431"
              << ",kahn_cmds=" << tot_kahn_c << ",kahn_bytes=" << tot_kahn_b
              << ",scc_count=" << tot_scc_n << ",scc_cmds=" << tot_scc_c << ",scc_bytes=" << tot_scc_b << ",max_scc=" << max_scc
              << ",downstream_cmds=" << tot_dn_c << ",downstream_bytes=" << tot_dn_b << '\n';
    std::cout << "WIKI_431_SCC_HYBRID,whole_copies=" << tot_hyb_wc << ",whole_bytes=" << tot_hyb_wb
              << ",scc_ws_queries=" << tot_hyb_wq << ",scc_ws_hits=" << tot_hyb_wh
              << ",scc_ws_nodes=" << tot_hyb_wn << ",scc_ws_bytes=" << tot_hyb_wbytes
              << ",scc_ws_closures=" << tot_hyb_wcl << '\n';
    return 0;
}

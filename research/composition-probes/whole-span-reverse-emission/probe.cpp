#include "differences/demand.hpp"
#include "diagonal/test.hpp"
#include <algorithm>
#include <chrono>
#include <climits>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <iomanip>
#include <iostream>
#include <numeric>
#include <tuple>
#include <vector>

using namespace crossing;

struct Cmd {
    int lo, hi, dx;
};
struct Literal {
    int lo, hi, byte;
};
struct Program {
    int n;
    vector<Cmd> commands;
    vector<Literal> literals;
    vector<std::pair<int, int>> merged_lits;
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

inline void init_literals_into(const Program& p, Bytes& out) {
    out.resize(p.n);
    uint8_t* buf = out.data();
    for (auto lit : p.literals) {
        int len = lit.hi - lit.lo;
        if (len == 1)
            buf[lit.lo] = uint8_t(lit.byte);
        else
            std::memset(buf + lit.lo, lit.byte, size_t(len));
    }
}

inline void fill_periodic_left_exact(uint8_t* out, int lo, int p, int dx) {
    int total = p - lo;
    if (dx == 1) {
        std::memset(out + lo, out[p], size_t(total));
        return;
    }
    int filled = 0;
    int chunk = dx;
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
    if (d == 1) {
        std::memset(out + q, out[q - 1], size_t(total));
        return;
    }
    int filled = 0;
    int chunk = d;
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
        fill_periodic_left_exact(out, cmd.lo, cmd.hi, dx);
    } else {
        fill_periodic_right_exact(out, cmd.lo, cmd.hi, adx);
    }
}

// ---------------------------------------------------------------------------
// Donor interval tree (bc5cde4d Hits + iterative whole-span overlap query)
// ---------------------------------------------------------------------------
struct Hits {
    struct Source {
        int lo, hi, id;
    };
    vector<Source> sources;
    vector<int> order, max_end;
    int base = 1;

    explicit Hits(const vector<Cmd>& cmds) : order(cmds.size()) {
        sources.reserve(cmds.size());
        for (int i = 0; i < int(cmds.size()); ++i) {
            const Cmd& c = cmds[i];
            sources.push_back({c.lo + c.dx, c.hi + c.dx, i});
        }
        build_tree(true);
    }

    Hits(const vector<Cmd>& cmds, const vector<int>& subset) {
        sources.reserve(subset.size());
        for (int id : subset) {
            const Cmd& c = cmds[id];
            sources.push_back({c.lo + c.dx, c.hi + c.dx, id});
        }
        build_tree(false);
    }

    void build_tree(bool fill_order) {
        std::sort(sources.begin(), sources.end(), [](const Source& a, const Source& b) {
            return std::tie(a.lo, a.id) < std::tie(b.lo, b.id);
        });
        while (base < int(sources.size())) base *= 2;
        max_end.assign(2 * base, -1);
        for (int j = 0; j < int(sources.size()); ++j) {
            if (fill_order) order[sources[j].id] = j;
            max_end[base + j] = sources[j].hi;
        }
        for (int j = base - 1; j >= 1; --j)
            max_end[j] = std::max(max_end[2 * j], max_end[2 * j + 1]);
    }

    int first(int j, int l, int h, int from, int until, int at, long long& nodes) const {
        ++nodes;
        if (h <= from || l >= until || max_end[j] <= at) return -1;
        if (h == l + 1) return l;
        int mid = l + (h - l) / 2;
        int found = first(2 * j, l, mid, from, until, at, nodes);
        return found >= 0 ? found : first(2 * j + 1, mid, h, from, until, at, nodes);
    }
    int next(int at, int from, long long& nodes) const {
        auto end = std::upper_bound(sources.begin(), sources.end(), at,
                                    [](int x, const Source& s) { return x < s.lo; });
        return first(1, 0, base, from, int(end - sources.begin()), at, nodes);
    }

    template <class Fn>
    void query_span(int a, int b, long long& nodes, Fn&& fn) const {
        if (sources.empty()) return;
        auto end = std::lower_bound(sources.begin(), sources.end(), b,
                                    [](const Source& s, int x) { return s.lo < x; });
        int limit = int(end - sources.begin());
        if (limit == 0 || max_end[1] <= a) {
            ++nodes;
            return;
        }
        struct Node { int j, l, h; };
        Node st[64];
        int sp = 0;
        st[sp++] = {1, 0, base};
        while (sp > 0) {
            Node cur = st[--sp];
            ++nodes;
            if (cur.l >= limit || max_end[cur.j] <= a) continue;
            if (cur.h == cur.l + 1) {
                fn(cur.l);
                continue;
            }
            int mid = cur.l + (cur.h - cur.l) / 2;
            if (mid < limit && max_end[2 * cur.j + 1] > a)
                st[sp++] = {2 * cur.j + 1, mid, cur.h};
            if (max_end[2 * cur.j] > a)
                st[sp++] = {2 * cur.j, cur.l, mid};
        }
    }
};

// ---------------------------------------------------------------------------
// Control 0: bc5cde4d bytewise reverse forest traversal
// ---------------------------------------------------------------------------
struct ByteRevStats {
    long long written = 0, queries = 0, nodes = 0, backtracks = 0;
};

ByteRevStats run_byte_rev(const Program& p, Bytes& out) {
    init_literals_into(p, out);
    const Hits hits(p.commands);
    ByteRevStats w;
    for (auto lit : p.literals) {
        for (int root = lit.lo; root < lit.hi; ++root) {
            int x = root, from = 0;
            while (true) {
                ++w.queries;
                int k = hits.next(x, from, w.nodes);
                if (k >= 0) {
                    const Cmd& cmd = p.commands[hits.sources[k].id];
                    int child = x - cmd.dx;
                    out[child] = out[x];
                    ++w.written;
                    x = child;
                    from = 0;
                } else {
                    if (x == root) break;
                    ++w.backtracks;
                    auto it = std::upper_bound(p.commands.begin(), p.commands.end(), x,
                                               [](int pos, const Cmd& c) { return pos < c.lo; }) - 1;
                    x += it->dx;
                    from = hits.order[it - p.commands.begin()] + 1;
                }
            }
        }
    }
    return w;
}

// ---------------------------------------------------------------------------
// Control 1: 5f25620a top-down whole-copy demand
// ---------------------------------------------------------------------------
struct DemandStats {
    long long main_cmds = 0, nested_cmds = 0, written = 0, replay_bytes = 0, edges = 0, checks = 0;
    int peak_stack = 0;
};

DemandStats run_demand_whole(const Program& p, Bytes& out) {
    init_literals_into(p, out);
    DemandStats s;
    const auto& q = p.commands;
    int r = int(q.size());
    vector<uint8_t> state(r, 0);
    static constexpr int shift = 6;
    vector<int> index;
    index.reserve((p.n >> shift) + 1);
    int j = 0;
    for (int i = 0; i < p.n; i += (1 << shift)) {
        while (j < r && q[j].hi <= i) ++j;
        index.push_back(j);
    }
    struct Need { int x, lo, hi, cursor; bool whole; };
    vector<Need> stack;
    auto enter = [&](int i, int l, int h) {
        bool full = !state[i];
        if (full) { l = q[i].lo; h = q[i].hi; state[i] = 1; ++s.main_cmds; }
        else { ++s.nested_cmds; s.replay_bytes += (h - l); }
        int a = l + q[i].dx;
        int u = index[a >> shift];
        while (u < r && q[u].hi <= a) { ++u; ++s.checks; }
        stack.push_back({i, l, h, u, full});
        s.peak_stack = std::max(s.peak_stack, int(stack.size()));
    };
    for (int z = 0; z < r; ++z) {
        if (!state[z]) {
            enter(z, q[z].lo, q[z].hi);
            while (!stack.empty()) {
                auto& t = stack.back();
                const Cmd& e = q[t.x];
                int a = t.lo + e.dx, b = t.hi + e.dx, i = t.cursor;
                if (i < r && q[i].lo < b) {
                    ++t.cursor;
                    ++s.edges;
                    if (state[i] != 2)
                        enter(i, std::max(a, q[i].lo), std::min(b, q[i].hi));
                } else {
                    std::memmove(out.data() + t.lo, out.data() + a, size_t(t.hi - t.lo));
                    s.written += (t.hi - t.lo);
                    if (t.whole) state[t.x] = 2;
                    stack.pop_back();
                }
            }
        }
    }
    return s;
}

// ---------------------------------------------------------------------------
// Control 2: 5f25620a wave-based Ready bitmap evaluator
// ---------------------------------------------------------------------------
struct WaveStats {
    long long waves = 0, pieces = 0, tests = 0, probes = 0, written = 0;
    int peak_todo = 0;
};

WaveStats run_wave_bitmap(const Program& p, Bytes& out) {
    init_literals_into(p, out);
    WaveStats ws;
    crossing::Stats dummy;
    Ready ok(p.n);
    for (auto [lo, hi] : p.merged_lits) ok.put(lo, hi - lo);
    vector<Copy> todo, later;
    todo.reserve(p.commands.size());
    for (const auto& c : p.commands)
        todo.push_back({c.lo, c.lo + c.dx, c.hi - c.lo});
    while (!todo.empty()) {
        ++ws.waves;
        ws.peak_todo = std::max(ws.peak_todo, int(todo.size()));
        later.clear();
        for (auto c : todo) {
            while (c.n) {
                ++ws.tests;
                int len = ok.span(c.src, c.n, dummy);
                int h = std::abs(len);
                if (len < 0) later.push_back({c.dest, c.src, h});
                else {
                    std::memcpy(out.data() + c.dest, out.data() + c.src, size_t(h));
                    ok.put(c.dest, h);
                    ws.written += h;
                    ++ws.pieces;
                }
                c.src += h; c.dest += h; c.n -= h;
            }
        }
        std::swap(later, todo);
    }
    ws.probes = dummy.probes;
    return ws;
}

// ---------------------------------------------------------------------------
// Candidates A & B: Direct Whole-Span Reverse Emission (raw vs merged lits)
// ---------------------------------------------------------------------------
struct WholeSpanStats {
    long long queries = 0, hits = 0, nodes = 0, written = 0;
    long long period_closures = 0, period_steps_saved = 0, period_bytes = 0;
    int peak_frontier = 0;
};

template <bool MERGED_LITS, bool PERIODIC>
WholeSpanStats run_whole_span(const Program& p, Bytes& out) {
    init_literals_into(p, out);
    const Hits hits(p.commands);
    WholeSpanStats st;
    struct RS { int lo, hi, skip_cmd; };
    vector<RS> frontier;
    if constexpr (MERGED_LITS) {
        frontier.reserve(p.merged_lits.size() + 1024);
        for (auto [lo, hi] : p.merged_lits) frontier.push_back({lo, hi, -1});
    } else {
        frontier.reserve(p.literals.size() + 1024);
        for (auto lit : p.literals) frontier.push_back({lit.lo, lit.hi, -1});
    }
    st.peak_frontier = int(frontier.size());
    uint8_t* dst_buf = out.data();
    while (!frontier.empty()) {
        RS cur = frontier.back();
        frontier.pop_back();
        ++st.queries;
        hits.query_span(cur.lo, cur.hi, st.nodes, [&](int src_idx) {
            const auto& s = hits.sources[src_idx];
            if (PERIODIC && s.id == cur.skip_cmd) return;
            const Cmd& cmd = p.commands[s.id];
            int p_lo = std::max(cur.lo, s.lo);
            int p_hi = std::min(cur.hi, s.hi);
            int w = p_hi - p_lo;
            int dx = cmd.dx;
            int adx = dx > 0 ? dx : -dx;
            ++st.hits;
            if constexpr (PERIODIC) {
                if (dx > 0 && w == dx && p_lo - dx > cmd.lo) {
                    int fl = p_lo - cmd.lo;
                    fill_periodic_left_exact(dst_buf, cmd.lo, p_lo, dx);
                    st.written += fl;
                    ++st.period_closures;
                    st.period_bytes += fl;
                    st.period_steps_saved += (fl + dx - 1) / dx - 1;
                    frontier.push_back({cmd.lo, p_lo, s.id});
                    st.peak_frontier = std::max(st.peak_frontier, int(frontier.size()));
                    return;
                }
                if (dx < 0 && w == adx && p_hi + adx < cmd.hi) {
                    int fl = cmd.hi - p_hi;
                    fill_periodic_right_exact(dst_buf, p_hi, cmd.hi, adx);
                    st.written += fl;
                    ++st.period_closures;
                    st.period_bytes += fl;
                    st.period_steps_saved += (fl + adx - 1) / adx - 1;
                    frontier.push_back({p_hi, cmd.hi, s.id});
                    st.peak_frontier = std::max(st.peak_frontier, int(frontier.size()));
                    return;
                }
            }
            int d_lo = p_lo - dx, d_hi = p_hi - dx;
            std::memcpy(dst_buf + d_lo, dst_buf + p_lo, size_t(w));
            st.written += w;
            frontier.push_back({d_lo, d_hi, -1});
            st.peak_frontier = std::max(st.peak_frontier, int(frontier.size()));
        });
    }
    return st;
}

// ---------------------------------------------------------------------------
// Candidate C: On-the-Fly Forward Tarjan SCC-Condensed Whole-Span Reverse Emission
// Zero explicit graph/CSR allocation, zero global interval tree, zero replay!
// ---------------------------------------------------------------------------
struct SccWsStats {
    long long whole_copies = 0;
    long long whole_bytes = 0;
    long long self_loop_copies = 0;
    long long scc_count = 0;
    long long scc_cmds = 0;
    long long scc_bytes = 0;
    long long ws_queries = 0;
    long long ws_hits = 0;
    long long ws_nodes = 0;
    long long ws_closures = 0;
    long long written = 0;
    long long edges_scanned = 0;
    int peak_dfs = 0;
    int peak_tarjan = 0;
    int peak_ws_frontier = 0;
    long long width_hist[8] = {};
    long long width_bytes[8] = {};
};

inline int width_bucket(int w) {
    if (w <= 1) return 0;
    if (w <= 3) return 1;
    if (w <= 7) return 2;
    if (w <= 15) return 3;
    if (w <= 31) return 4;
    if (w <= 63) return 5;
    if (w <= 255) return 6;
    return 7;
}

template <bool COLLECT_STATS = false>
SccWsStats run_scc_ws(const Program& p, Bytes& out) {
    init_literals_into(p, out);
    SccWsStats st;
    const auto& q = p.commands;
    const int R = int(q.size());
    if (R == 0) return st;

    // 1. Lightweight shift=6 destination directory over sorted disjoint C_0..C_{R-1}
    static constexpr int shift = 6;
    vector<int> index;
    index.reserve((p.n >> shift) + 1);
    int j_dir = 0;
    for (int pos = 0; pos < p.n; pos += (1 << shift)) {
        while (j_dir < R && q[j_dir].hi <= pos) ++j_dir;
        index.push_back(j_dir);
    }

    // 2. On-the-fly iterative Tarjan SCC on forward dependency graph u -> {v != u : C_v overlaps S_u}
    // disc[u] == -1: unvisited; 0 <= disc[u] < INT_MAX: on stack; disc[u] == INT_MAX: executed.
    struct NodeState { int disc, low; };
    vector<NodeState> ns(R, {-1, 0});
    vector<int> tarjan_st;
    tarjan_st.reserve(std::min(R, 4096));
    struct DfsFrame { int u, cur_v, s_hi; };
    vector<DfsFrame> dfs;
    dfs.reserve(std::min(R, 4096));
    vector<int> scc_members;
    vector<std::pair<int, int>> donor_union, merged_donors;
    struct RS { int lo, hi, skip_cmd; };
    vector<RS> ws_st;

    uint8_t* buf = out.data();
    int timer = 0;

    auto start_node = [&](int u) {
        ns[u].disc = ns[u].low = timer++;
        tarjan_st.push_back(u);
        int s_lo = q[u].lo + q[u].dx;
        int s_hi = q[u].hi + q[u].dx;
        int v = index[s_lo >> shift];
        while (v < R && q[v].hi <= s_lo) ++v;
        dfs.push_back({u, v, s_hi});
        if constexpr (COLLECT_STATS) {
            st.peak_dfs = std::max(st.peak_dfs, int(dfs.size()));
            st.peak_tarjan = std::max(st.peak_tarjan, int(tarjan_st.size()));
        }
    };

    for (int root = 0; root < R; ++root) {
        if (ns[root].disc != -1) continue;
        start_node(root);
        while (!dfs.empty()) {
            auto& f = dfs.back();
            int u = f.u;
            int v = f.cur_v;
            if (v < R && q[v].lo < f.s_hi) {
                f.cur_v = v + 1;
                if (v == u) continue; // self-overlap handled by periodic fill!
                if constexpr (COLLECT_STATS) ++st.edges_scanned;
                int dv = ns[v].disc;
                if (dv == -1) {
                    start_node(v);
                } else if (dv != INT_MAX) {
                    if (dv < ns[u].low) ns[u].low = dv;
                }
            } else {
                // Finished exploring all donors of u
                if (ns[u].low == ns[u].disc) {
                    if (tarjan_st.back() == u) {
                        // Fast path (96.55% of commands): singleton SCC!
                        tarjan_st.pop_back();
                        ns[u].disc = INT_MAX;
                        exec_whole_cmd(buf, q[u]);
                        if constexpr (COLLECT_STATS) {
                            int w = q[u].hi - q[u].lo;
                            st.written += w;
                            ++st.whole_copies;
                            st.whole_bytes += w;
                            int adx = q[u].dx > 0 ? q[u].dx : -q[u].dx;
                            if (w > adx) ++st.self_loop_copies;
                            int b = width_bucket(w);
                            ++st.width_hist[b];
                            st.width_bytes[b] += w;
                        }
                    } else {
                        // Non-trivial mutual-cycle SCC (3.45% of commands): exact SCC-local whole-span reverse!
                        scc_members.clear();
                        while (true) {
                            int w = tarjan_st.back();
                            tarjan_st.pop_back();
                            ns[w].disc = INT_MAX;
                            scc_members.push_back(w);
                            if (w == u) break;
                        }
                        std::sort(scc_members.begin(), scc_members.end()); // sorted by id == sorted by lo!

                        // Build tiny SCC-local donor interval tree
                        Hits scc_hits(q, scc_members);

                        // Compute initial ready frontier = (union S_id) \ (union C_id)
                        donor_union.clear();
                        donor_union.reserve(scc_members.size());
                        for (int id : scc_members) {
                            donor_union.push_back({q[id].lo + q[id].dx, q[id].hi + q[id].dx});
                            if constexpr (COLLECT_STATS) st.scc_bytes += (q[id].hi - q[id].lo);
                        }
                        std::sort(donor_union.begin(), donor_union.end());
                        merged_donors.clear();
                        for (auto [l, r] : donor_union) {
                            if (!merged_donors.empty() && merged_donors.back().second >= l)
                                merged_donors.back().second = std::max(merged_donors.back().second, r);
                            else
                                merged_donors.push_back({l, r});
                        }
                        ws_st.clear();
                        size_t ci = 0;
                        const size_t nm = scc_members.size();
                        for (auto [dl, dr] : merged_donors) {
                            int pos = dl;
                            while (ci < nm && q[scc_members[ci]].hi <= pos) ++ci;
                            size_t k = ci;
                            while (k < nm && q[scc_members[k]].lo < dr) {
                                int cl = q[scc_members[k]].lo, ch = q[scc_members[k]].hi;
                                if (pos < cl) ws_st.push_back({pos, cl, -1});
                                pos = std::max(pos, ch);
                                if (pos >= dr) break;
                                ++k;
                            }
                            if (pos < dr) ws_st.push_back({pos, dr, -1});
                        }

                        if constexpr (COLLECT_STATS) {
                            ++st.scc_count;
                            st.scc_cmds += int(nm);
                            st.peak_ws_frontier = std::max(st.peak_ws_frontier, int(ws_st.size()));
                        }
                        long long local_nodes = 0;
                        while (!ws_st.empty()) {
                            RS cur = ws_st.back();
                            ws_st.pop_back();
                            if constexpr (COLLECT_STATS) ++st.ws_queries;
                            scc_hits.query_span(cur.lo, cur.hi, local_nodes, [&](int si) {
                                const auto& s = scc_hits.sources[si];
                                if (s.id == cur.skip_cmd) return;
                                const Cmd& cmd = q[s.id];
                                int p_lo = std::max(cur.lo, s.lo);
                                int p_hi = std::min(cur.hi, s.hi);
                                int w = p_hi - p_lo;
                                int dx = cmd.dx;
                                int adx = dx > 0 ? dx : -dx;
                                if constexpr (COLLECT_STATS) ++st.ws_hits;
                                if (dx > 0 && w == dx && p_lo - dx > cmd.lo) {
                                    int fl = p_lo - cmd.lo;
                                    fill_periodic_left_exact(buf, cmd.lo, p_lo, dx);
                                    if constexpr (COLLECT_STATS) {
                                        st.written += fl;
                                        ++st.ws_closures;
                                        int b = width_bucket(fl);
                                        ++st.width_hist[b];
                                        st.width_bytes[b] += fl;
                                    }
                                    ws_st.push_back({cmd.lo, p_lo, s.id});
                                    return;
                                }
                                if (dx < 0 && w == adx && p_hi + adx < cmd.hi) {
                                    int fl = cmd.hi - p_hi;
                                    fill_periodic_right_exact(buf, p_hi, cmd.hi, adx);
                                    if constexpr (COLLECT_STATS) {
                                        st.written += fl;
                                        ++st.ws_closures;
                                        int b = width_bucket(fl);
                                        ++st.width_hist[b];
                                        st.width_bytes[b] += fl;
                                    }
                                    ws_st.push_back({p_hi, cmd.hi, s.id});
                                    return;
                                }
                                int d_lo = p_lo - dx, d_hi = p_hi - dx;
                                std::memcpy(buf + d_lo, buf + p_lo, size_t(w));
                                if constexpr (COLLECT_STATS) {
                                    st.written += w;
                                    int b = width_bucket(w);
                                    ++st.width_hist[b];
                                    st.width_bytes[b] += w;
                                }
                                ws_st.push_back({d_lo, d_hi, -1});
                            });
                            if constexpr (COLLECT_STATS)
                                st.peak_ws_frontier = std::max(st.peak_ws_frontier, int(ws_st.size()));
                        }
                        if constexpr (COLLECT_STATS) st.ws_nodes += local_nodes;
                    }
                }
                int low_u = ns[u].low;
                dfs.pop_back();
                if (!dfs.empty()) {
                    int parent = dfs.back().u;
                    if (low_u < ns[parent].low) ns[parent].low = low_u;
                }
            }
        }
    }
    return st;
}

static long long nonlit_bytes(const Program& p) {
    long long E = 0;
    for (const auto& c : p.commands) E += (c.hi - c.lo);
    return E;
}

int main(int argc, char** argv) {
    bool do_bench = false;
    std::string blocks_dir;
    for (int i = 1; i < argc; ++i) {
        std::string a = argv[i];
        if (a == "--bench") do_bench = true;
        else blocks_dir = a;
    }

    if (!do_bench) {
        // 1. 11,807 synthetic inputs
        int tiny = 0;
        long long syn_E = 0, syn_whole = 0, syn_scc_cmds = 0, syn_ws_q = 0, syn_ws_h = 0;
        synthetic([&](const Column& c) {
            Dense d(c);
            if (d.period != c.n) return;
            auto e = d.scalar(c.primary);
            if (!e) return;
            auto p = build_program(c);
            long long E = nonlit_bytes(p);
            Bytes o_scc;
            auto st = run_scc_ws<true>(p, o_scc);
            assert(o_scc == *e && st.written == E);
            syn_E += E; syn_whole += st.whole_copies; syn_scc_cmds += st.scc_cmds;
            syn_ws_q += st.ws_queries; syn_ws_h += st.ws_hits;
            ++tiny;
        });
        std::cout << "SYNTHETIC_SCC_WS," << tiny << ',' << syn_E << ',' << syn_whole
                  << ',' << syn_scc_cmds << ',' << syn_ws_q << ',' << syn_ws_h << '\n';

        // 2. Fibonacci k=8..24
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
                Bytes o_scc;
                auto st = run_scc_ws<true>(p, o_scc);
                assert(o_scc == *expected && st.written == n - 3);
                if (k == 8 || k == 16 || k == 24)
                    std::cout << "FIB_SCC_WS," << k << ',' << n << ',' << st.whole_copies
                              << ',' << st.scc_cmds << ',' << st.ws_queries << ',' << st.ws_hits
                              << ',' << st.peak_dfs << ',' << st.peak_ws_frontier << '\n';
            }
        }
        if (blocks_dir.empty()) return 0;

        // 3. 431 Wikidata blocks exactness & full stats for scc-ws
        SccWsStats tot;
        long long tot_E = 0;
        int zero_scc = 0;
        for (int block = 0; block < 431; ++block) {
            const auto name = stem(blocks_dir, block);
            const auto c = read(name);
            auto ref = file(name + ".block");
            Bytes expected(ref.begin() + 4, ref.end());
            assert(crc(expected) == c.crc);
            auto p = build_program(c);
            long long E = nonlit_bytes(p);
            Bytes o_scc;
            auto st = run_scc_ws<true>(p, o_scc);
            assert(o_scc == expected && st.written == E && crc(o_scc) == c.crc);
            tot_E += E;
            tot.whole_copies += st.whole_copies;
            tot.whole_bytes += st.whole_bytes;
            tot.self_loop_copies += st.self_loop_copies;
            tot.scc_count += st.scc_count;
            tot.scc_cmds += st.scc_cmds;
            tot.scc_bytes += st.scc_bytes;
            tot.ws_queries += st.ws_queries;
            tot.ws_hits += st.ws_hits;
            tot.ws_nodes += st.ws_nodes;
            tot.ws_closures += st.ws_closures;
            tot.written += st.written;
            tot.edges_scanned += st.edges_scanned;
            tot.peak_dfs = std::max(tot.peak_dfs, st.peak_dfs);
            tot.peak_tarjan = std::max(tot.peak_tarjan, st.peak_tarjan);
            tot.peak_ws_frontier = std::max(tot.peak_ws_frontier, st.peak_ws_frontier);
            if (st.scc_cmds == 0) ++zero_scc;
            for (int b = 0; b < 8; ++b) {
                tot.width_hist[b] += st.width_hist[b];
                tot.width_bytes[b] += st.width_bytes[b];
            }
        }
        std::cout << "SCC_WS_431,E=" << tot_E << ",written=" << tot.written
                  << ",zero_scc=" << zero_scc << "/431"
                  << ",whole_copies=" << tot.whole_copies << ",whole_bytes=" << tot.whole_bytes
                  << ",self_loops=" << tot.self_loop_copies
                  << ",scc_count=" << tot.scc_count << ",scc_cmds=" << tot.scc_cmds << ",scc_bytes=" << tot.scc_bytes
                  << ",ws_queries=" << tot.ws_queries << ",ws_hits=" << tot.ws_hits << ",ws_nodes=" << tot.ws_nodes
                  << ",edges_scanned=" << tot.edges_scanned
                  << ",peak_dfs=" << tot.peak_dfs << ",peak_tarjan=" << tot.peak_tarjan
                  << ",peak_ws_frontier=" << tot.peak_ws_frontier << '\n';
        const char* labels[8] = {"1", "2..3", "4..7", "8..15", "16..31", "32..63", "64..255", "256+"};
        for (int b = 0; b < 8; ++b)
            std::cout << "SCC_WS_HIST," << labels[b] << ',' << tot.width_hist[b] << ',' << tot.width_bytes[b] << '\n';
        return 0;
    }

    // -----------------------------------------------------------------------
    // Paid timing benchmark (--bench): 5 paired rounds on all 431 Wikidata blocks
    // Every evaluator pays its OWN init_literals + index/graph build + emission!
    // -----------------------------------------------------------------------
    vector<Column> cols;
    vector<uint32_t> expected_crcs;
    cols.reserve(431);
    expected_crcs.reserve(431);
    for (int block = 0; block < 431; ++block) {
        const auto name = stem(blocks_dir, block);
        cols.push_back(read(name));
        expected_crcs.push_back(cols.back().crc);
    }

    using clk = std::chrono::steady_clock;
    auto ms = [](clk::duration d) {
        return std::chrono::duration<double, std::milli>(d).count();
    };

    vector<Program> progs(431);
    auto t0 = clk::now();
    for (int i = 0; i < 431; ++i) progs[i] = build_program(cols[i]);
    double ctor_ms = ms(clk::now() - t0);

    // Also time pure Hits build across all 431 blocks once per round for attribution
    std::cout << std::fixed << std::setprecision(3);
    std::cout << "BENCH_CTOR_431_MS," << ctor_ms << '\n';
    std::cout << "BENCH_HEADER,round,init_lits_ms,hits_build_ms,byte_rev_ms,ws_base_ms,ws_merged_ms,wave_bitmap_ms,demand_whole_ms,scc_ws_ms,crc_ms\n";

    Bytes out;
    out.reserve(900000);
    uint64_t sink = 0;
    for (int round = 0; round < 5; ++round) {
        auto a0 = clk::now();
        for (int i = 0; i < 431; ++i) { init_literals_into(progs[i], out); sink += out[0]; }
        double init_ms = ms(clk::now() - a0);

        auto b0 = clk::now();
        for (int i = 0; i < 431; ++i) { Hits h(progs[i].commands); sink += h.base; }
        double hits_ms = ms(clk::now() - b0);

        // byte_rev: time only on round 0 (very slow ~20-30s) or all 5? Let's time round 0 and 1, or check!
        // Actually 404M queries took ~3 min in census with all 7 arms; byte_rev is probably ~30-60s!
        // Let's time byte_rev on round 0 and round 1 (2 full passes) and fast arms on all 5 rounds!
        double br_ms = -1.0;
        if (round < 2) {
            auto c0 = clk::now();
            for (int i = 0; i < 431; ++i) { run_byte_rev(progs[i], out); sink += out[0] + out.back(); }
            br_ms = ms(clk::now() - c0);
        }

        double wsb_ms = -1.0;
        if (round < 2) {
            auto d0 = clk::now();
            for (int i = 0; i < 431; ++i) { run_whole_span<false, false>(progs[i], out); sink += out[0] + out.back(); }
            wsb_ms = ms(clk::now() - d0);
        }

        double wsm_ms = -1.0;
        if (round < 2) {
            auto e0 = clk::now();
            for (int i = 0; i < 431; ++i) { run_whole_span<true, true>(progs[i], out); sink += out[0] + out.back(); }
            wsm_ms = ms(clk::now() - e0);
        }

        auto f0 = clk::now();
        for (int i = 0; i < 431; ++i) { run_wave_bitmap(progs[i], out); sink += out[0] + out.back(); }
        double wb_ms = ms(clk::now() - f0);

        auto g0 = clk::now();
        for (int i = 0; i < 431; ++i) { run_demand_whole(progs[i], out); sink += out[0] + out.back(); }
        double dm_ms = ms(clk::now() - g0);

        auto h0 = clk::now();
        for (int i = 0; i < 431; ++i) { run_scc_ws<false>(progs[i], out); sink += out[0] + out.back(); }
        double scc_ms = ms(clk::now() - h0);

        double crc_total = 0.0;
        for (int i = 0; i < 431; ++i) {
            run_scc_ws<false>(progs[i], out);
            auto m0 = clk::now();
            uint32_t got = crc(out);
            crc_total += ms(clk::now() - m0);
            assert(got == expected_crcs[i]);
            sink += got;
        }
        if (sink == 1) std::cerr << "impossible\n";

        std::cout << "BENCH," << round << ',' << init_ms << ',' << hits_ms << ',' << br_ms
                  << ',' << wsb_ms << ',' << wsm_ms << ',' << wb_ms << ',' << dm_ms
                  << ',' << scc_ms << ',' << crc_total << '\n';
    }
    return 0;
}

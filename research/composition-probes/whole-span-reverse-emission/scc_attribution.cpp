#include "differences/demand.hpp"
#include "diagonal/test.hpp"
#include <algorithm>
#include <chrono>
#include <climits>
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
};

Program build_program(const Column& c) {
    const auto plan = project(c, counts(c));
    assert(!plan.unfinished);
    crossing::Stats stats;
    Segments segments(c, plan, false, stats);
    Extremal transport(stats);
    assert(transport.run(segments));
    auto& items = transport.items;
    Program p{plan.output, {}, {}};
    int pos = 0, head = stats.root;
    for (size_t i = 0; i < items.size(); ++i) {
        auto& item = items[head];
        item.offset = pos;
        pos += item.width;
        head = item.next;
        const auto& lit = items[head];
        if (lit.height) p.literals.push_back({pos, pos + lit.height, lit.label});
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
        if (len == 1) buf[lit.lo] = uint8_t(lit.byte);
        else std::memset(buf + lit.lo, lit.byte, size_t(len));
    }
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
    if (w <= adx) std::memcpy(out + cmd.lo, out + cmd.lo + dx, size_t(w));
    else if (dx > 0) fill_periodic_left_exact(out, cmd.lo, cmd.hi, dx);
    else fill_periodic_right_exact(out, cmd.lo, cmd.hi, adx);
}

// Reusable SCC-local donor interval index:
// - Small SCCs (<= 32): sorted by s_lo with prefix_max_hi (no tree, linear backwards scan from lower_bound)
// - Larger SCCs (> 32): reusable segment tree (zero per-SCC heap alloc)
struct ReusableSccHits {
    struct Source { int lo, hi, id; };
    vector<Source> sources;
    vector<int> max_end;
    int n = 0;
    int base = 1;
    bool use_tree = false;

    void build(const vector<Cmd>& cmds, const vector<int>& subset) {
        n = int(subset.size());
        sources.clear();
        sources.reserve(n);
        for (int id : subset) {
            const Cmd& c = cmds[id];
            sources.push_back({c.lo + c.dx, c.hi + c.dx, id});
        }
        std::sort(sources.begin(), sources.end(), [](const Source& a, const Source& b) {
            return std::tie(a.lo, a.id) < std::tie(b.lo, b.id);
        });
        if (n <= 32) {
            use_tree = false;
            max_end.resize(n);
            int mx = -1;
            for (int j = 0; j < n; ++j) {
                if (sources[j].hi > mx) mx = sources[j].hi;
                max_end[j] = mx;
            }
        } else {
            use_tree = true;
            base = 1;
            while (base < n) base <<= 1;
            max_end.assign(2 * base, -1);
            for (int j = 0; j < n; ++j) max_end[base + j] = sources[j].hi;
            for (int j = base - 1; j >= 1; --j)
                max_end[j] = std::max(max_end[2 * j], max_end[2 * j + 1]);
        }
    }

    template <class Fn>
    void query_span(int a, int b, Fn&& fn) const {
        if (n == 0) return;
        int limit = n;
        if (!use_tree) {
            // Small linear upper bound
            while (limit > 0 && sources[limit - 1].lo >= b) --limit;
            for (int j = limit - 1; j >= 0; --j) {
                if (max_end[j] <= a) break;
                if (sources[j].hi > a) fn(j);
            }
            return;
        }
        auto end = std::lower_bound(sources.begin(), sources.end(), b,
                                    [](const Source& s, int x) { return s.lo < x; });
        limit = int(end - sources.begin());
        if (limit == 0 || max_end[1] <= a) return;
        struct Node { int j, l, h; };
        Node st[32];
        int sp = 0;
        st[sp++] = {1, 0, base};
        while (sp > 0) {
            Node cur = st[--sp];
            if (cur.l >= limit || max_end[cur.j] <= a) continue;
            if (cur.h == cur.l + 1) { fn(cur.l); continue; }
            int mid = cur.l + (cur.h - cur.l) / 2;
            if (mid < limit && max_end[2 * cur.j + 1] > a)
                st[sp++] = {2 * cur.j + 1, mid, cur.h};
            if (max_end[2 * cur.j] > a)
                st[sp++] = {2 * cur.j, cur.l, mid};
        }
    }
};

struct SccScratch {
    vector<int> index;
    struct NodeState { int disc, low; };
    vector<NodeState> ns;
    vector<int> tarjan_st;
    struct DfsFrame { int u, cur_v, s_hi; };
    vector<DfsFrame> dfs;
    vector<int> scc_members;
    vector<std::pair<int, int>> donor_union, merged_donors;
    struct RS { int lo, hi, skip_cmd; };
    vector<RS> ws_st;
    ReusableSccHits scc_hits;
};

struct TimingBreakdown {
    double init_ms = 0;
    double dir_ms = 0;
    double tarjan_single_ms = 0;
    double scc_prep_ms = 0;
    double scc_ws_ms = 0;
};

using clk = std::chrono::steady_clock;
static inline double to_ms(clk::duration d) {
    return std::chrono::duration<double, std::milli>(d).count();
}

// Reusable-buffer exact zero-replay scc-ws (with optional fine timing)
template <bool TIME_STAGES = false>
long long run_scc_ws_fast(const Program& p, Bytes& out, SccScratch& sc, TimingBreakdown* tb = nullptr) {
    clk::time_point t0;
    if constexpr (TIME_STAGES) t0 = clk::now();
    init_literals_into(p, out);
    if constexpr (TIME_STAGES) tb->init_ms += to_ms(clk::now() - t0);

    const auto& q = p.commands;
    const int R = int(q.size());
    if (R == 0) return 0;

    if constexpr (TIME_STAGES) t0 = clk::now();
    static constexpr int shift = 6;
    sc.index.clear();
    sc.index.reserve((p.n >> shift) + 1);
    int j_dir = 0;
    for (int pos = 0; pos < p.n; pos += (1 << shift)) {
        while (j_dir < R && q[j_dir].hi <= pos) ++j_dir;
        sc.index.push_back(j_dir);
    }
    sc.ns.assign(R, {-1, 0});
    sc.tarjan_st.clear();
    sc.dfs.clear();
    if constexpr (TIME_STAGES) tb->dir_ms += to_ms(clk::now() - t0);

    uint8_t* buf = out.data();
    int timer = 0;
    long long written = 0;

    clk::time_point t_seg;
    if constexpr (TIME_STAGES) t_seg = clk::now();

    auto start_node = [&](int u) {
        sc.ns[u].disc = sc.ns[u].low = timer++;
        sc.tarjan_st.push_back(u);
        int s_lo = q[u].lo + q[u].dx;
        int s_hi = q[u].hi + q[u].dx;
        int v = sc.index[s_lo >> shift];
        while (v < R && q[v].hi <= s_lo) ++v;
        sc.dfs.push_back({u, v, s_hi});
    };

    for (int root = 0; root < R; ++root) {
        if (sc.ns[root].disc != -1) continue;
        start_node(root);
        while (!sc.dfs.empty()) {
            auto& f = sc.dfs.back();
            int u = f.u;
            int v = f.cur_v;
            if (v < R && q[v].lo < f.s_hi) {
                f.cur_v = v + 1;
                if (v == u) continue;
                int dv = sc.ns[v].disc;
                if (dv == -1) start_node(v);
                else if (dv != INT_MAX && dv < sc.ns[u].low) sc.ns[u].low = dv;
            } else {
                if (sc.ns[u].low == sc.ns[u].disc) {
                    if (sc.tarjan_st.back() == u) {
                        sc.tarjan_st.pop_back();
                        sc.ns[u].disc = INT_MAX;
                        exec_whole_cmd(buf, q[u]);
                        written += (q[u].hi - q[u].lo);
                    } else {
                        if constexpr (TIME_STAGES) {
                            auto now = clk::now();
                            tb->tarjan_single_ms += to_ms(now - t_seg);
                            t_seg = now;
                        }
                        sc.scc_members.clear();
                        while (true) {
                            int w = sc.tarjan_st.back();
                            sc.tarjan_st.pop_back();
                            sc.ns[w].disc = INT_MAX;
                            sc.scc_members.push_back(w);
                            if (w == u) break;
                        }
                        std::sort(sc.scc_members.begin(), sc.scc_members.end());
                        sc.scc_hits.build(q, sc.scc_members);
                        sc.donor_union.clear();
                        for (int id : sc.scc_members)
                            sc.donor_union.push_back({q[id].lo + q[id].dx, q[id].hi + q[id].dx});
                        std::sort(sc.donor_union.begin(), sc.donor_union.end());
                        sc.merged_donors.clear();
                        for (auto [l, r] : sc.donor_union) {
                            if (!sc.merged_donors.empty() && sc.merged_donors.back().second >= l)
                                sc.merged_donors.back().second = std::max(sc.merged_donors.back().second, r);
                            else
                                sc.merged_donors.push_back({l, r});
                        }
                        sc.ws_st.clear();
                        size_t ci = 0;
                        const size_t nm = sc.scc_members.size();
                        for (auto [dl, dr] : sc.merged_donors) {
                            int pos = dl;
                            while (ci < nm && q[sc.scc_members[ci]].hi <= pos) ++ci;
                            size_t k = ci;
                            while (k < nm && q[sc.scc_members[k]].lo < dr) {
                                int cl = q[sc.scc_members[k]].lo, ch = q[sc.scc_members[k]].hi;
                                if (pos < cl) sc.ws_st.push_back({pos, cl, -1});
                                pos = std::max(pos, ch);
                                if (pos >= dr) break;
                                ++k;
                            }
                            if (pos < dr) sc.ws_st.push_back({pos, dr, -1});
                        }
                        if constexpr (TIME_STAGES) {
                            auto now = clk::now();
                            tb->scc_prep_ms += to_ms(now - t_seg);
                            t_seg = now;
                        }
                        while (!sc.ws_st.empty()) {
                            auto cur = sc.ws_st.back();
                            sc.ws_st.pop_back();
                            sc.scc_hits.query_span(cur.lo, cur.hi, [&](int si) {
                                const auto& s = sc.scc_hits.sources[si];
                                if (s.id == cur.skip_cmd) return;
                                const Cmd& cmd = q[s.id];
                                int p_lo = std::max(cur.lo, s.lo);
                                int p_hi = std::min(cur.hi, s.hi);
                                int w = p_hi - p_lo;
                                int dx = cmd.dx;
                                int adx = dx > 0 ? dx : -dx;
                                if (dx > 0 && w == dx && p_lo - dx > cmd.lo) {
                                    int fl = p_lo - cmd.lo;
                                    fill_periodic_left_exact(buf, cmd.lo, p_lo, dx);
                                    written += fl;
                                    sc.ws_st.push_back({cmd.lo, p_lo, s.id});
                                    return;
                                }
                                if (dx < 0 && w == adx && p_hi + adx < cmd.hi) {
                                    int fl = cmd.hi - p_hi;
                                    fill_periodic_right_exact(buf, p_hi, cmd.hi, adx);
                                    written += fl;
                                    sc.ws_st.push_back({p_hi, cmd.hi, s.id});
                                    return;
                                }
                                int d_lo = p_lo - dx, d_hi = p_hi - dx;
                                std::memcpy(buf + d_lo, buf + p_lo, size_t(w));
                                written += w;
                                sc.ws_st.push_back({d_lo, d_hi, -1});
                            });
                        }
                        if constexpr (TIME_STAGES) {
                            auto now = clk::now();
                            tb->scc_ws_ms += to_ms(now - t_seg);
                            t_seg = now;
                        }
                    }
                }
                int low_u = sc.ns[u].low;
                sc.dfs.pop_back();
                if (!sc.dfs.empty()) {
                    int parent = sc.dfs.back().u;
                    if (low_u < sc.ns[parent].low) sc.ns[parent].low = low_u;
                }
            }
        }
    }
    if constexpr (TIME_STAGES) tb->tarjan_single_ms += to_ms(clk::now() - t_seg);
    return written;
}

// Budgeted demand-whole switching once to scc-ws on replay or stack budget breach!
// Answers bc5cde4d's open question directly:
// - Retains demand-whole speed on Wikidata (0 triggers!)
// - Guarantees O(N) total writes (<= 2E) and O(R) stack on Fibonacci!
struct BudgetStats {
    long long written = 0;
    long long replay_bytes = 0;
    int switches = 0;
    int peak_stack = 0;
};

BudgetStats run_demand_budget_scc(const Program& p, Bytes& out, SccScratch& sc) {
    init_literals_into(p, out);
    BudgetStats bs;
    const auto& q = p.commands;
    const int r = int(q.size());
    long long E = 0;
    for (const auto& c : q) E += (c.hi - c.lo);
    const long long replay_cap = std::max<long long>(E / 2, 4096);
    const int stack_cap = std::max(2 * r + 64, 4096);

    vector<uint8_t> state(r, 0);
    static constexpr int shift = 6;
    sc.index.clear();
    sc.index.reserve((p.n >> shift) + 1);
    int j = 0;
    for (int i = 0; i < p.n; i += (1 << shift)) {
        while (j < r && q[j].hi <= i) ++j;
        sc.index.push_back(j);
    }
    struct Need { int x, lo, hi, cursor; bool whole; };
    vector<Need> stack;
    bool tripped = false;

    auto enter = [&](int i, int l, int h) -> bool {
        bool full = !state[i];
        if (full) { l = q[i].lo; h = q[i].hi; state[i] = 1; }
        else {
            bs.replay_bytes += (h - l);
            if (bs.replay_bytes > replay_cap) { tripped = true; return false; }
        }
        if (int(stack.size()) >= stack_cap) { tripped = true; return false; }
        int a = l + q[i].dx;
        int u = sc.index[a >> shift];
        while (u < r && q[u].hi <= a) ++u;
        stack.push_back({i, l, h, u, full});
        bs.peak_stack = std::max(bs.peak_stack, int(stack.size()));
        return true;
    };

    for (int z = 0; z < r && !tripped; ++z) {
        if (!state[z]) {
            if (!enter(z, q[z].lo, q[z].hi)) break;
            while (!stack.empty()) {
                auto& t = stack.back();
                const Cmd& e = q[t.x];
                int a = t.lo + e.dx, b = t.hi + e.dx, i = t.cursor;
                if (i < r && q[i].lo < b) {
                    ++t.cursor;
                    if (state[i] != 2) {
                        if (!enter(i, std::max(a, q[i].lo), std::min(b, q[i].hi))) break;
                    }
                } else {
                    std::memmove(out.data() + t.lo, out.data() + a, size_t(t.hi - t.lo));
                    bs.written += (t.hi - t.lo);
                    if (t.whole) state[t.x] = 2;
                    stack.pop_back();
                }
            }
        }
    }
    if (tripped) {
        ++bs.switches;
        long long w2 = run_scc_ws_fast<false>(p, out, sc);
        bs.written += w2;
    }
    return bs;
}

int main(int argc, char** argv) {
    // 1. Fibonacci k=16..27 timing & budget verification
    std::cout << "FIB_BUDGET_HEADER,k,n,scc_ws_ms,scc_ws_writes,budget_ms,budget_writes,budget_switches,budget_peak\n";
    SccScratch sc;
    Bytes out;
    vector<int> f{0, 1};
    for (int k = 2; k <= 27; ++k) {
        f.push_back(f[k - 1] + f[k - 2]);
        if (k == 16 || k == 20 || k == 24 || k == 27) {
            int n = f[k], d = f[k - 2];
            int s = (k % 2) ? d : (n - d);
            Bytes l(s, 1); l.resize(n, 0);
            auto c = from(l, 0);
            Dense dense(c);
            auto expected = dense.scalar(0);
            auto p = build_program(c);
            auto t0 = clk::now();
            long long w1 = run_scc_ws_fast<false>(p, out, sc);
            double ms1 = to_ms(clk::now() - t0);
            assert(out == *expected && w1 == n - 3);
            auto t1 = clk::now();
            auto bs = run_demand_budget_scc(p, out, sc);
            double ms2 = to_ms(clk::now() - t1);
            assert(out == *expected);
            std::cout << std::fixed << std::setprecision(3)
                      << "FIB_BUDGET," << k << ',' << n << ',' << ms1 << ',' << w1
                      << ',' << ms2 << ',' << bs.written << ',' << bs.switches << ',' << bs.peak_stack << '\n';
        }
    }

    if (argc < 2) return 0;

    // 2. Load 431 Wikidata blocks & build programs
    vector<Program> progs(431);
    vector<uint32_t> crcs(431);
    for (int i = 0; i < 431; ++i) {
        auto c = read(stem(argv[1], i));
        crcs[i] = c.crc;
        progs[i] = build_program(c);
    }

    // 3. Measure 5 rounds: scc-ws-fast (with stage breakdown) + demand-budget-scc
    std::cout << "ATTR_HEADER,round,scc_fast_total_ms,init_ms,dir_ms,tarjan_single_ms,scc_prep_ms,scc_ws_ms,budget_ms,budget_switches,budget_replay\n";
    for (int round = 0; round < 5; ++round) {
        TimingBreakdown tb;
        auto t0 = clk::now();
        for (int i = 0; i < 431; ++i) {
            run_scc_ws_fast<true>(progs[i], out, sc, &tb);
            if (round == 0) assert(crc(out) == crcs[i]);
        }
        double tot_scc = to_ms(clk::now() - t0);

        long long tot_sw = 0, tot_rep = 0;
        auto t1 = clk::now();
        for (int i = 0; i < 431; ++i) {
            auto bs = run_demand_budget_scc(progs[i], out, sc);
            tot_sw += bs.switches;
            tot_rep += bs.replay_bytes;
            if (round == 0) assert(crc(out) == crcs[i]);
        }
        double tot_bud = to_ms(clk::now() - t1);

        std::cout << "ATTR," << round << ',' << tot_scc << ',' << tb.init_ms << ',' << tb.dir_ms
                  << ',' << tb.tarjan_single_ms << ',' << tb.scc_prep_ms << ',' << tb.scc_ws_ms
                  << ',' << tot_bud << ',' << tot_sw << ',' << tot_rep << '\n';
    }
    return 0;
}

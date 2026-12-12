// Exact Round-by-Round Depth-1 Bulk-Write Pareto Frontier Probe:
// At t = 0 (no Open thin-run assumption!) and t in {1, 4, 16}, measures after each round r = 0..5:
//   - M_r = total boundary actions (slots in Q_r = origin mass + external ports)
//   - |G_r| = number of distinct wires/transfers (flat descriptors)
//   - D_r = sum_{e in G_r} |w(e)| (flat depth-1 donor dictionary bytes, unshared across wires)
//   - D_r_dedup = deduplicated by rule id
//   - D_r_w1 = flat bytes on width-1 (once-used!) wires vs D_r_reused (width >= 2)
//   - E_r_w1 = total output bytes on width-1 wires vs width >= 2 wires
//   - inline8_act / inline16_act = actions whose word length <= 8 or <= 16 (zero donor read!)
//   - Verification: sum_{e} w(e) * |w(e)| == n_cycle and exact byte-for-byte decode by stopping at round r!
//
// Compile: g++ -std=c++20 -O3 pareto_rounds.cpp -o pareto_rounds
#include "../../foundations/two-stacks/stacks.hpp"

using namespace std;
using namespace stacks;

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

// Verify that stopping at Graph g (plus already-emitted `output` reports) reproduces the exact
// block bytes at depth 1 (every active wire/report emits a single flat byte slice!).
static void verify_depth1_stop(const Graph &g, const vector<Report> &output, const Book &book,
                               const vector<int> &terminal, int mark, const Block &b) {
    // Vertices are: external ports 0..m-1, and internal vertices v in 0..g.V-1.
    // Assign each slot of each internal vertex a flat boundary id after m!
    int m = (int)terminal.size();
    vector<int> v_off(g.V + 1, 0);
    // Compute width of each internal vertex from g.X (outgoing)
    for (int id : g.X) {
        const auto &e = g.a[id];
        v_off[e.u + 1] += e.w;
    }
    int total_int = 0;
    for (int v = 0; v < g.V; v++) {
        int w = v_off[v + 1];
        v_off[v] = m + total_int;
        total_int += w;
    }
    int total_slots = m + total_int;
    // Map each slot (in Y-port / internal-vertex-slot space) to (next_slot, rule_id)!
    // External outputs (~e.v) map to terminal[x] (entering the external input y = terminal[x]).
    // Wait: in decode.cpp, step[y] = {x, id} where y = terminal[j], next j = x.
    // Here, an internal vertex v identifies incoming slot (v, s) with outgoing slot (v, s)!
    // External input y = ~e.u starts at slot y in [0, m).
    // External output x = ~e.v ends at external output x -> immediately maps via terminal[x] to
    // external input slot terminal[x] in [0, m)!
    vector<pair<int, int>> next_step(total_slots, {-1, 0});

    // 1. Already-emitted external-to-external reports
    for (auto [y, x, w, label] : output) {
        for (int i = 0; i < w; i++) {
            assert(next_step[y + i].second == 0);
            next_step[y + i] = {terminal[x + i], label};
        }
    }

    // 2. Active wires in g: compute source offset in X-order (for internal u) and dest offset in Y-order (for internal v)
    vector<int> u_pos(g.V, 0), v_pos(g.V, 0);
    vector<int> src_slot(g.a.size(), -1), dst_slot(g.a.size(), -1);
    for (int id : g.X) {
        const auto &e = g.a[id];
        src_slot[id] = v_off[e.u] + u_pos[e.u];
        u_pos[e.u] += e.w;
    }
    for (int id : g.Y) {
        const auto &e = g.a[id];
        dst_slot[id] = v_off[e.v] + v_pos[e.v];
        v_pos[e.v] += e.w;
    }
    for (int id = 0; id < (int)g.a.size(); id++) {
        const auto &e = g.a[id];
        int s0 = (e.u < 0) ? (~e.u) : src_slot[id];
        int d0 = (e.v < 0) ? -1 : dst_slot[id];
        for (int i = 0; i < e.w; i++) {
            int dst = (e.v < 0) ? terminal[(~e.v) + i] : (d0 + i);
            assert(next_step[s0 + i].second == 0);
            next_step[s0 + i] = {dst, e.label};
        }
    }

    // Walk from terminal[mark]!
    vector<Byte> s(b.n);
    int cur = terminal[mark], k = 0;
    do {
        auto [nxt, id] = next_step[cur];
        assert(id > 0 && nxt >= 0);
        int len = book.length(id);
        assert(k + len <= b.n);
        book.spell(id, s.data() + k);
        k += len;
        cur = nxt;
    } while (cur != terminal[mark]);
    assert(k > 0);
    for (int i = k; i < b.n; i++) s[i] = s[i - k];
    reverse(s.begin(), s.end());
    assert(s == oracle(b.last(), b.p));
}

struct SnapStats {
    long long wires = 0;
    long long reports = 0;
    long long vertices = 0;
    long long total_actions = 0;   // total active boundary slots = m + origin_mass
    long long w1_actions = 0;      // slots on width-1 wires/reports
    long long w2_actions = 0;      // slots on width>=2 wires/reports
    long long inline8_actions = 0; // slots whose word length <= 8
    long long inline16_actions = 0;// slots whose word length <= 16
    long long flat_dict_raw = 0;   // sum |w(e)| over all active wires + reports
    long long flat_dict_dedup = 0; // deduplicated by rule id
    long long flat_dict_w1 = 0;    // sum |w(e)| on width-1 wires/reports (2x traffic if buffered!)
    long long flat_dict_w2 = 0;    // sum |w(e)| on width>=2 wires/reports (genuinely reused!)
    long long emitted_w1 = 0;      // total output bytes on width-1 wires/reports
    long long emitted_w2 = 0;      // total output bytes on width>=2 wires/reports
    long long emitted_inline8 = 0; // total output bytes on len<=8 actions
    long long emitted_inline16 = 0;
    long long max_word_len = 0;
};

static SnapStats measure_snapshot(const Graph &g, const vector<Report> &output, const Book &book,
                                  int m, int n) {
    SnapStats st;
    st.wires = (long long)g.a.size();
    st.reports = (long long)output.size();
    st.vertices = g.V;
    unordered_set<int> seen_ids;
    long long check_n = 0;
    long long check_m_int = 0;

    auto acct = [&](int w, int label, bool is_ext_out) {
        if (label == 0) return; // external output wire in initial graph (only occurs at round 0 before any step)
        int len = book.length(label);
        st.total_actions += w;
        if (w == 1) {
            st.w1_actions += w;
            st.flat_dict_w1 += len;
            st.emitted_w1 += 1LL * w * len;
        } else {
            st.w2_actions += w;
            st.flat_dict_w2 += len;
            st.emitted_w2 += 1LL * w * len;
        }
        if (len <= 8) {
            st.inline8_actions += w;
            st.emitted_inline8 += 1LL * w * len;
        }
        if (len <= 16) {
            st.inline16_actions += w;
            st.emitted_inline16 += 1LL * w * len;
        }
        st.flat_dict_raw += len;
        if (seen_ids.insert(label).second)
            st.flat_dict_dedup += len;
        st.max_word_len = max(st.max_word_len, (long long)len);
        check_n += 1LL * w * len;
        (void)is_ext_out;
    };

    for (auto [y, x, w, label] : output) acct(w, label, false);
    for (const auto &e : g.a) {
        if (e.u >= 0) check_m_int += e.w;
        acct(e.w, e.label, e.v < 0);
    }
    assert(check_n == n);
    assert(st.total_actions == m + check_m_int);
    return st;
}

int main(int argc, char **argv) {
    ios::sync_with_stdio(false);
    int t = argc > 1 ? atoi(argv[1]) : 0;
    bool verify_blocks = (argc > 2 && string(argv[2]) == "--verify");

    cout << "block,n,t,round,wires,reports,vertices,actions,w1_act,w2_act,inl8_act,inl16_act,"
            "dict_raw,dict_dedup,dict_w1,dict_w2,emit_w1,emit_w2,emit_inl8,emit_inl16,max_wlen\n";

    Block b;
    int verified_cnt = 0;
    while (b.read(cin)) {
        if (b.n <= 500000) continue; // focus on the 233 large blocks
        Source u(b, t);
        int m = (int)u.terminal.size();
        Graph g = move(u.g);
        Book book;
        vector<Report> output;
        Stats s;
        int r = 0;
        while (true) {
            if (r > 0) {
                auto st = measure_snapshot(g, output, book, m, b.n);
                if (verify_blocks && verified_cnt < 10) {
                    verify_depth1_stop(g, output, book, u.terminal, u.mark, b);
                }
                cout << b.id << ',' << b.n << ',' << t << ',' << r << ','
                     << st.wires << ',' << st.reports << ',' << st.vertices << ','
                     << st.total_actions << ',' << st.w1_actions << ',' << st.w2_actions << ','
                     << st.inline8_actions << ',' << st.inline16_actions << ','
                     << st.flat_dict_raw << ',' << st.flat_dict_dedup << ','
                     << st.flat_dict_w1 << ',' << st.flat_dict_w2 << ','
                     << st.emitted_w1 << ',' << st.emitted_w2 << ','
                     << st.emitted_inline8 << ',' << st.emitted_inline16 << ','
                     << st.max_word_len << '\n';
            }
            if (!g.V) break;
            Round rd(g, book, s, output);
            g = rd.next();
            r++;
        }
        verified_cnt++;
    }
    return 0;
}

// Width-kappa Flat Horizon (\partial I_kappa) + Level-0 Heavy-Tape Atlas
// Derived strictly backward from depth-1 bulk writes, bounded boundary actions,
// and Theorem 2b (never materialize once-used width-1 words into a donor buffer!).
//
// No Open thin-run assumption (t = 0): purely geometric width threshold kappa in {2, 3, 4, 8, 16}.
// Every wire/state with geometric width >= kappa lies in the downward-closed reused ideal I_kappa.
// Every state strictly above \partial I_kappa has width < kappa (for kappa = 2: width == 1,
// visited at most ONCE in the entire block -> a pure tree, zero repeated traversal!).
// Every leaf on \partial I_kappa has width >= kappa -> genuinely reused >= kappa times ->
// materialized ONCE in flat_buf (or emitted directly from Level-0 tape_F/tape_B if Level-0!)
// and copied to output via ONE contiguous depth-1 memcpy!
//
// Compile: g++ -std=c++20 -O3 flat_horizon.cpp -o flat_horizon
#include "flat_tape.hpp"

using namespace std;
using namespace stacks;
using namespace flat_tape;

struct Source0 {
    Graph g;
    int mark = -1;
    explicit Source0(const Block &b) {
        array<vector<int>, 256> list;
        g.V = 1;
        int x = 0;
        auto add = [&](int a, int w, bool cut) {
            if (!w) return;
            if (cut) {
                mark = 0;
                list[a].push_back(-1);
                g.X.push_back(g.add(0, ~0, w, 0));
            } else {
                int id = g.add(0, 0, w, a + 1);
                list[a].push_back(id);
                g.X.push_back(id);
            }
            x += w;
        };
        for (auto [a, w] : b.runs) {
            if (x <= b.p && b.p < x + w) {
                int l = b.p - x;
                add(a, l, false);
                add(a, 1, true);
                add(a, w - 1 - l, false);
            } else {
                add(a, w, false);
            }
        }
        assert(x == b.n && mark == 0);
        for (int c = 0; c < 256; c++) {
            for (int j : list[c]) {
                if (j >= 0) g.Y.push_back(j);
                else g.Y.push_back(g.add(~0, 0, 1, c + 1));
            }
        }
        assert(g.verify() == b.n);
    }
};

// Solver that records the geometric width `state_w[s]` of every state `s` in `book.a`!
struct WidthSolver {
    Book book;
    vector<Report> output;
    Stats s;
    vector<int> state_w; // aligned with book.a!
    explicit WidthSolver(Graph g) {
        int W = g.verify(), last = 2 * int(g.a.size());
        while (g.V) {
            int before_a = (int)book.a.size();
            vector<int> cur_w(g.a.size());
            for (int i = 0; i < (int)g.a.size(); i++) cur_w[i] = g.a[i].w;
            Round r(g, book, s, output);
            assert(r.bad <= last);
            last = r.bad;
            g = r.next();
            if ((int)book.a.size() > before_a) {
                assert((int)book.a.size() == before_a + (int)cur_w.size());
                state_w.insert(state_w.end(), cur_w.begin(), cur_w.end());
            }
            assert(2 * r.T <= W);
            W = r.T;
        }
        assert(state_w.size() == book.a.size());
    }
};

struct HorizonStats {
    long long n = 0;
    long long flat_buf_bytes = 0;       // unique materialized bytes on \partial I_kappa (len > 1)
    long long flat_buf_distinct = 0;    // distinct horizon rules materialized
    long long flat_buf_emitted = 0;     // total output bytes emitted via horizon bulk memcpy!
    long long horizon_copies = 0;       // total bulk memcpy calls from flat_buf
    long long lit_bytes = 0;            // total 1-byte literal emissions (width < kappa)
    long long tree_rule_visits = 0;     // total rule visits strictly above \partial I_kappa
    long long tree_state_steps = 0;     // total path state steps strictly above \partial I_kappa
    long long build_copies = 0;         // bottom-up memcpy/literal steps to materialize flat_buf
    long long horizon_ge8_copies = 0;   // bulk copies of length >= 8
    long long horizon_ge8_bytes = 0;
    long long horizon_ge16_copies = 0;  // bulk copies of length >= 16
    long long horizon_ge16_bytes = 0;
    long long tape0_direct_bytes = 0;   // bytes emitted by L0 rules on \partial I_kappa (if using tape_F/tape_B instead of flat_buf)
    long long flat_buf_hi_only = 0;     // flat_buf bytes excluding L0 rules
};

// Materialize and execute the Width-kappa Flat Horizon!
// For any state s encountered along a path of an expanded rule:
//   - If word <= 256: emit 1 literal byte directly to out.
//   - Else if state_w[s] >= kappa: it is on the Flat Horizon \partial I_kappa!
//       Materialize rule `word` ONCE into flat_buf (reusing any already-materialized sub-rules
//       bottom-up via memoization!), then emit ONE flat memcpy(out, flat_buf + off, len)!
//   - Else (state_w[s] < kappa): expand rule `word` directly into `out` (zero dictionary buffering!).
struct HorizonRunner {
    const WidthSolver &sol;
    int kappa;
    int l0_rule_end;
    vector<Byte> flat_buf;
    // rule_id -> (offset in flat_buf, length), -1 if not yet materialized
    vector<int> mat_off;
    vector<int> mat_len;

    HorizonRunner(const WidthSolver &ws, int k) : sol(ws), kappa(k) {
        l0_rule_end = ws.book.stages.empty() ? 257 : ws.book.stages[0].last;
        mat_off.assign(ws.book.r.size(), -1);
        mat_len.assign(ws.book.r.size(), 0);
    }

    // Materialize a horizon rule `id` into `flat_buf` (memoized so nested horizon rules copy
    // from already-materialized slices in flat_buf rather than re-expanding!).
    int ensure_materialized(int id, HorizonStats &st) {
        if (mat_off[id] >= 0) return mat_off[id];
        int len = sol.book.length(id);
        // First ensure any sub-horizon children are materialized BEFORE resizing flat_buf
        // (to avoid pointer invalidation, we build into a local or reserve / index).
        // Even simpler: compute bytes directly into a temporary buffer, then append to flat_buf!
        // Wait: to count true bottom-up build_copies accurately, recursively materialize children
        // with width >= kappa first? Actually, inside a horizon rule (width >= kappa), EVERY child
        // state also has width >= kappa! So we can materialize child rules of length > 1 if they
        // are shared, OR spell directly! Wait: if we spell directly without memoizing internal
        // sub-rules, build_copies counts exact literal/sub-copy work; if we ONLY memoize rules
        // actually on \partial I_kappa, we don't bloat flat_buf with unused internal rules!
        vector<Byte> tmp(len);
        materialize_into(id, tmp.data(), st);
        int off = (int)flat_buf.size();
        flat_buf.insert(flat_buf.end(), tmp.begin(), tmp.end());
        mat_off[id] = off;
        mat_len[id] = len;
        st.flat_buf_distinct++;
        st.flat_buf_bytes += len;
        if (id >= l0_rule_end) st.flat_buf_hi_only += len;
        return off;
    }

    void materialize_into(int id, Byte *dst, HorizonStats &st) {
        if (id <= 256) {
            *dst = (Byte)(id - 1);
            st.build_copies++;
            return;
        }
        if (mat_off[id] >= 0) {
            memcpy(dst, flat_buf.data() + mat_off[id], mat_len[id]);
            st.build_copies++;
            return;
        }
        const auto &r = sol.book.r[id];
        int x = 0, y = r.down.len + r.up.len;
        int cur = r.down.start;
        for (int i = 0; i < r.down.count; i++) {
            const auto &z = sol.book.a[cur];
            int wlen = sol.book.length(z.word);
            materialize_into(z.word, dst + x, st);
            x += wlen;
            cur = z.next;
        }
        cur = r.up.start;
        for (int i = 0; i < r.up.count; i++) {
            const auto &z = sol.book.a[cur];
            int wlen = sol.book.length(z.word);
            y -= wlen;
            materialize_into(z.word, dst + y, st);
            cur = z.prev;
        }
        assert(x == r.down.len && x == y);
    }

    void emit_root(int id, Byte *out, HorizonStats &st) {
        if (id <= 256) {
            *out = (Byte)(id - 1);
            st.lit_bytes++;
            return;
        }
        st.tree_rule_visits++;
        const auto &r = sol.book.r[id];
        int x = 0, y = r.down.len + r.up.len;
        auto handle_state = [&](int s_idx, Byte *target) {
            st.tree_state_steps++;
            int word = sol.book.a[s_idx].word;
            int wlen = sol.book.length(word);
            if (word <= 256) {
                *target = (Byte)(word - 1);
                st.lit_bytes++;
            } else if (sol.state_w[s_idx] >= kappa) {
                // HIT THE WIDTH-KAPPA FLAT HORIZON!
                int off = ensure_materialized(word, st);
                memcpy(target, flat_buf.data() + off, wlen);
                st.horizon_copies++;
                st.flat_buf_emitted += wlen;
                if (wlen >= 8) { st.horizon_ge8_copies++; st.horizon_ge8_bytes += wlen; }
                if (wlen >= 16) { st.horizon_ge16_copies++; st.horizon_ge16_bytes += wlen; }
                if (word < l0_rule_end) st.tape0_direct_bytes += wlen;
            } else {
                // Narrow (width < kappa): recurse directly to output, ZERO donor buffering!
                emit_root(word, target, st);
            }
            return wlen;
        };
        int cur = r.down.start;
        for (int i = 0; i < r.down.count; i++) {
            x += handle_state(cur, out + x);
            cur = sol.book.a[cur].next;
        }
        cur = r.up.start;
        for (int i = 0; i < r.up.count; i++) {
            int wlen = sol.book.length(sol.book.a[cur].word);
            y -= wlen;
            handle_state(cur, out + y);
            cur = sol.book.a[cur].prev;
        }
        assert(x == r.down.len && x == y);
    }
};

int main(int argc, char **argv) {
    ios::sync_with_stdio(false);
    int kappa = argc > 1 ? atoi(argv[1]) : 2;
    bool write_plain = (argc > 2 && string(argv[2]) == "--out");

    cerr << "block,n,kappa,flat_buf_B,flat_buf_hi_B,distinct_horiz,horiz_copies,horiz_emit_B,"
            "lit_B,tree_rules,tree_steps,build_copies,ge8_copies,ge8_B,ge16_copies,ge16_B,l0_horiz_B\n";

    Block b;
    while (b.read(cin)) {
        Source0 u(b);
        WidthSolver sol(move(u.g));
        assert(sol.output.size() == 1);
        int root_id = sol.output[0].label;
        int k = sol.book.length(root_id);

        HorizonRunner hr(sol, kappa);
        HorizonStats st;
        st.n = b.n;
        vector<Byte> s(b.n);
        hr.emit_root(root_id, s.data(), st);
        for (int i = k; i < b.n; i++) s[i] = s[i - k];
        reverse(s.begin(), s.end());

        if (write_plain) {
            auto plain = finish(s);
            cout.write((const char *)plain.data(), plain.size());
        } else if (b.n <= 500000) {
            // Verify every small block directly against dense oracle
            assert(s == oracle(b.last(), b.p));
        }

        cerr << b.id << ',' << b.n << ',' << kappa << ','
             << st.flat_buf_bytes << ',' << st.flat_buf_hi_only << ',' << st.flat_buf_distinct << ','
             << st.horizon_copies << ',' << st.flat_buf_emitted << ','
             << st.lit_bytes << ',' << st.tree_rule_visits << ',' << st.tree_state_steps << ','
             << st.build_copies << ',' << st.horizon_ge8_copies << ',' << st.horizon_ge8_bytes << ','
             << st.horizon_ge16_copies << ',' << st.horizon_ge16_bytes << ',' << st.tape0_direct_bytes << '\n';
    }
    return 0;
}

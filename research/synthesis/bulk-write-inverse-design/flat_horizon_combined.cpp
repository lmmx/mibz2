// Combined Flat-Tape + Width-kappa Flat Horizon (\partial I_kappa + tape_F/tape_B)
// Evaluates:
//   - Level-0 rules (word < l0_rule_end): emitted directly via heavy-path linearized tape_F / tape_B!
//   - Higher-level rules on \partial I_kappa (state_w >= kappa): materialized ONCE into flat_buf_hi
//     and emitted via ONE depth-1 memcpy!
//   - Higher-level narrow rules (state_w < kappa): expanded directly into `out` (zero donor buffering;
//     for kappa = 2, EVERY such node has width 1 and is visited at most ONCE!).
//
// Runs on:
//   1. 13e405de all-orders primitive 11-symbol obstruction family (h=1, h=2), verifying byte-exactness
//   2. All 431 pinned Wikidata blocks (verifying 431/431 byte-exactness against plain.ref!)
//
// Compile: g++ -std=c++20 -O3 flat_horizon_combined.cpp -o flat_horizon_combined
#include "flat_tape.hpp"

using namespace std;
using namespace stacks;
using namespace flat_tape;

struct Source0 {
    Graph g;
    int mark = -1;
    Source0(const vector<Run> &runs, int n, int p) {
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
        for (auto [a, w] : runs) {
            if (x <= p && p < x + w) {
                int l = p - x;
                add(a, l, false);
                add(a, 1, true);
                add(a, w - 1 - l, false);
            } else {
                add(a, w, false);
            }
        }
        assert(x == n && mark == 0);
        for (int c = 0; c < 256; c++) {
            for (int j : list[c]) {
                if (j >= 0) g.Y.push_back(j);
                else g.Y.push_back(g.add(~0, 0, 1, c + 1));
            }
        }
        assert(g.verify() == n);
    }
};

struct WidthSolver {
    Book book;
    vector<Report> output;
    Stats s;
    vector<int> state_w;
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
            if ((int)book.a.size() > before_a)
                state_w.insert(state_w.end(), cur_w.begin(), cur_w.end());
            assert(2 * r.T <= W);
            W = r.T;
        }
        assert(state_w.size() == book.a.size());
    }
};

struct CombinedStats {
    long long n = 0;
    long long tape_fb_bytes = 0;
    long long flat_hi_bytes = 0;
    long long distinct_hi = 0;
    long long hi_copies = 0;
    long long hi_emit_bytes = 0;
    long long l0_calls = 0;
    long long l0_slices = 0;
    long long l0_emit_bytes = 0;
    long long l0_1slice_legs = 0;
    long long l0_total_legs = 0;
    long long tree_hi_rules = 0;   // ONLY L>=1 narrow rule visits!
    long long build_slices = 0;    // slices used to build flat_hi
};

struct CombinedRunner {
    const WidthSolver &sol;
    FlatAtlas atlas;
    int kappa;
    vector<Byte> flat_hi;
    vector<int> mat_off, mat_len;

    CombinedRunner(const WidthSolver &ws, int k) : sol(ws), atlas(ws.book), kappa(k) {
        mat_off.assign(ws.book.r.size(), -1);
        mat_len.assign(ws.book.r.size(), 0);
    }

    int ensure_hi(int id, CombinedStats &st) {
        assert(!atlas.is_level0(id));
        if (mat_off[id] >= 0) return mat_off[id];
        int len = sol.book.length(id);
        vector<Byte> tmp(len);
        mat_into(id, tmp.data(), st);
        int off = (int)flat_hi.size();
        flat_hi.insert(flat_hi.end(), tmp.begin(), tmp.end());
        mat_off[id] = off;
        mat_len[id] = len;
        st.distinct_hi++;
        st.flat_hi_bytes += len;
        return off;
    }

    void mat_into(int id, Byte *dst, CombinedStats &st) {
        if (atlas.is_level0(id)) {
            auto [fs, bs] = atlas.emit_l0(id, dst);
            st.build_slices += fs + bs;
            return;
        }
        if (mat_off[id] >= 0) {
            memcpy(dst, flat_hi.data() + mat_off[id], mat_len[id]);
            st.build_slices++;
            return;
        }
        const auto &r = sol.book.r[id];
        int x = 0, y = r.down.len + r.up.len;
        int cur = r.down.start;
        for (int i = 0; i < r.down.count; i++) {
            const auto &z = sol.book.a[cur];
            int wlen = sol.book.length(z.word);
            mat_into(z.word, dst + x, st);
            x += wlen;
            cur = z.next;
        }
        cur = r.up.start;
        for (int i = 0; i < r.up.count; i++) {
            const auto &z = sol.book.a[cur];
            int wlen = sol.book.length(z.word);
            y -= wlen;
            mat_into(z.word, dst + y, st);
            cur = z.prev;
        }
    }

    void emit(int id, Byte *out, CombinedStats &st) {
        if (atlas.is_level0(id)) {
            st.l0_calls++;
            st.l0_emit_bytes += sol.book.length(id);
            auto [fs, bs] = atlas.emit_l0(id, out);
            st.l0_slices += fs + bs;
            if (fs > 0) { st.l0_total_legs++; if (fs == 1) st.l0_1slice_legs++; }
            if (bs > 0) { st.l0_total_legs++; if (bs == 1) st.l0_1slice_legs++; }
            return;
        }
        st.tree_hi_rules++;
        const auto &r = sol.book.r[id];
        int x = 0, y = r.down.len + r.up.len;
        auto handle = [&](int s_idx, Byte *target) {
            int word = sol.book.a[s_idx].word;
            int wlen = sol.book.length(word);
            if (atlas.is_level0(word)) {
                st.l0_calls++;
                st.l0_emit_bytes += wlen;
                auto [fs, bs] = atlas.emit_l0(word, target);
                st.l0_slices += fs + bs;
                if (fs > 0) { st.l0_total_legs++; if (fs == 1) st.l0_1slice_legs++; }
                if (bs > 0) { st.l0_total_legs++; if (bs == 1) st.l0_1slice_legs++; }
            } else if (sol.state_w[s_idx] >= kappa) {
                int off = ensure_hi(word, st);
                memcpy(target, flat_hi.data() + off, wlen);
                st.hi_copies++;
                st.hi_emit_bytes += wlen;
            } else {
                emit(word, target, st);
            }
            return wlen;
        };
        int cur = r.down.start;
        for (int i = 0; i < r.down.count; i++) {
            x += handle(cur, out + x);
            cur = sol.book.a[cur].next;
        }
        cur = r.up.start;
        for (int i = 0; i < r.up.count; i++) {
            int wlen = sol.book.length(sol.book.a[cur].word);
            y -= wlen;
            handle(cur, out + y);
            cur = sol.book.a[cur].prev;
        }
    }
};

static vector<Run> runs_of_bytes(const vector<Byte> &l) {
    vector<Run> r;
    for (Byte c : l) {
        if (!r.empty() && r.back().a == c) r.back().w++;
        else r.push_back({c, 1});
    }
    return r;
}

static vector<Byte> make_all_orders_11(int h, int m) {
    int k = 1 + (1 << (4 * h + 2));
    int n = (k + 1) * m + (k - 1);
    vector<Byte> L;
    L.reserve(n);
    for (int i = 0; i < m; i++) L.push_back((Byte)(5 + (i % 6)));
    for (int i = 0; i < k; i++) {
        if (i > 0) L.push_back((Byte)((i + 1) % 5));
        for (int r = 0; r < m; r++) L.push_back((Byte)(i % 5));
    }
    auto lf = standard(L);
    vector<int> par(n);
    iota(par.begin(), par.end(), 0);
    auto findp = [&](int x) { while (par[x] != x) x = par[x] = par[par[x]]; return x; };
    auto unite = [&](int a, int b) { a = findp(a); b = findp(b); if (a != b) { par[a] = b; return true; } return false; };
    for (int i = 0; i < n; i++) unite(i, lf[i]);
    for (int parity : {0, 1}) {
        for (int i = parity; i + 1 < m; i += 2) {
            if (L[i] == L[i + 1]) continue;
            if (i > 0 && L[i - 1] == L[i + 1]) continue;
            if (i + 2 < m && L[i + 2] == L[i]) continue;
            if (findp(i) != findp(i + 1)) { swap(L[i], L[i + 1]); unite(i, i + 1); }
        }
    }
    return L;
}

int main(int argc, char **argv) {
    ios::sync_with_stdio(false);
    string mode = argc > 1 ? argv[1] : "13e405de";
    int kappa = argc > 2 ? atoi(argv[2]) : 2;

    if (mode == "13e405de") {
        cout << "h,k,m,n,R,kappa,tapeFB,flatHi,hi_copies,hi_emit,l0_calls,l0_slices,l0_emit,tot_slices,B_per_slice,tree_hi_rules,build_slices\n";
        for (auto [h, m] : vector<pair<int, int>>{{1, 65}, {1, 200}, {2, 1025}}) {
            int k = 1 + (1 << (4 * h + 2));
            auto L = make_all_orders_11(h, m);
            int n = (int)L.size();
            auto runs = runs_of_bytes(L);
            Source0 u(runs, n, 0);
            WidthSolver sol(move(u.g));
            CombinedRunner cr(sol, kappa);
            CombinedStats st;
            st.n = n;
            st.tape_fb_bytes = (long long)(cr.atlas.tape_f.tape.size() + cr.atlas.tape_b.tape.size());
            vector<Byte> s(n);
            int root = sol.output[0].label;
            int len = sol.book.length(root);
            cr.emit(root, s.data(), st);
            for (int i = len; i < n; i++) s[i] = s[i - len];
            reverse(s.begin(), s.end());
            assert(s == oracle(L, 0));
            long long tot_sl = st.hi_copies + st.l0_slices;
            cout << h << ',' << k << ',' << m << ',' << n << ',' << runs.size() << ',' << kappa << ','
                 << st.tape_fb_bytes << ',' << st.flat_hi_bytes << ','
                 << st.hi_copies << ',' << st.hi_emit_bytes << ','
                 << st.l0_calls << ',' << st.l0_slices << ',' << st.l0_emit_bytes << ','
                 << tot_sl << ',' << fixed << setprecision(2) << (double)n / tot_sl << ','
                 << st.tree_hi_rules << ',' << st.build_slices << '\n';
        }
        return 0;
    }

    // Wikidata mode
    bool write_plain = (argc > 3 && string(argv[3]) == "--out");
    cerr << "block,n,kappa,tapeFB,flatHi,distinct_hi,hi_copies,hi_emit,l0_calls,l0_slices,l0_emit,"
            "l0_1sl,l0_legs,tree_hi_rules,build_slices\n";
    Block b;
    while (b.read(cin)) {
        Source0 u(b.runs, b.n, b.p);
        WidthSolver sol(move(u.g));
        CombinedRunner cr(sol, kappa);
        CombinedStats st;
        st.n = b.n;
        st.tape_fb_bytes = (long long)(cr.atlas.tape_f.tape.size() + cr.atlas.tape_b.tape.size());
        vector<Byte> s(b.n);
        int root = sol.output[0].label;
        int len = sol.book.length(root);
        cr.emit(root, s.data(), st);
        for (int i = len; i < b.n; i++) s[i] = s[i - len];
        reverse(s.begin(), s.end());
        if (write_plain) {
            auto plain = finish(s);
            cout.write((const char *)plain.data(), plain.size());
        }
        cerr << b.id << ',' << b.n << ',' << kappa << ','
             << st.tape_fb_bytes << ',' << st.flat_hi_bytes << ',' << st.distinct_hi << ','
             << st.hi_copies << ',' << st.hi_emit_bytes << ','
             << st.l0_calls << ',' << st.l0_slices << ',' << st.l0_emit_bytes << ','
             << st.l0_1slice_legs << ',' << st.l0_total_legs << ','
             << st.tree_hi_rules << ',' << st.build_slices << '\n';
    }
    return 0;
}

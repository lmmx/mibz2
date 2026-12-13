// Bucket-Threaded Direct-From-MTF Two-Stacks Round 0 (Construction A).
// Investigation: grothendieckian-synthesis--evolving-inverse-run-formation
//
// Streams directly from raw MTF/RLE2 entropy symbols (`b.entropy`) WITHOUT materializing:
//   - Block::runs / records (CAP=127) buffer
//   - array<vector<int>, 256> list (256 dynamic bucket vectors)
//   - g.X index array (X-order is literally implicit wire indices 0..nx-1!)
//   - g.Y flat concatenated array (Y-order is walked directly via next_y[k] from y_head[0..255]!)
//
// At EOB, runs Round 0's two-pointer overlay directly on implicit X=[0..nx) and threaded
// Y=walk(y_head[0..255], next_y) to construct the exact Round-0 F/B partial functions of
// `two-stacks` (326bdb12), then completes Rounds 1..L via `stacks::Solver` and `Reader<8>`.
//
// Verifies byte-for-byte identity against dense LF oracle and bzip2 -dc, AND exact
// contact/leg/rule/report count identity against unmodified `two-stacks/decode.cpp`.

#include "../../foundations/two-stacks/stack_read.hpp"

using namespace stacks;

struct RawBlockHeader {
    int id = -1, p = 0;
    uint32_t crc = 0, eob = 0;
    array<Byte, 256> alphabet;
    vector<uint16_t> entropy;
    bool read(istream &in) {
        uint32_t h[4];
        in.read((char *)h, 16);
        if (!in.gcount()) return false;
        assert(in && h[2] >= 2 && h[2] <= 257 && h[3] <= 900100);
        id++;
        crc = h[0];
        p = int(h[1]);
        eob = h[2];
        in.read((char *)alphabet.data(), 256);
        entropy.resize(h[3]);
        in.read((char *)entropy.data(), entropy.size() * 2);
        assert(in && entropy.back() == eob);
        return true;
    }
};

// Sentinel for empty linked bucket chains (distinct from negative encoded IDs ~0, ~1, ...)
static constexpr int EMPTY = numeric_limits<int>::min();

struct DirectTwoStack {
    Book book;
    vector<Report> output;
    Stats s;
    vector<int> terminal;
    int mark = -1;
    int n = 0;
    long long mtf_runs = 0;
    long long round0_wires = 0;
    long long round0_contacts = 0;

    DirectTwoStack(const RawBlockHeader &bh, int t) {
        // Phase 1: Single streaming MTF/RLE2 pass directly into bucket-threaded wires!
        // X-wires (0..nx-1) live in `x_wires` (implicit g.X = 0..nx-1!).
        // External input wires (0..nin-1) live in `in_wires`.
        // Y-order per bucket `c` is threaded through `x_next_y` / `in_next_y` with head/tail sentinels.
        vector<Wire> x_wires;
        vector<int> x_next_y;
        vector<Wire> in_wires;
        vector<int> in_next_y;
        array<int, 256> y_head, y_tail;
        y_head.fill(EMPTY);
        y_tail.fill(EMPTY);

        struct ThinSpan { int x_off, w, next; };
        vector<ThinSpan> thin_spans;
        array<int, 256> thin_head, thin_tail, thin_cnt;
        thin_head.fill(-1);
        thin_tail.fill(-1);
        thin_cnt.fill(0);
        int m_ext = 0;

        auto append_y = [&](int c, int enc_id) {
            if (y_tail[c] == EMPTY) {
                y_head[c] = enc_id;
            } else {
                int prev = y_tail[c];
                if (prev >= 0) x_next_y[prev] = enc_id;
                else in_next_y[~prev] = enc_id;
            }
            y_tail[c] = enc_id;
        };

        auto emit_piece = [&](int c, int w, bool cut) {
            if (!w) return;
            if (cut) {
                int off = m_ext;
                if (n <= bh.p && bh.p < n + w) mark = off + (bh.p - n);
                m_ext += w;
                // X-side: merge adjacent external output ports
                if (!x_wires.empty() && x_wires.back().v < 0) {
                    x_wires.back().w += w;
                } else {
                    x_wires.push_back({0, ~off, w, 0});
                    x_next_y.push_back(EMPTY);
                }
                // Thin span list per bucket for exact terminal rank mapping at EOB
                int sp_id = int(thin_spans.size());
                thin_spans.push_back({off, w, -1});
                if (thin_tail[c] < 0) thin_head[c] = sp_id;
                else thin_spans[thin_tail[c]].next = sp_id;
                thin_tail[c] = sp_id;
                int local_y = thin_cnt[c];
                thin_cnt[c] += w;
                // Y-side: merge adjacent external input ports of the same letter `c`!
                if (y_tail[c] != EMPTY && y_tail[c] < 0) {
                    in_wires[~y_tail[c]].w += w;
                } else {
                    int in_id = int(in_wires.size());
                    // Store `local_y` temporarily in `.u` (shifted by thin_base[c] at EOB!)
                    in_wires.push_back({local_y, 0, w, c + 1});
                    in_next_y.push_back(EMPTY);
                    append_y(c, ~in_id);
                }
            } else {
                int id = int(x_wires.size());
                x_wires.push_back({0, 0, w, c + 1});
                x_next_y.push_back(EMPTY);
                append_y(c, id);
            }
            n += w;
        };

        // Stream directly over raw MTF/RLE2 entropy symbols!
        auto m = bh.alphabet;
        int z = 1, w = 0;
        auto finish_run = [&](int c, int rw) {
            mtf_runs++;
            if (rw > t && n <= bh.p && bh.p < n + rw) {
                int l = bh.p - n;
                emit_piece(c, l, false);
                emit_piece(c, 1, true);
                emit_piece(c, rw - 1 - l, false);
            } else {
                emit_piece(c, rw, rw <= t);
            }
        };
        for (auto v : bh.entropy) {
            if (v < 2) {
                w += (1 + v) * z;
                z *= 2;
                continue;
            }
            if (w) finish_run(m[0], w);
            if (v == bh.eob) break;
            rotate(m.begin(), m.begin() + v - 1, m.begin() + v);
            w = 1;
            z = 1;
        }
        assert(n > 0 && bh.p < n && mark >= 0);

        // === EOB ARRIVES HERE ===
        // Compute 256-entry prefix sum for thin_base[c] (retained Y offsets)
        array<int, 257> thin_base = {};
        for (int c = 0; c < 256; c++) thin_base[c + 1] = thin_base[c] + thin_cnt[c];
        assert(thin_base[256] == m_ext);

        // Build `terminal` (ext_out -> ext_in) by walking the thin_spans per bucket
        terminal.resize(m_ext);
        for (int c = 0; c < 256; c++) {
            int y = thin_base[c];
            for (int sp = thin_head[c]; sp >= 0; sp = thin_spans[sp].next) {
                int xoff = thin_spans[sp].x_off, sw = thin_spans[sp].w;
                for (int i = 0; i < sw; i++) terminal[xoff + i] = y + i;
                y += sw;
            }
        }

        // Assemble unified wire table for Round 0 WITHOUT copying g.X or g.Y!
        // Wires 0..nx-1 = x_wires (implicit X-order!), wires nx..nx+nin-1 = in_wires.
        int nx = int(x_wires.size());
        int nin = int(in_wires.size());
        Graph g0;
        g0.V = 1;
        g0.a = move(x_wires);
        g0.a.reserve(nx + nin);
        for (int i = 0; i < nin; i++) {
            Wire e = in_wires[i];
            int c = e.label - 1;
            int global_y = thin_base[c] + e.u;
            e.u = ~global_y;
            g0.a.push_back(e);
        }
        int nw = int(g0.a.size());
        round0_wires = nw;

        // Round 0: direct streaming two-pointer overlay of implicit X = [0..nx) against
        // threaded Y = walk(y_head[0..255], x_next_y / in_next_y) — ZERO g.X, ZERO g.Y!
        s.levels++;
        s.vertices += 1;
        s.wires += nw;
        vector<Stops> stop(nw);
        Stream f(g0, book, s, stop, false), b(g0, book, s, stop, true);

        int xi = 0;
        int yc = 0;
        while (yc < 256 && y_head[yc] == EMPTY) yc++;
        int y_enc = (yc < 256) ? y_head[yc] : EMPTY;
        int u = 0, v = 0, bad = 0;

        auto advance_y = [&]() {
            int nxt = (y_enc >= 0) ? x_next_y[y_enc] : in_next_y[~y_enc];
            if (nxt != EMPTY) {
                y_enc = nxt;
            } else {
                yc++;
                while (yc < 256 && y_head[yc] == EMPTY) yc++;
                y_enc = (yc < 256) ? y_head[yc] : EMPTY;
            }
        };

        while (xi < nx) {
            assert(y_enc != EMPTY);
            int i = xi;
            int j = (y_enc >= 0) ? y_enc : (nx + (~y_enc));
            auto in_w = g0.a[j], out_w = g0.a[i];
            int rem_in = in_w.w - u, rem_out = out_w.w - v;
            int take = min(rem_in, rem_out);
            if (rem_in <= rem_out) f.add(j, i, take);
            else b.add(i, j, take);
            bad += (rem_in != rem_out);
            s.contacts++;
            round0_contacts++;
            s.mass += take;
            if (rem_in == take) { u = 0; advance_y(); } else u += take;
            if (rem_out == take) { v = 0; xi++; } else v += take;
        }
        assert(u == 0 && v == 0 && y_enc == EMPTY);
        s.bad += bad;

        int q = 0;
        for (int i = 0; i < nw; i++) {
            int fw = f.a[i].w, bw = b.a[i].w;
            int origin = min(fw, bw), meet = g0.a[i].w - max(fw, bw);
            stop[i] = {origin, meet, origin ? q++ : -1};
            s.smass += origin;
            s.meets += (meet > 0);
        }
        s.seeds += q;
        assert(q <= bad);
        f.solve();
        b.solve();

        // Build Round-1 graph `h` directly from Round 0's f/b streams (identical to stacks::Round::next)
        int start = int(book.a.size()), first = int(book.r.size());
        for (int i = 0; i < nw; i++) {
            int fa = f.a[i].to, bc = b.a[i].to;
            book.a.push_back({g0.a[i].label, fa >= 0 ? start + fa : -1, bc >= 0 ? start + bc : -1});
        }
        Graph h;
        h.V = q;
        auto range = [&](Leg &lg, int id) {
            if (lg.lo < 0) lg.lo = id;
            else assert(lg.hi == id);
            lg.hi = id + 1;
        };
        for (int m_id = 0; m_id < nw; m_id++) {
            int i = f.a[m_id].head, j = b.a[m_id].head, p_off = 0, t_off = 0;
            while (i >= 0) {
                assert(j >= 0);
                Leg &l = f.b[i], &r = b.b[j];
                int take = min(l.w - p_off, r.w - t_off), lu = l.born, rv = r.born;
                assert(take > 0);
                int A = g0.a[lu].u < 0 ? g0.a[lu].u - l.x - p_off : stop[lu].id;
                int B = g0.a[rv].v < 0 ? g0.a[rv].v - r.x - t_off : stop[rv].id;
                int len = book.length(g0.a[m_id].label);
                Path down{start + lu, l.steps + int(len > 0), l.len + len}, up{};
                if (r.steps) {
                    bool skip = B >= 0 || !g0.a[rv].label;
                    up = {start + (skip ? b.a[rv].to : rv), r.steps - int(skip),
                          r.len - (skip ? b.weight(rv) : 0)};
                    if (!up.count) up = {};
                }
                int label = book.name(down, up);
                s.transfers++;
                s.both += bool(up.count);
                s.pass += (down.count == 1 && !up.count);
                s.units += (take == 1);
                if (A < 0 && B < 0) {
                    output.push_back({~A, ~B, take, label});
                    s.volume += book.length(label);
                } else {
                    int id = h.add(A, B, take, label);
                    if (A >= 0) range(l, id);
                    if (B >= 0) range(r, id);
                }
                p_off += take;
                t_off += take;
                if (p_off == l.w) { p_off = 0; i = l.bymeet; }
                if (t_off == r.w) { t_off = 0; j = r.bymeet; }
            }
            assert(j < 0);
        }
        book.stages.push_back({start, nw, first, int(book.r.size())});
        f.arrange(h.X);
        b.arrange(h.Y);

        // Complete Rounds 1..L using unmodified stacks::Round!
        while (h.V) {
            Round r(h, book, s, output);
            h = r.next();
        }
        assert(h.a.empty());
    }
};

int main(int argc, char **argv) {
    int t = argc > 1 ? atoi(argv[1]) : 0;
    assert(t >= 0);
    ios::sync_with_stdio(false);
    RawBlockHeader bh;
    cerr << "block,n,mtf_runs,round0_wires,round0_contacts,levels,wires,contacts,legs,rules,reports,writes,calls\n";
    while (bh.read(cin)) {
        DirectTwoStack p(bh, t);
        Reader<8> read(p.book);
        int m = int(p.terminal.size());
        vector<pair<int, int>> step(m);
        for (auto [y, x, w, label] : p.output)
            for (int i = 0; i < w; i++) {
                assert(!step[y + i].second);
                step[y + i] = {x + i, label};
            }
        vector<Byte> s(p.n);
        int j = p.mark, k = 0;
        do {
            auto [x, id] = step.at(p.terminal[j]);
            assert(id && k + p.book.length(id) <= p.n);
            read.visit(id, s.data() + k);
            k += p.book.length(id);
            j = x;
        } while (j != p.mark);
        assert(k > 0);
        reverse(s.begin(), s.begin() + k);
        for (int i = k; i < p.n; i++) s[i] = s[i - k];
        auto plain = finish(s);
        cout.write((const char *)plain.data(), plain.size());
        cerr << bh.id << ',' << p.n << ',' << p.mtf_runs << ',' << p.round0_wires << ','
             << p.round0_contacts << ',' << p.s.levels << ',' << p.s.wires << ',' << p.s.contacts
             << ',' << p.s.legs << ',' << p.book.r.size() - 257 << ',' << p.output.size() << ','
             << read.writes << ',' << read.calls << '\n';
    }
    return 0;
}

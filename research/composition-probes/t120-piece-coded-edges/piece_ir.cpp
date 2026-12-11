// T120 piece-coded edges container screen (LIMIT 16), in the style of header7_ir.cpp.
//
// Arms (same Open retained set, dictionary, 16 anchors, 4-lane walk, LIMIT 16):
//   plain        32-bit Open edge table (header7_ir.cpp's kernel<0>)
//   header7      header7_ir.cpp (G=7, 16-byte groups + 32-bit escapes)
//   piece_sep    4-byte piece records (f-x mod 2^bits, code) out-of-place + 64-row bits/count
//   piece_ip     4-byte piece records compacted in-place into edge[0..P-1] + 64-row bits/count
//   piece_inter  4-byte piece records compacted in-place + interleaved 16B {bits, count}
//   piece_h7     fused single-pass piece x header7 (7 piece records + 1 header per 16 B)
//
// Exact rules (delimiter-claude.md §4, leap/README.md §56):
//   - Bit-31 TAG belongs to the source row.
//   - Every anchor is isolated as a singleton piece (cut before and after).
//   - Displacement stored modulo 2^bits; addition masked with (1<<bits)-1 before adjoining code.
//   - Exact edge reconstruction, exact 16-segment + assembled text, and exact bzip2 RLE1 CRC-32.
#define INBAND_NO_MAIN
#include "inband_ir.cpp"

#ifdef USE_CALLGRIND
#include <valgrind/callgrind.h>
#define CG_START() CALLGRIND_START_INSTRUMENTATION
#define CG_STOP()  CALLGRIND_STOP_INSTRUMENTATION
#else
#define CG_START() ((void)0)
#define CG_STOP()  ((void)0)
#endif

#include <cstdio>
#include <cstring>
#include <immintrin.h>
#include <string>

static std::array<W32, 256> make_bzip2_crc_table() {
    std::array<W32, 256> tab{};
    for (W32 i = 0; i < 256; ++i) {
        W32 c = i << 24;
        for (int b = 0; b < 8; ++b)
            c = (c & 0x80000000u) ? ((c << 1) ^ 0x04C11DB7u) : (c << 1);
        tab[i] = c;
    }
    return tab;
}

static W32 bzip2_rle1_crc(const Byte* text, size_t n, size_t* decoded_len = nullptr) {
    static const auto tab = make_bzip2_crc_table();
    W32 crc = 0xFFFFFFFFu;
    size_t out_n = 0;
    auto push = [&](Byte b) {
        crc = (crc << 8) ^ tab[(crc >> 24) ^ b];
        ++out_n;
    };
    size_t i = 0;
    while (i < n) {
        Byte ch = text[i++];
        push(ch);
        int run = 1;
        while (run < 4 && i < n && text[i] == ch) {
            push(ch);
            ++i;
            ++run;
        }
        if (run == 4) {
            assert(i < n);
            int rep = text[i++];
            for (int r = 0; r < rep; ++r) push(ch);
        }
    }
    if (decoded_len) *decoded_len = out_n;
    return crc ^ 0xFFFFFFFFu;
}

static void verify_output_and_crc(const Graph& g, const Tables& t, const Byte* out,
                                  W32 expected_crc, const char* label,
                                  size_t* decoded_bytes = nullptr) {
    vector<Byte> assembled(g.text.size());
    for (int a = 0; a < A; ++a) {
        int p0 = g.pos[g.anchor[a]];
        int q = int(g.text.size());
        for (int b = 0; b < A; ++b) {
            int r = g.pos[g.anchor[b]];
            if (r > p0 && r < q) q = r;
        }
        int seg_len = q - p0;
        if (std::memcmp(out + t.start_pos[a], g.text.data() + p0, seg_len) != 0)
            throw std::runtime_error(std::string(label) + ": segment text mismatch");
        std::memcpy(assembled.data() + p0, out + t.start_pos[a], seg_len);
    }
    if (std::memcmp(assembled.data(), g.text.data(), g.text.size()) != 0)
        throw std::runtime_error(std::string(label) + ": assembled text mismatch");
    size_t dlen = 0;
    W32 crc = bzip2_rle1_crc(assembled.data(), assembled.size(), &dlen);
    if (crc != expected_crc)
        throw std::runtime_error(std::string(label) + ": CRC mismatch");
    if (decoded_bytes) *decoded_bytes = dlen;
}

// ---------- Arm 0: plain Open ----------
extern "C" __attribute__((noinline)) void kernel_plain(const Tables& t, Byte* out, Sink& s) {
    const W32* __restrict E = t.edge.data();
    const int bits = t.bits;
    const W32 mask = t.mask;
    int j[K], o[K], next = 0, live = 0;
    std::uint64_t visits = 0;
    auto begin = [&](int i) -> bool {
        while (next < A) {
            int a = next++;
            int x = t.anchor[a];
            W32 e = E[x] & ~TAG;
            o[i] = emit(t, out, t.start_pos[a], e >> bits);
            j[i] = int(e & mask);
            ++visits;
            if (!(E[j[i]] & TAG)) return true;
        }
        return false;
    };
    for (int i = 0; i < K; ++i) if (begin(i)) live = i + 1; else break;
    for (;;) {
        if (live == 0) break;
        W32 e[K], fold = 0;
        for (int i = 0; i < live; ++i) { e[i] = E[j[i]]; fold |= e[i]; }
        if (__builtin_expect(int(fold) < 0, 0)) {
            int w = 0;
            for (int i = 0; i < live; ++i) {
                if (e[i] & TAG) { if (!begin(i)) continue; }
                j[w] = j[i]; o[w] = o[i]; ++w;
            }
            live = w;
            continue;
        }
        for (int i = 0; i < live; ++i) {
            W32 code = e[i] >> bits;
            j[i] = int(e[i] & mask);
            o[i] = emit(t, out, o[i], code);
            ++visits;
        }
    }
    s.visits += visits;
}

// ---------- Arm 1: header7 (G = 7, matching header7_ir.cpp) ----------
constexpr int H7_G = 7;
static inline int h7_phys(int x) { return (H7_G + 1) * (x / H7_G) + x % H7_G; }

struct Header7 {
    vector<std::uint16_t> cell;
    vector<W32> esc;
    vector<W32> tmp;
    int bits = 1;
    W32 mask = 0;
    array<int, A> anchor{};
    std::uint32_t escapes = 0;
};

void reserve_header7(const Tables& t, Header7& p) {
    int M = h7_phys(t.m - 1) + H7_G + 1;
    p.bits = 1;
    while ((1 << p.bits) < M) ++p.bits;
    p.mask = (1u << p.bits) - 1u;
    p.cell.resize(size_t(M) + H7_G + 1);
    p.esc.resize(0x8000);
    p.tmp.resize(t.m);
}

extern "C" __attribute__((noinline)) bool form_header7(const Tables& t, Header7& p) {
    const int m = t.m;
    const W32* __restrict E = t.edge.data();
    W32* __restrict v = p.tmp.data();
    std::uint16_t* __restrict cell = p.cell.data();
    W32* __restrict esc = p.esc.data();
    const int tbits = t.bits;
    const W32 tmask = t.mask;
    const int pbits = p.bits;
    W32 esc_n = 0;

    for (int x = 0; x < m; ++x) {
        W32 e = E[x];
        W32 code = (e & ~TAG) >> tbits, succ = e & tmask;
        v[x] = (code << pbits) | W32(h7_phys(int(succ))) | (e & TAG);
    }
    for (int g = 0; g * H7_G < m; ++g) {
        int lo = g * H7_G, hi = std::min(m, lo + H7_G);
        W32 tag_any = 0, diff = 0;
        W32 v0 = v[lo];
        for (int i = lo; i < hi; ++i) { tag_any |= v[i]; diff |= (v[i] ^ v0); }
        int base = (H7_G + 1) * g;
        if (__builtin_expect(((tag_any & TAG) == 0u) && ((diff >> 15) == 0u), 1)) {
            cell[base + H7_G] = std::uint16_t(v0 >> 15);
            for (int i = lo; i < hi; ++i) cell[base + (i - lo)] = std::uint16_t(v[i] & 0x7FFFu);
            continue;
        }
        W32 best = 0; int bestc = -1;
        for (int i = lo; i < hi; ++i) {
            if (v[i] & TAG) continue;
            W32 k = v[i] >> 15; int c = 0;
            for (int j = lo; j < hi; ++j) c += !(v[j] & TAG) && (v[j] >> 15) == k;
            if (c > bestc) { bestc = c; best = k; }
        }
        cell[base + H7_G] = std::uint16_t(best);
        for (int i = lo; i < hi; ++i) {
            int y = base + (i - lo);
            if (!(v[i] & TAG) && (v[i] >> 15) == best) {
                cell[y] = std::uint16_t(v[i] & 0x7FFFu);
            } else {
                if (esc_n >= 0x8000u) return false;
                cell[y] = std::uint16_t(0x8000u | esc_n);
                esc[esc_n++] = v[i];
            }
        }
    }
    for (int a = 0; a < A; ++a) p.anchor[a] = h7_phys(t.anchor[a]);
    p.escapes = esc_n;
    return true;
}

static inline W32 load_h7(const std::uint16_t* __restrict cell,
                          const W32* __restrict esc, int y) {
    std::uint16_t c = cell[y];
    if (__builtin_expect(c >> 15, 0)) return esc[c & 0x7FFFu];
    return (W32(cell[y | H7_G]) << 15) | c;
}

extern "C" __attribute__((noinline)) void kernel_header7(const Tables& t, const Header7& P, Byte* out, Sink& s) {
    const std::uint16_t* __restrict cell = P.cell.data();
    const W32* __restrict esc = P.esc.data();
    const int bits = P.bits;
    const W32 mask = P.mask;
    int j[K], o[K], next = 0, live = 0;
    std::uint64_t visits = 0;
    auto begin = [&](int i) -> bool {
        while (next < A) {
            int a = next++;
            W32 e = load_h7(cell, esc, P.anchor[a]) & ~TAG;
            o[i] = emit(t, out, t.start_pos[a], e >> bits);
            j[i] = int(e & mask);
            ++visits;
            if (!(load_h7(cell, esc, j[i]) & TAG)) return true;
        }
        return false;
    };
    for (int i = 0; i < K; ++i) if (begin(i)) live = i + 1; else break;
    for (;;) {
        if (live == 0) break;
        W32 e[K], fold = 0;
        for (int i = 0; i < live; ++i) { e[i] = load_h7(cell, esc, j[i]); fold |= e[i]; }
        if (__builtin_expect(int(fold) < 0, 0)) {
            int w = 0;
            for (int i = 0; i < live; ++i) {
                if (e[i] & TAG) { if (!begin(i)) continue; }
                j[w] = j[i]; o[w] = o[i]; ++w;
            }
            live = w;
            continue;
        }
        for (int i = 0; i < live; ++i) {
            W32 code = e[i] >> bits;
            j[i] = int(e[i] & mask);
            o[i] = emit(t, out, o[i], code);
            ++visits;
        }
    }
    s.visits += visits;
}

extern "C" __attribute__((noinline)) void run_header7(const Tables& t, Header7& P, Byte* out, Sink& s) {
    bool ok = form_header7(t, P);
    assert(ok);
    kernel_header7(t, P, out, s);
}

// ---------- Arm 2 & 3: 4-byte piece records + separate 64-row bits & count ----------
struct PieceSep {
    vector<W32> rec;
    vector<std::uint64_t> bits;
    vector<W32> count;
    int bits_shift = 1;
    W32 mask = 0;
    W32 num_pieces = 0;
    array<int, A> anchor{};
};

void reserve_piece_sep(const Tables& t, PieceSep& P) {
    int nw = (t.m + 63) >> 6;
    P.rec.resize(t.m);
    P.bits.resize(nw);
    P.count.resize(nw);
    P.bits_shift = t.bits;
    P.mask = t.mask;
    P.anchor = t.anchor;
}

static inline void form_piece_core(const W32* __restrict src, W32* __restrict dst,
                                   std::uint64_t* __restrict bits, W32* __restrict cnt,
                                   int m, W32 mask, W32& out_pieces) {
    const W32 nmask = ~mask;
    W32 p = 0;
    W32 prev = src[0];
    dst[p++] = prev; // x = 0: (f - 0) & mask == f
    const int nw = (m + 63) >> 6;
    for (int w = 0; w < nw; ++w) {
        cnt[w] = (w == 0) ? 0u : (p - 1u);
        std::uint64_t bw = 0;
        const int base = w << 6;
        const int hi = std::min(m, base + 64);
        int x = (w == 0) ? 1 : base;
        for (; x < hi; ++x) {
            W32 e = src[x];
            if (e != prev + 1u || (e & mask) == 0u || ((e | prev) & TAG) != 0u) {
                bw |= std::uint64_t(1) << (x & 63);
                dst[p++] = (e & nmask) | ((e - W32(x)) & mask);
            }
            prev = e;
        }
        bits[w] = bw;
    }
    out_pieces = p;
}

extern "C" __attribute__((noinline)) void form_piece_sep(const Tables& t, PieceSep& P) {
    form_piece_core(t.edge.data(), P.rec.data(), P.bits.data(), P.count.data(),
                    t.m, t.mask, P.num_pieces);
}

extern "C" __attribute__((noinline)) void form_piece_ip(W32* edge_buf, int m, W32 mask, PieceSep& P) {
    form_piece_core(edge_buf, edge_buf, P.bits.data(), P.count.data(),
                    m, mask, P.num_pieces);
}

static inline W32 load_piece_sep(const W32* __restrict rec,
                                 const std::uint64_t* __restrict bits,
                                 const W32* __restrict cnt, int x) {
    W32 w = W32(x) >> 6;
    W32 p = cnt[w] + W32(__builtin_popcountll(bits[w] << (~W32(x) & 63u)));
    return rec[p];
}

static inline void walk_piece_sep_impl(const Tables& t, const W32* __restrict rec,
                                       const std::uint64_t* __restrict rbits,
                                       const W32* __restrict rcnt,
                                       Byte* out, Sink& s) {
    const int bits = t.bits;
    const W32 mask = t.mask;
    int j[K], o[K], next = 0, live = 0;
    std::uint64_t visits = 0;
    auto begin = [&](int i) -> bool {
        while (next < A) {
            int a = next++;
            int x = t.anchor[a];
            W32 r = load_piece_sep(rec, rbits, rcnt, x) & ~TAG;
            o[i] = emit(t, out, t.start_pos[a], r >> bits);
            j[i] = int((W32(x) + r) & mask);
            ++visits;
            if (!(load_piece_sep(rec, rbits, rcnt, j[i]) & TAG)) return true;
        }
        return false;
    };
    for (int i = 0; i < K; ++i) if (begin(i)) live = i + 1; else break;
    for (;;) {
        if (live == 0) break;
        W32 r[K], fold = 0;
        for (int i = 0; i < live; ++i) { r[i] = load_piece_sep(rec, rbits, rcnt, j[i]); fold |= r[i]; }
        if (__builtin_expect(int(fold) < 0, 0)) {
            int w = 0;
            for (int i = 0; i < live; ++i) {
                if (r[i] & TAG) { if (!begin(i)) continue; }
                j[w] = j[i]; o[w] = o[i]; ++w;
            }
            live = w;
            continue;
        }
        for (int i = 0; i < live; ++i) {
            W32 code = r[i] >> bits;
            j[i] = int((W32(j[i]) + r[i]) & mask);
            o[i] = emit(t, out, o[i], code);
            ++visits;
        }
    }
    s.visits += visits;
}

extern "C" __attribute__((noinline)) void kernel_piece_sep(const Tables& t, const PieceSep& P, Byte* out, Sink& s) {
    walk_piece_sep_impl(t, P.rec.data(), P.bits.data(), P.count.data(), out, s);
}

extern "C" __attribute__((noinline)) void kernel_piece_ip(const Tables& t, const W32* edge_buf,
                                               const PieceSep& P, Byte* out, Sink& s) {
    walk_piece_sep_impl(t, edge_buf, P.bits.data(), P.count.data(), out, s);
}

extern "C" __attribute__((noinline)) void run_piece_sep(const Tables& t, PieceSep& P, Byte* out, Sink& s) {
    form_piece_sep(t, P);
    kernel_piece_sep(t, P, out, s);
}

extern "C" __attribute__((noinline)) void run_piece_ip(const Tables& t, W32* edge_buf,
                                            PieceSep& P, Byte* out, Sink& s) {
    form_piece_ip(edge_buf, t.m, t.mask, P);
    kernel_piece_ip(t, edge_buf, P, out, s);
}

// ---------- Arm 4: 4-byte piece records (in-place) + interleaved 16B {bits, count} ----------
struct alignas(16) RankBlock16 {
    std::uint64_t bits;
    W32 count;
    W32 pad;
};
static_assert(sizeof(RankBlock16) == 16, "RankBlock16 must be 16 bytes");

struct PieceInter {
    vector<RankBlock16> rb;
    W32 num_pieces = 0;
};

void reserve_piece_inter(const Tables& t, PieceInter& P) {
    P.rb.resize((t.m + 63) >> 6);
}

extern "C" __attribute__((noinline)) void form_piece_inter(W32* __restrict edge_buf, int m, W32 mask, PieceInter& P) {
    const W32 nmask = ~mask;
    RankBlock16* __restrict rb = P.rb.data();
    W32 p = 0;
    W32 prev = edge_buf[0];
    edge_buf[p++] = prev;
    const int nw = (m + 63) >> 6;
    for (int w = 0; w < nw; ++w) {
        W32 base_cnt = (w == 0) ? 0u : (p - 1u);
        std::uint64_t bw = 0;
        const int base = w << 6;
        const int hi = std::min(m, base + 64);
        int x = (w == 0) ? 1 : base;
        for (; x < hi; ++x) {
            W32 e = edge_buf[x];
            if (e != prev + 1u || (e & mask) == 0u || ((e | prev) & TAG) != 0u) {
                bw |= std::uint64_t(1) << (x & 63);
                edge_buf[p++] = (e & nmask) | ((e - W32(x)) & mask);
            }
            prev = e;
        }
        rb[w] = {bw, base_cnt, 0u};
    }
    P.num_pieces = p;
}

static inline W32 load_piece_inter(const W32* __restrict rec,
                                   const RankBlock16* __restrict rb, int x) {
    const RankBlock16& b = rb[W32(x) >> 6];
    W32 p = b.count + W32(__builtin_popcountll(b.bits << (~W32(x) & 63u)));
    return rec[p];
}

extern "C" __attribute__((noinline)) void kernel_piece_inter(const Tables& t, const W32* __restrict edge_buf,
                                                  const PieceInter& P, Byte* out, Sink& s) {
    const RankBlock16* __restrict rb = P.rb.data();
    const int bits = t.bits;
    const W32 mask = t.mask;
    int j[K], o[K], next = 0, live = 0;
    std::uint64_t visits = 0;
    auto begin = [&](int i) -> bool {
        while (next < A) {
            int a = next++;
            int x = t.anchor[a];
            W32 r = load_piece_inter(edge_buf, rb, x) & ~TAG;
            o[i] = emit(t, out, t.start_pos[a], r >> bits);
            j[i] = int((W32(x) + r) & mask);
            ++visits;
            if (!(load_piece_inter(edge_buf, rb, j[i]) & TAG)) return true;
        }
        return false;
    };
    for (int i = 0; i < K; ++i) if (begin(i)) live = i + 1; else break;
    for (;;) {
        if (live == 0) break;
        W32 r[K], fold = 0;
        for (int i = 0; i < live; ++i) { r[i] = load_piece_inter(edge_buf, rb, j[i]); fold |= r[i]; }
        if (__builtin_expect(int(fold) < 0, 0)) {
            int w = 0;
            for (int i = 0; i < live; ++i) {
                if (r[i] & TAG) { if (!begin(i)) continue; }
                j[w] = j[i]; o[w] = o[i]; ++w;
            }
            live = w;
            continue;
        }
        for (int i = 0; i < live; ++i) {
            W32 code = r[i] >> bits;
            j[i] = int((W32(j[i]) + r[i]) & mask);
            o[i] = emit(t, out, o[i], code);
            ++visits;
        }
    }
    s.visits += visits;
}

extern "C" __attribute__((noinline)) void run_piece_inter(const Tables& t, W32* edge_buf,
                                               PieceInter& P, Byte* out, Sink& s) {
    form_piece_inter(edge_buf, t.m, t.mask, P);
    kernel_piece_inter(t, edge_buf, P, out, s);
}

// ---------- Arm 5: Combined piece x header7 (fused single-pass formation) ----------
struct PieceH7 {
    vector<std::uint16_t> cell;
    vector<W32> esc;
    vector<std::uint64_t> bits;
    vector<W32> count;
    W32 num_pieces = 0;
    W32 escapes = 0;
    W32 esc_cap = 0x8000u;
};

void reserve_piece_h7(const Tables& t, PieceH7& P, W32 esc_cap = 0x8000u) {
    int nw = (t.m + 63) >> 6;
    int max_groups = (t.m + H7_G - 1) / H7_G;
    P.cell.resize(size_t(max_groups) * (H7_G + 1) + 8);
    P.esc.resize(esc_cap);
    P.bits.resize(nw);
    P.count.resize(nw);
    P.esc_cap = esc_cap;
}

static inline bool flush_h7_group(const W32* grp, int gn, int gidx,
                                  std::uint16_t* __restrict cell,
                                  W32* __restrict esc, W32& esc_n, W32 esc_cap) {
    const int base = gidx * (H7_G + 1);
    W32 tag_any = 0, diff = 0;
    W32 v0 = grp[0];
    for (int i = 0; i < gn; ++i) { tag_any |= grp[i]; diff |= (grp[i] ^ v0); }
    if (__builtin_expect(((tag_any & TAG) == 0u) && ((diff >> 15) == 0u), 1)) {
        cell[base + H7_G] = std::uint16_t(v0 >> 15);
        for (int i = 0; i < gn; ++i) cell[base + i] = std::uint16_t(grp[i] & 0x7FFFu);
        return true;
    }
    W32 best = 0; int bestc = -1;
    for (int i = 0; i < gn; ++i) {
        if (grp[i] & TAG) continue;
        W32 k = grp[i] >> 15; int c = 0;
        for (int j = 0; j < gn; ++j) c += !(grp[j] & TAG) && (grp[j] >> 15) == k;
        if (c > bestc) { bestc = c; best = k; }
    }
    cell[base + H7_G] = std::uint16_t(best);
    for (int i = 0; i < gn; ++i) {
        if (!(grp[i] & TAG) && (grp[i] >> 15) == best) {
            cell[base + i] = std::uint16_t(grp[i] & 0x7FFFu);
        } else {
            if (esc_n >= esc_cap) return false;
            cell[base + i] = std::uint16_t(0x8000u | esc_n);
            esc[esc_n++] = grp[i];
        }
    }
    return true;
}

extern "C" __attribute__((noinline)) bool form_piece_h7(const Tables& t, PieceH7& P) {
    const W32* __restrict E = t.edge.data();
    const int m = t.m;
    const W32 mask = t.mask, nmask = ~mask;
    std::uint64_t* __restrict bits = P.bits.data();
    W32* __restrict cnt = P.count.data();
    std::uint16_t* __restrict cell = P.cell.data();
    W32* __restrict esc = P.esc.data();
    const W32 esc_cap = P.esc_cap;

    W32 p = 0, esc_n = 0;
    W32 grp[H7_G];
    int gn = 0, gidx = 0;

    W32 prev = E[0];
    grp[gn++] = prev;
    ++p;
    const int nw = (m + 63) >> 6;
    for (int w = 0; w < nw; ++w) {
        cnt[w] = (w == 0) ? 0u : (p - 1u);
        std::uint64_t bw = 0;
        const int base = w << 6;
        const int hi = std::min(m, base + 64);
        int x = (w == 0) ? 1 : base;
        for (; x < hi; ++x) {
            W32 e = E[x];
            if (e != prev + 1u || (e & mask) == 0u || ((e | prev) & TAG) != 0u) {
                bw |= std::uint64_t(1) << (x & 63);
                grp[gn++] = (e & nmask) | ((e - W32(x)) & mask);
                ++p;
                if (gn == H7_G) {
                    if (!flush_h7_group(grp, H7_G, gidx++, cell, esc, esc_n, esc_cap))
                        return false;
                    gn = 0;
                }
            }
            prev = e;
        }
        bits[w] = bw;
    }
    if (gn > 0) {
        if (!flush_h7_group(grp, gn, gidx++, cell, esc, esc_n, esc_cap))
            return false;
    }
    P.num_pieces = p;
    P.escapes = esc_n;
    return true;
}

static inline W32 load_piece_h7(const std::uint16_t* __restrict cell,
                                const W32* __restrict esc,
                                const std::uint64_t* __restrict bits,
                                const W32* __restrict cnt, int x) {
    W32 w = W32(x) >> 6;
    W32 p = cnt[w] + W32(__builtin_popcountll(bits[w] << (~W32(x) & 63u)));
    W32 g = W32((std::uint64_t(p) * 0x92492493ULL) >> 34);
    W32 y = p + g;
    std::uint16_t c = cell[y];
    if (__builtin_expect(c >> 15, 0)) return esc[c & 0x7FFFu];
    return (W32(cell[y | H7_G]) << 15) | c;
}

extern "C" __attribute__((noinline)) void kernel_piece_h7(const Tables& t, const PieceH7& P, Byte* out, Sink& s) {
    const std::uint16_t* __restrict cell = P.cell.data();
    const W32* __restrict esc = P.esc.data();
    const std::uint64_t* __restrict rbits = P.bits.data();
    const W32* __restrict rcnt = P.count.data();
    const int bits = t.bits;
    const W32 mask = t.mask;
    int j[K], o[K], next = 0, live = 0;
    std::uint64_t visits = 0;
    auto begin = [&](int i) -> bool {
        while (next < A) {
            int a = next++;
            int x = t.anchor[a];
            W32 r = load_piece_h7(cell, esc, rbits, rcnt, x) & ~TAG;
            o[i] = emit(t, out, t.start_pos[a], r >> bits);
            j[i] = int((W32(x) + r) & mask);
            ++visits;
            if (!(load_piece_h7(cell, esc, rbits, rcnt, j[i]) & TAG)) return true;
        }
        return false;
    };
    for (int i = 0; i < K; ++i) if (begin(i)) live = i + 1; else break;
    for (;;) {
        if (live == 0) break;
        W32 r[K], fold = 0;
        for (int i = 0; i < live; ++i) {
            r[i] = load_piece_h7(cell, esc, rbits, rcnt, j[i]);
            fold |= r[i];
        }
        if (__builtin_expect(int(fold) < 0, 0)) {
            int w = 0;
            for (int i = 0; i < live; ++i) {
                if (r[i] & TAG) { if (!begin(i)) continue; }
                j[w] = j[i]; o[w] = o[i]; ++w;
            }
            live = w;
            continue;
        }
        for (int i = 0; i < live; ++i) {
            W32 code = r[i] >> bits;
            j[i] = int((W32(j[i]) + r[i]) & mask);
            o[i] = emit(t, out, o[i], code);
            ++visits;
        }
    }
    s.visits += visits;
}

extern "C" __attribute__((noinline)) void run_piece_h7(const Tables& t, PieceH7& P, Byte* out, Sink& s) {
    bool ok = form_piece_h7(t, P);
    assert(ok);
    kernel_piece_h7(t, P, out, s);
}

// ---------- AVX2-accelerated formation variants (same bit-exact representation & walk) ----------
struct Perm8Table {
    alignas(32) W32 p[256][8];
    constexpr Perm8Table() : p{} {
        for (int m = 0; m < 256; ++m) {
            int k = 0;
            for (int b = 0; b < 8; ++b)
                if ((m >> b) & 1) p[m][k++] = W32(b);
            while (k < 8) p[m][k++] = 0;
        }
    }
};
static constexpr Perm8Table PERM8{};

extern "C" __attribute__((noinline)) void form_piece_ip_avx2(W32* __restrict edge_buf, int m, W32 mask, PieceSep& P) {
    const W32 nmask = ~mask;
    std::uint64_t* __restrict bits = P.bits.data();
    W32* __restrict cnt = P.count.data();
    const int nw = (m + 63) >> 6;
    const int full_words = m >> 6;

    // Word 0 (scalar: handles x=0 boundary cleanly, <= 64 rows)
    W32 p = 0;
    W32 prev = edge_buf[0];
    edge_buf[p++] = prev;
    {
        cnt[0] = 0u;
        std::uint64_t bw = 0;
        int hi = std::min(m, 64);
        for (int x = 1; x < hi; ++x) {
            W32 e = edge_buf[x];
            if (e != prev + 1u || (e & mask) == 0u || ((e | prev) & TAG) != 0u) {
                bw |= std::uint64_t(1) << (x & 63);
                edge_buf[p++] = (e & nmask) | ((e - W32(x)) & mask);
            }
            prev = e;
        }
        bits[0] = bw;
    }

    // Full 64-row words w = 1 .. full_words - 1 (AVX2 8-wide in-place compaction)
    if (full_words > 1) {
        const __m256i v_one   = _mm256_set1_epi32(1);
        const __m256i v_zero  = _mm256_setzero_si256();
        const __m256i v_mask  = _mm256_set1_epi32(int(mask));
        const __m256i v_nmask = _mm256_set1_epi32(int(nmask));
        const __m256i v_eight = _mm256_set1_epi32(8);
        __m256i v_prev_blk = _mm256_set1_epi32(int(prev));
        __m256i v_x = _mm256_setr_epi32(64, 65, 66, 67, 68, 69, 70, 71);

        for (int w = 1; w < full_words; ++w) {
            cnt[w] = p - 1u;
            std::uint64_t bw = 0;
            const int base = w << 6;
            for (int c = 0; c < 8; ++c) {
                const int x = base + (c << 3);
                __m256i v_cur = _mm256_loadu_si256(reinterpret_cast<const __m256i*>(edge_buf + x));
                __m256i v_hi  = _mm256_permute2x128_si256(v_prev_blk, v_cur, 0x21);
                __m256i v_prv = _mm256_alignr_epi8(v_cur, v_hi, 12);

                __m256i v_eq  = _mm256_cmpeq_epi32(v_cur, _mm256_add_epi32(v_prv, v_one));
                __m256i v_zr  = _mm256_cmpeq_epi32(_mm256_and_si256(v_cur, v_mask), v_zero);
                __m256i v_tg  = _mm256_or_si256(v_cur, v_prv);

                W32 m_eq = W32(_mm256_movemask_ps(_mm256_castsi256_ps(v_eq)));
                W32 m_zr = W32(_mm256_movemask_ps(_mm256_castsi256_ps(v_zr)));
                W32 m_tg = W32(_mm256_movemask_ps(_mm256_castsi256_ps(v_tg)));
                W32 m_st = (~m_eq | m_zr | m_tg) & 0xFFu;
                bw |= std::uint64_t(m_st) << (c << 3);

                __m256i v_rec = _mm256_or_si256(
                    _mm256_and_si256(v_cur, v_nmask),
                    _mm256_and_si256(_mm256_sub_epi32(v_cur, v_x), v_mask));
                __m256i v_idx = _mm256_load_si256(reinterpret_cast<const __m256i*>(PERM8.p[m_st]));
                __m256i v_pkt = _mm256_permutevar8x32_epi32(v_rec, v_idx);
                _mm256_storeu_si256(reinterpret_cast<__m256i*>(edge_buf + p), v_pkt);
                p += W32(__builtin_popcount(m_st));

                v_x = _mm256_add_epi32(v_x, v_eight);
                v_prev_blk = v_cur;
            }
            bits[w] = bw;
        }
        prev = W32(_mm256_extract_epi32(v_prev_blk, 7));
    }

    // Partial tail word (if m % 64 != 0 and m > 64)
    if (full_words < nw && full_words >= 1) {
        int w = full_words;
        cnt[w] = p - 1u;
        std::uint64_t bw = 0;
        for (int x = w << 6; x < m; ++x) {
            W32 e = edge_buf[x];
            if (e != prev + 1u || (e & mask) == 0u || ((e | prev) & TAG) != 0u) {
                bw |= std::uint64_t(1) << (x & 63);
                edge_buf[p++] = (e & nmask) | ((e - W32(x)) & mask);
            }
            prev = e;
        }
        bits[w] = bw;
    }
    P.num_pieces = p;
}

extern "C" __attribute__((noinline)) void run_piece_ip_avx2(const Tables& t, W32* edge_buf,
                                                            PieceSep& P, Byte* out, Sink& s) {
    form_piece_ip_avx2(edge_buf, t.m, t.mask, P);
    kernel_piece_ip(t, edge_buf, P, out, s);
}

static inline bool flush_h7_group_fast(const W32* grp, int gn, int gidx,
                                       std::uint16_t* __restrict cell,
                                       W32* __restrict esc, W32& esc_n, W32 esc_cap) {
    const int base = gidx * (H7_G + 1);
    if (__builtin_expect(gn == H7_G, 1)) {
        W32 v0 = grp[0];
        __m256i v = _mm256_loadu_si256(reinterpret_cast<const __m256i*>(grp));
        __m256i v_hi = _mm256_srli_epi32(v, 15);
        __m256i v_k0 = _mm256_set1_epi32(int((v0 & ~TAG) >> 15));
        __m256i v_eq = _mm256_cmpeq_epi32(v_hi, v_k0);
        if (__builtin_expect((_mm256_movemask_ps(_mm256_castsi256_ps(v_eq)) & 0x7F) == 0x7F, 1)) {
            __m256i v_lo = _mm256_and_si256(v, _mm256_set1_epi32(0x7FFF));
            __m256i pk = _mm256_packus_epi32(v_lo, v_lo);
            __m128i lo128 = _mm256_castsi256_si128(pk);
            __m128i hi128 = _mm256_extracti128_si256(pk, 1);
            __m128i res = _mm_unpacklo_epi64(lo128, hi128);
            res = _mm_insert_epi16(res, int(v0 >> 15), 7);
            _mm_storeu_si128(reinterpret_cast<__m128i*>(cell + base), res);
            return true;
        }
    } else {
        W32 tag_any = 0, diff = 0;
        W32 v0 = grp[0];
        for (int i = 0; i < gn; ++i) { tag_any |= grp[i]; diff |= (grp[i] ^ v0); }
        if (__builtin_expect(((tag_any & TAG) == 0u) && ((diff >> 15) == 0u), 1)) {
            cell[base + H7_G] = std::uint16_t(v0 >> 15);
            for (int i = 0; i < gn; ++i) cell[base + i] = std::uint16_t(grp[i] & 0x7FFFu);
            return true;
        }
    }
    alignas(16) std::uint16_t ks[8] = {};
    int valid_mask = 0;
    for (int i = 0; i < gn; ++i) {
        if (!(grp[i] & TAG)) {
            ks[i] = std::uint16_t(grp[i] >> 15);
            valid_mask |= 3 << (2 * i);
        }
    }
    __m128i vk = _mm_load_si128(reinterpret_cast<const __m128i*>(ks));
    W32 best = 0;
    int bestc = -1;
    for (int i = 0; i < gn; ++i) {
        if (grp[i] & TAG) continue;
        int eq = _mm_movemask_epi8(_mm_cmpeq_epi16(vk, _mm_set1_epi16(short(ks[i])))) & valid_mask;
        int c = __builtin_popcount(eq);
        if (c > bestc) {
            bestc = c;
            best = ks[i];
            if (c >= 8) break; // >= 4 out of <= 7 is guaranteed strict mode
        }
    }
    cell[base + H7_G] = std::uint16_t(best);
    for (int i = 0; i < gn; ++i) {
        if (!(grp[i] & TAG) && (grp[i] >> 15) == best) {
            cell[base + i] = std::uint16_t(grp[i] & 0x7FFFu);
        } else {
            if (esc_n >= esc_cap) return false;
            cell[base + i] = std::uint16_t(0x8000u | esc_n);
            esc[esc_n++] = grp[i];
        }
    }
    return true;
}

extern "C" __attribute__((noinline)) bool form_piece_h7_avx2(const Tables& t, PieceH7& P) {
    const W32* __restrict E = t.edge.data();
    const int m = t.m;
    const W32 mask = t.mask, nmask = ~mask;
    std::uint64_t* __restrict bits = P.bits.data();
    W32* __restrict cnt = P.count.data();
    std::uint16_t* __restrict cell = P.cell.data();
    W32* __restrict esc = P.esc.data();
    const W32 esc_cap = P.esc_cap;
    const int nw = (m + 63) >> 6;
    const int full_words = m >> 6;

    W32 p = 0, esc_n = 0;
    int gidx = 0;
    alignas(32) W32 sbuf[80] = {};
    int sn = 0;

    auto drain = [&]() -> bool {
        int off = 0;
        while (off + H7_G <= sn) {
            if (!flush_h7_group_fast(sbuf + off, H7_G, gidx++, cell, esc, esc_n, esc_cap))
                return false;
            off += H7_G;
        }
        int rem = sn - off;
        for (int i = 0; i < rem; ++i) sbuf[i] = sbuf[off + i];
        sn = rem;
        return true;
    };

    // Word 0 (scalar)
    W32 prev = E[0];
    sbuf[sn++] = prev;
    ++p;
    {
        cnt[0] = 0u;
        std::uint64_t bw = 0;
        int hi = std::min(m, 64);
        for (int x = 1; x < hi; ++x) {
            W32 e = E[x];
            if (e != prev + 1u || (e & mask) == 0u || ((e | prev) & TAG) != 0u) {
                bw |= std::uint64_t(1) << (x & 63);
                sbuf[sn++] = (e & nmask) | ((e - W32(x)) & mask);
                ++p;
            }
            prev = e;
        }
        bits[0] = bw;
        if (!drain()) return false;
    }

    // Full 64-row words w = 1 .. full_words - 1 (AVX2 8-wide piece extraction + L1 stack drain)
    if (full_words > 1) {
        const __m256i v_one   = _mm256_set1_epi32(1);
        const __m256i v_zero  = _mm256_setzero_si256();
        const __m256i v_mask  = _mm256_set1_epi32(int(mask));
        const __m256i v_nmask = _mm256_set1_epi32(int(nmask));
        const __m256i v_eight = _mm256_set1_epi32(8);
        __m256i v_prev_blk = _mm256_set1_epi32(int(prev));
        __m256i v_x = _mm256_setr_epi32(64, 65, 66, 67, 68, 69, 70, 71);

        for (int w = 1; w < full_words; ++w) {
            cnt[w] = p - 1u;
            std::uint64_t bw = 0;
            const int base = w << 6;
            for (int c = 0; c < 8; ++c) {
                const int x = base + (c << 3);
                __m256i v_cur = _mm256_loadu_si256(reinterpret_cast<const __m256i*>(E + x));
                __m256i v_hi  = _mm256_permute2x128_si256(v_prev_blk, v_cur, 0x21);
                __m256i v_prv = _mm256_alignr_epi8(v_cur, v_hi, 12);

                __m256i v_eq  = _mm256_cmpeq_epi32(v_cur, _mm256_add_epi32(v_prv, v_one));
                __m256i v_zr  = _mm256_cmpeq_epi32(_mm256_and_si256(v_cur, v_mask), v_zero);
                __m256i v_tg  = _mm256_or_si256(v_cur, v_prv);

                W32 m_eq = W32(_mm256_movemask_ps(_mm256_castsi256_ps(v_eq)));
                W32 m_zr = W32(_mm256_movemask_ps(_mm256_castsi256_ps(v_zr)));
                W32 m_tg = W32(_mm256_movemask_ps(_mm256_castsi256_ps(v_tg)));
                W32 m_st = (~m_eq | m_zr | m_tg) & 0xFFu;
                bw |= std::uint64_t(m_st) << (c << 3);

                __m256i v_rec = _mm256_or_si256(
                    _mm256_and_si256(v_cur, v_nmask),
                    _mm256_and_si256(_mm256_sub_epi32(v_cur, v_x), v_mask));
                __m256i v_idx = _mm256_load_si256(reinterpret_cast<const __m256i*>(PERM8.p[m_st]));
                __m256i v_pkt = _mm256_permutevar8x32_epi32(v_rec, v_idx);
                _mm256_storeu_si256(reinterpret_cast<__m256i*>(sbuf + sn), v_pkt);
                W32 k = W32(__builtin_popcount(m_st));
                sn += int(k);
                p += k;

                v_x = _mm256_add_epi32(v_x, v_eight);
                v_prev_blk = v_cur;
            }
            bits[w] = bw;
            if (!drain()) return false;
        }
        prev = W32(_mm256_extract_epi32(v_prev_blk, 7));
    }

    // Partial tail word
    if (full_words < nw && full_words >= 1) {
        int w = full_words;
        cnt[w] = p - 1u;
        std::uint64_t bw = 0;
        for (int x = w << 6; x < m; ++x) {
            W32 e = E[x];
            if (e != prev + 1u || (e & mask) == 0u || ((e | prev) & TAG) != 0u) {
                bw |= std::uint64_t(1) << (x & 63);
                sbuf[sn++] = (e & nmask) | ((e - W32(x)) & mask);
                ++p;
            }
            prev = e;
        }
        bits[w] = bw;
        if (!drain()) return false;
    }

    if (sn > 0) {
        if (!flush_h7_group_fast(sbuf, sn, gidx++, cell, esc, esc_n, esc_cap))
            return false;
    }
    P.num_pieces = p;
    P.escapes = esc_n;
    return true;
}

extern "C" __attribute__((noinline)) void run_piece_h7_avx2(const Tables& t, PieceH7& P, Byte* out, Sink& s) {
    bool ok = form_piece_h7_avx2(t, P);
    assert(ok);
    kernel_piece_h7(t, P, out, s);
}

// ---------- Bit-exact edge reconstruction audit ----------
static void verify_edges_piece_sep(const Tables& t, const W32* rec,
                                   const std::uint64_t* bits, const W32* cnt,
                                   const char* label) {
    const W32 mask = t.mask, nmask = ~mask;
    for (int x = 0; x < t.m; ++x) {
        W32 r = load_piece_sep(rec, bits, cnt, x);
        W32 recon = (r & nmask) | ((W32(x) + r) & mask);
        if (recon != t.edge[x])
            throw std::runtime_error(std::string(label) + ": edge mismatch at x=" + std::to_string(x));
    }
}

static void verify_edges_piece_inter(const Tables& t, const W32* rec,
                                     const PieceInter& P, const char* label) {
    const W32 mask = t.mask, nmask = ~mask;
    for (int x = 0; x < t.m; ++x) {
        W32 r = load_piece_inter(rec, P.rb.data(), x);
        W32 recon = (r & nmask) | ((W32(x) + r) & mask);
        if (recon != t.edge[x])
            throw std::runtime_error(std::string(label) + ": edge mismatch at x=" + std::to_string(x));
    }
}

static void verify_edges_piece_h7(const Tables& t, const PieceH7& P, const char* label) {
    const W32 mask = t.mask, nmask = ~mask;
    for (int x = 0; x < t.m; ++x) {
        W32 r = load_piece_h7(P.cell.data(), P.esc.data(), P.bits.data(), P.count.data(), x);
        W32 recon = (r & nmask) | ((W32(x) + r) & mask);
        if (recon != t.edge[x])
            throw std::runtime_error(std::string(label) + ": edge mismatch at x=" + std::to_string(x));
    }
}

// ---------- Boundary / seam / overflow stress tests ----------
static void run_stress_tests(const vector<std::pair<Graph, W32>>& sample_blocks) {
    std::printf("Running stress suite...\n");
    // 1. Verify reciprocal division by 7 up to 1,000,000
    for (W32 p = 0; p < 1000000u; ++p) {
        W32 g = W32((std::uint64_t(p) * 0x92492493ULL) >> 34);
        assert(g == p / 7u);
    }

    // 2. Exact m = 2^bits boundary: f[x-1] == mask, f[x] == 0, code[x] == code[x-1] + 1
    {
        Tables syn;
        syn.m = 256; syn.bits = 8; syn.mask = 255u;
        syn.edge.resize(256);
        for (int x = 0; x < 256; ++x) {
            W32 code = (x < 128) ? 3u : 4u;
            W32 f = (x == 127) ? 255u : ((x == 128) ? 0u : W32((x + 17) & 255));
            syn.edge[x] = (code << 8) | f;
        }
        // Make sure e[128] == e[127] + 1 even though code changed and f wrapped!
        assert(syn.edge[128] == syn.edge[127] + 1u);
        // Add adjacent anchors at 0, 1, 63, 64, 255
        int anc[] = {0, 1, 63, 64, 127, 128, 255};
        for (int a : anc) syn.edge[a] |= TAG;

        PieceSep ps; reserve_piece_sep(syn, ps);
        form_piece_sep(syn, ps);
        verify_edges_piece_sep(syn, ps.rec.data(), ps.bits.data(), ps.count.data(), "syn_sep");

        vector<W32> ip = syn.edge;
        form_piece_ip(ip.data(), syn.m, syn.mask, ps);
        verify_edges_piece_sep(syn, ip.data(), ps.bits.data(), ps.count.data(), "syn_ip");

        ip = syn.edge;
        PieceInter pi; reserve_piece_inter(syn, pi);
        form_piece_inter(ip.data(), syn.m, syn.mask, pi);
        verify_edges_piece_inter(syn, ip.data(), pi, "syn_inter");

        PieceH7 ph; reserve_piece_h7(syn, ph);
        assert(form_piece_h7(syn, ph));
        verify_edges_piece_h7(syn, ph, "syn_h7");

        ip = syn.edge;
        form_piece_ip_avx2(ip.data(), syn.m, syn.mask, ps);
        verify_edges_piece_sep(syn, ip.data(), ps.bits.data(), ps.count.data(), "syn_ip_avx2");

        PieceH7 ph_avx; reserve_piece_h7(syn, ph_avx);
        assert(form_piece_h7_avx2(syn, ph_avx));
        verify_edges_piece_h7(syn, ph_avx, "syn_h7_avx2");

        // Forced escape overflow: esc_cap = 2 with 7 anchors must return false cleanly
        PieceH7 ph_small; reserve_piece_h7(syn, ph_small, 2u);
        assert(!form_piece_h7(syn, ph_small));
        assert(!form_piece_h7_avx2(syn, ph_small));
    }

    // 3. Shifted & adversarial anchor placements on real Wikidata blocks
    int checked = 0;
    for (const auto& [g_orig, crc] : sample_blocks) {
        const int shifts[] = {-4, -1, 0, 1, 4};
        for (int sh : shifts) {
            Graph g = g_orig;
            g.bar.assign(g.m, -1);
            // Primary stays fixed; shift others; also force adjacent/boundary anchors on sh==-4
            for (int a = 0; a < A; ++a) {
                int r = (a == 0) ? g.anchor[0] : ((g.anchor[a] + sh + g.m) % g.m);
                if (sh == -4 && a == 1) r = 0;
                if (sh == -4 && a == 2) r = 1;
                if (sh == -4 && a == 3) r = 63;
                if (sh == -4 && a == 4) r = 64;
                if (sh == -4 && a == 5) r = g.m - 1;
                while (g.bar[r] >= 0) r = (r + 1) % g.m;
                g.anchor[a] = r;
                g.bar[r] = a;
            }
            Tables t = build(g, false);
            vector<Byte> out(g.text.size() + 16 * A + 4096);
            Sink s;

            PieceSep ps; reserve_piece_sep(t, ps);
            run_piece_sep(t, ps, out.data(), s);
            verify_edges_piece_sep(t, ps.rec.data(), ps.bits.data(), ps.count.data(), "stress_sep");
            verify_output_and_crc(g, t, out.data(), crc, "stress_sep");

            vector<W32> ip = t.edge;
            std::fill(out.begin(), out.end(), 0);
            run_piece_ip(t, ip.data(), ps, out.data(), s);
            verify_edges_piece_sep(t, ip.data(), ps.bits.data(), ps.count.data(), "stress_ip");
            verify_output_and_crc(g, t, out.data(), crc, "stress_ip");

            ip = t.edge;
            std::fill(out.begin(), out.end(), 0);
            run_piece_ip_avx2(t, ip.data(), ps, out.data(), s);
            verify_edges_piece_sep(t, ip.data(), ps.bits.data(), ps.count.data(), "stress_ip_avx2");
            verify_output_and_crc(g, t, out.data(), crc, "stress_ip_avx2");

            ip = t.edge;
            PieceInter pi; reserve_piece_inter(t, pi);
            std::fill(out.begin(), out.end(), 0);
            run_piece_inter(t, ip.data(), pi, out.data(), s);
            verify_edges_piece_inter(t, ip.data(), pi, "stress_inter");
            verify_output_and_crc(g, t, out.data(), crc, "stress_inter");

            PieceH7 ph; reserve_piece_h7(t, ph);
            std::fill(out.begin(), out.end(), 0);
            run_piece_h7(t, ph, out.data(), s);
            verify_edges_piece_h7(t, ph, "stress_h7");
            verify_output_and_crc(g, t, out.data(), crc, "stress_h7");

            PieceH7 ph2; reserve_piece_h7(t, ph2);
            std::fill(out.begin(), out.end(), 0);
            run_piece_h7_avx2(t, ph2, out.data(), s);
            verify_edges_piece_h7(t, ph2, "stress_h7_avx2");
            verify_output_and_crc(g, t, out.data(), crc, "stress_h7_avx2");

            // Forced escape overflow check
            PieceH7 ph_ov; reserve_piece_h7(t, ph_ov, 10u);
            assert(!form_piece_h7(t, ph_ov));
            assert(!form_piece_h7_avx2(t, ph_ov));
            ++checked;
        }
    }
    std::printf("Stress suite PASSED (%d real-block shifted/boundary configs + synthetic m=2^bits + overflow).\n", checked);
}

static bool is_admitted_block(int large_idx) {
    return large_idx == 0 || large_idx == 2 || large_idx == 85 ||
           large_idx == 143 || large_idx == 207 || large_idx == 210;
}

static volatile std::uint64_t g_flush_sink = 0;
static vector<Byte> g_flush_buf(1024 * 1024, 1);

extern "C" __attribute__((noinline)) void flush_l2() {
    std::uint64_t acc = 0;
    const Byte* p = g_flush_buf.data();
    for (size_t i = 0; i < g_flush_buf.size(); i += 64) acc += p[i];
    g_flush_sink ^= acc;
}

int main(int argc, char** argv) {
    std::string arm = "all";
    bool only_admitted = false;
    bool verify = true;
    bool stress = false;
    bool walk_only = false;
    vector<std::string> files;
    for (int i = 1; i < argc; ++i) {
        std::string a = argv[i];
        if (a == "--arm" && i + 1 < argc) arm = argv[++i];
        else if (a == "--only-admitted") only_admitted = true;
        else if (a == "--no-verify") verify = false;
        else if (a == "--stress") stress = true;
        else if (a == "--walk-only") walk_only = true;
        else files.push_back(a);
    }
    if (files.empty()) return 2;

    Sink s_plain, s_h7, s_psep, s_pip, s_pip_avx, s_pint, s_ph7, s_ph7_avx;
    std::uint64_t tot_m = 0, tot_pieces = 0, tot_h7_esc = 0, tot_ph7_esc = 0, tot_ph7_avx_esc = 0;
    std::uint64_t tot_plain_bytes = 0, tot_h7_bytes = 0, tot_piece_bytes = 0;
    std::uint64_t tot_inter_bytes = 0, tot_ph7_bytes = 0, tot_decoded = 0;
    W32 max_ph7_esc = 0;
    int blocks = 0, large_idx = 0;
    vector<std::pair<Graph, W32>> stress_samples;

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
            Tables t = build(g, false);
            ++blocks;
            tot_m += g.m;
            tot_plain_bytes += 4ULL * g.m;

            if (stress && stress_samples.size() < 6) stress_samples.push_back({g, c.crc});

            vector<Byte> out(g.text.size() + 16 * A + 4096);
            size_t dlen = 0;

            if (arm == "all" || arm == "plain") {
                CG_START();
                flush_l2();
                kernel_plain(t, out.data(), s_plain);
                CG_STOP();
                if (verify) verify_output_and_crc(g, t, out.data(), c.crc, "plain", &dlen);
            }
            if (arm == "all" || arm == "header7") {
                Header7 H; reserve_header7(t, H);
                std::fill(out.begin(), out.end(), 0);
                if (walk_only) {
                    bool ok = form_header7(t, H);
                    assert(ok);
                    CG_START();
                    flush_l2();
                    kernel_header7(t, H, out.data(), s_h7);
                    CG_STOP();
                } else {
                    CG_START();
                    flush_l2();
                    run_header7(t, H, out.data(), s_h7);
                    CG_STOP();
                }
                if (verify) verify_output_and_crc(g, t, out.data(), c.crc, "header7", &dlen);
                tot_h7_esc += H.escapes;
                int M = h7_phys(t.m - 1) + H7_G + 1;
                tot_h7_bytes += 2ULL * (M + H7_G + 1) + 4ULL * H.escapes;
            }
            if (arm == "all" || arm == "piece_sep") {
                PieceSep P; reserve_piece_sep(t, P);
                std::fill(out.begin(), out.end(), 0);
                if (walk_only) {
                    form_piece_sep(t, P);
                    CG_START();
                    flush_l2();
                    kernel_piece_sep(t, P, out.data(), s_psep);
                    CG_STOP();
                } else {
                    CG_START();
                    flush_l2();
                    run_piece_sep(t, P, out.data(), s_psep);
                    CG_STOP();
                }
                if (verify) {
                    verify_edges_piece_sep(t, P.rec.data(), P.bits.data(), P.count.data(), "piece_sep");
                    verify_output_and_crc(g, t, out.data(), c.crc, "piece_sep", &dlen);
                }
                tot_pieces += P.num_pieces;
                int nw = (t.m + 63) >> 6;
                tot_piece_bytes += 4ULL * P.num_pieces + 12ULL * nw;
            }
            if (arm == "all" || arm == "piece_ip") {
                PieceSep P; reserve_piece_sep(t, P);
                vector<W32> ip = t.edge;
                std::fill(out.begin(), out.end(), 0);
                if (walk_only) {
                    form_piece_ip(ip.data(), t.m, t.mask, P);
                    CG_START();
                    flush_l2();
                    kernel_piece_ip(t, ip.data(), P, out.data(), s_pip);
                    CG_STOP();
                } else {
                    CG_START();
                    flush_l2();
                    run_piece_ip(t, ip.data(), P, out.data(), s_pip);
                    CG_STOP();
                }
                if (verify) {
                    verify_edges_piece_sep(t, ip.data(), P.bits.data(), P.count.data(), "piece_ip");
                    verify_output_and_crc(g, t, out.data(), c.crc, "piece_ip", &dlen);
                }
                if (arm == "piece_ip") {
                    tot_pieces += P.num_pieces;
                    int nw = (t.m + 63) >> 6;
                    tot_piece_bytes += 4ULL * P.num_pieces + 12ULL * nw;
                }
            }
            if (arm == "all" || arm == "piece_ip_avx2") {
                PieceSep P; reserve_piece_sep(t, P);
                vector<W32> ip = t.edge;
                std::fill(out.begin(), out.end(), 0);
                if (walk_only) {
                    form_piece_ip_avx2(ip.data(), t.m, t.mask, P);
                    CG_START();
                    flush_l2();
                    kernel_piece_ip(t, ip.data(), P, out.data(), s_pip_avx);
                    CG_STOP();
                } else {
                    CG_START();
                    flush_l2();
                    run_piece_ip_avx2(t, ip.data(), P, out.data(), s_pip_avx);
                    CG_STOP();
                }
                if (verify) {
                    verify_edges_piece_sep(t, ip.data(), P.bits.data(), P.count.data(), "piece_ip_avx2");
                    verify_output_and_crc(g, t, out.data(), c.crc, "piece_ip_avx2", &dlen);
                }
                if (arm == "piece_ip_avx2") {
                    tot_pieces += P.num_pieces;
                    int nw = (t.m + 63) >> 6;
                    tot_piece_bytes += 4ULL * P.num_pieces + 12ULL * nw;
                }
            }
            if (arm == "all" || arm == "piece_inter") {
                PieceInter P; reserve_piece_inter(t, P);
                vector<W32> ip = t.edge;
                std::fill(out.begin(), out.end(), 0);
                if (walk_only) {
                    form_piece_inter(ip.data(), t.m, t.mask, P);
                    CG_START();
                    flush_l2();
                    kernel_piece_inter(t, ip.data(), P, out.data(), s_pint);
                    CG_STOP();
                } else {
                    CG_START();
                    flush_l2();
                    run_piece_inter(t, ip.data(), P, out.data(), s_pint);
                    CG_STOP();
                }
                if (verify) {
                    verify_edges_piece_inter(t, ip.data(), P, "piece_inter");
                    verify_output_and_crc(g, t, out.data(), c.crc, "piece_inter", &dlen);
                }
                int nw = (t.m + 63) >> 6;
                tot_inter_bytes += 4ULL * P.num_pieces + 16ULL * nw;
                if (arm == "piece_inter") tot_pieces += P.num_pieces;
            }
            if (arm == "all" || arm == "piece_h7") {
                PieceH7 P; reserve_piece_h7(t, P);
                std::fill(out.begin(), out.end(), 0);
                if (walk_only) {
                    bool ok = form_piece_h7(t, P);
                    assert(ok);
                    CG_START();
                    flush_l2();
                    kernel_piece_h7(t, P, out.data(), s_ph7);
                    CG_STOP();
                } else {
                    CG_START();
                    flush_l2();
                    run_piece_h7(t, P, out.data(), s_ph7);
                    CG_STOP();
                }
                if (verify) {
                    verify_edges_piece_h7(t, P, "piece_h7");
                    verify_output_and_crc(g, t, out.data(), c.crc, "piece_h7", &dlen);
                }
                tot_ph7_esc += P.escapes;
                if (P.escapes > max_ph7_esc) max_ph7_esc = P.escapes;
                int nw = (t.m + 63) >> 6;
                int ng = (int(P.num_pieces) + H7_G - 1) / H7_G;
                tot_ph7_bytes += 16ULL * ng + 4ULL * P.escapes + 12ULL * nw;
                if (arm == "piece_h7") tot_pieces += P.num_pieces;
            }
            if (arm == "all" || arm == "piece_h7_avx2") {
                PieceH7 P; reserve_piece_h7(t, P);
                std::fill(out.begin(), out.end(), 0);
                if (walk_only) {
                    bool ok = form_piece_h7_avx2(t, P);
                    assert(ok);
                    CG_START();
                    flush_l2();
                    kernel_piece_h7(t, P, out.data(), s_ph7_avx);
                    CG_STOP();
                } else {
                    CG_START();
                    flush_l2();
                    run_piece_h7_avx2(t, P, out.data(), s_ph7_avx);
                    CG_STOP();
                }
                if (verify) {
                    verify_edges_piece_h7(t, P, "piece_h7_avx2");
                    verify_output_and_crc(g, t, out.data(), c.crc, "piece_h7_avx2", &dlen);
                }
                tot_ph7_avx_esc += P.escapes;
                if (arm == "piece_h7_avx2") {
                    tot_pieces += P.num_pieces;
                    tot_ph7_esc += P.escapes;
                    if (P.escapes > max_ph7_esc) max_ph7_esc = P.escapes;
                    int nw = (t.m + 63) >> 6;
                    int ng = (int(P.num_pieces) + H7_G - 1) / H7_G;
                    tot_ph7_bytes += 16ULL * ng + 4ULL * P.escapes + 12ULL * nw;
                }
            }
            tot_decoded += dlen;
        }
    }

    if (stress) run_stress_tests(stress_samples);

    std::printf("arm=%s blocks=%d m=%llu decoded=%llu pieces=%llu (%.4f of m)\n",
                arm.c_str(), blocks, (unsigned long long)tot_m, (unsigned long long)tot_decoded,
                (unsigned long long)tot_pieces, tot_m ? double(tot_pieces) / tot_m : 0.0);
    std::printf("visits: plain=%llu h7=%llu psep=%llu pip=%llu pip_avx=%llu pint=%llu ph7=%llu ph7_avx=%llu\n",
                (unsigned long long)s_plain.visits, (unsigned long long)s_h7.visits,
                (unsigned long long)s_psep.visits, (unsigned long long)s_pip.visits,
                (unsigned long long)s_pip_avx.visits, (unsigned long long)s_pint.visits,
                (unsigned long long)s_ph7.visits, (unsigned long long)s_ph7_avx.visits);
    std::printf("escapes: h7=%llu (%.4f of m) ph7=%llu (%.4f of pieces, max_block=%u) ph7_avx=%llu\n",
                (unsigned long long)tot_h7_esc, tot_m ? double(tot_h7_esc) / tot_m : 0.0,
                (unsigned long long)tot_ph7_esc, tot_pieces ? double(tot_ph7_esc) / tot_pieces : 0.0,
                max_ph7_esc, (unsigned long long)tot_ph7_avx_esc);
    std::printf("bytes: plain=%llu h7=%llu piece_sep=%llu piece_inter=%llu piece_h7=%llu\n",
                (unsigned long long)tot_plain_bytes, (unsigned long long)tot_h7_bytes,
                (unsigned long long)tot_piece_bytes, (unsigned long long)tot_inter_bytes,
                (unsigned long long)tot_ph7_bytes);
    return !blocks;
}

// Instruction cost of the in-band bookkeeping alone (the T113 control arm),
// on Open-shaped packed edges built from the same Graph as lane_reuse.cpp.
//
// Three kernels walk every retained row once, four lanes in lockstep over the
// 16 anchor segments, in Open's shape: load four edges, one OR-fold test of
// bit 31, then per lane decode code and successor, copy a 16-byte inline word
// and advance by its length (LONG words copied from a side table).
//
//   plain     Open's loop. Edge = code << bits | successor, bit 31 anchor.
//   book      plain + cut bits 29/30 wired into every edge + the bookkeeping a
//             skip-capable walk pays on every surviving dispatch, with no
//             publication and no jump: mask the code; shift the two cut bits
//             into a per-lane history; on each cut, branchlessly reopen that
//             direction's observation at (row, output offset); test the
//             history for a closing run of >= 2 ordinary visits and take a cold
//             path there (counted, its inputs kept live). Offer detection is
//             assumed folded into the existing bit-31 test, so it costs
//             nothing here.
//   book_esc  book + an explicit per-lane escape-range test on the low 29
//             bits (the 13:22 layout read literally).
//
// Run under callgrind with --toggle-collect on each kernel and divide by the
// visit count printed here. g++ codegen, not rustc: read the deltas, and
// compare the plain absolute against Open's measured run::<4>.
#define main oracle_main
#include "lane_reuse.cpp"
#undef main
#include <cstring>

using W32 = std::uint32_t;
constexpr W32 TAG = 1u << 31, CUT0 = 1u << 29, LOW29 = (1u << 29) - 1;
constexpr W32 ESC = (1u << 29) - (1u << 21);
constexpr std::uint8_t LONGW = 255;

struct Tables {
    int m = 0, n = 0, bits = 1;
    W32 mask = 0, cmask = 0;
    vector<W32> edge;                 // as Open, plus cut bits for book*
    vector<std::uint8_t> lens;
    vector<array<Byte,16>> inl;       // inline words; LONG: (offset,len) in long_bytes
    vector<Byte> long_bytes;
    array<int,A> anchor{}, start_pos{};
};

Tables build(const Graph& g, bool cuts) {
    Tables t;
    t.m = g.m; t.n = int(g.text.size());
    while ((1 << t.bits) < g.m) ++t.bits;
    t.mask = (1u << t.bits) - 1;
    int C = int(g.dict.entries.size());
    t.cmask = (1u << (29 - t.bits)) - 1;
    assert(W32(C) <= t.cmask);
    t.lens.resize(C); t.inl.resize(C);
    for (int h = 0; h < C; ++h) {
        auto& b = g.dict.entries[h].bytes;
        // Entries are codes; a code's word is its bytes (Open's spelling).
        if (b.size() <= 16) {
            t.lens[h] = std::uint8_t(b.size());
            std::memcpy(t.inl[h].data(), b.data(), b.size());
        } else {
            t.lens[h] = LONGW;
            W32 off = W32(t.long_bytes.size()), len = W32(b.size());
            std::memcpy(t.inl[h].data(), &off, 4);
            std::memcpy(t.inl[h].data() + 4, &len, 4);
            t.long_bytes.insert(t.long_bytes.end(), b.begin(), b.end());
        }
    }
    t.edge.resize(g.m);
    for (int x = 0; x < g.m; ++x) {
        W32 e = (W32(g.dict.code[x]) << t.bits) | W32(g.f[x]);
        if (g.bar[x] >= 0) e |= TAG;
        if (cuts) for (int j : {0, 1}) if (g.cut[j][x]) e |= CUT0 << j;
        t.edge[x] = e;
    }
    // Segments write at their text offsets plus 16 bytes of padding per earlier
    // segment, so a 16-byte inline overcopy never lands in a neighbour.
    for (int a = 0; a < A; ++a) {
        t.anchor[a] = g.anchor[a];
        int before = 0;
        for (int b = 0; b < A; ++b) before += g.pos[g.anchor[b]] < g.pos[g.anchor[a]];
        t.start_pos[a] = g.pos[g.anchor[a]] + 16 * before;
    }
    return t;
}

struct Sink { std::uint64_t pubs = 0, acc = 0, visits = 0; };

// Emit one word at out+o; returns new o.
static inline int emit(const Tables& t, Byte* out, int o, W32 code) {
    std::uint8_t len = t.lens[code];
    if (__builtin_expect(len != LONGW, 1)) {
        std::memcpy(out + o, t.inl[code].data(), 16);
        return o + len;
    }
    W32 off, l;
    std::memcpy(&off, t.inl[code].data(), 4);
    std::memcpy(&l, t.inl[code].data() + 4, 4);
    std::memcpy(out + o, &t.long_bytes[off], l);
    return o + int(l);
}

template <int MODE>  // 0 plain, 1 book, 2 book_esc
__attribute__((noinline)) void kernel(const Tables& t, Byte* out, Sink& s) {
    const W32* E = t.edge.data();
    const int bits = t.bits;
    const W32 mask = t.mask, cmask = MODE ? t.cmask : ~0u;
    int j[K], o[K], seg[K], next = 0, live = 0;
    std::uint64_t hist[K] = {}, s0[K] = {}, s1[K] = {};
    std::uint64_t pubs = 0, acc = 0, visits = 0;
    // Each anchor's segment begins at the anchor row itself (Open: start() emits the
    // anchor's word, then walks until the next tagged row).
    auto begin = [&](int i) -> bool {
        while (next < A) {
            int a = next++;
            int x = t.anchor[a];
            W32 e = E[x] & ~TAG;
            o[i] = emit(t, out, t.start_pos[a], (e >> bits) & cmask);
            j[i] = int(e & mask);
            seg[i] = a; hist[i] = 0; s0[i] = s1[i] = 0;
            ++visits;
            if (!(E[j[i]] & TAG)) return true;
        }
        return false;
    };
    for (int i = 0; i < K; ++i) if (begin(i)) live = i + 1; else break;
    // Lockstep while four lanes are live; afterwards fewer lanes, same body.
    for (;;) {
        if (live == 0) break;
        W32 e[K], fold = 0;
        for (int i = 0; i < live; ++i) { e[i] = E[j[i]]; fold |= e[i]; }
        if (__builtin_expect(int(fold) < 0, 0)) {
            // A lane reached a tagged row: end its segment, restart it (cold).
            int w = 0;
            for (int i = 0; i < live; ++i) {
                if (e[i] & TAG) {
                    if (!begin(i)) continue;
                }
                j[w] = j[i]; o[w] = o[i]; seg[w] = seg[i];
                hist[w] = hist[i]; s0[w] = s0[i]; s1[w] = s1[i];
                ++w;
            }
            live = w;
            continue;
        }
        for (int i = 0; i < live; ++i) {
            W32 code = (e[i] >> bits) & cmask;
            if (MODE == 2 && __builtin_expect((e[i] & LOW29) >= ESC, 0)) acc += e[i];
            if (MODE) {
                std::uint64_t pk = std::uint64_t(e[i] & mask) | std::uint64_t(o[i] + t.lens[code]) << 32;
                W32 c = (e[i] >> 29) & 3;
                std::uint64_t h = (hist[i] << 2) | c;
                hist[i] = h;
                s0[i] = (c & 1) ? pk : s0[i];
                s1[i] = (c & 2) ? pk : s1[i];
                // Close a run with >= 2 ordinary visits since it opened (as packed_offer's
                // d >= 2): direction j cut now, not at the previous two visits.
                constexpr std::uint64_t MAGIC = [] {
                    std::uint64_t v = 0;
                    for (int q = 0; q < 64; ++q)
                        if ((q & 21) == 1 || (q & 42) == 2) v |= std::uint64_t(1) << q;
                    return v;
                }();
                if (__builtin_expect((MAGIC >> (h & 63)) & 1, 0)) {
                    ++pubs;
                    acc += s0[i] ^ s1[i];
                }
            }
            j[i] = int(e[i] & mask);
            o[i] = emit(t, out, o[i], code);
            ++visits;
        }
    }
    s.pubs += pubs; s.acc += acc; s.visits += visits;
}

#ifndef INBAND_NO_MAIN
int main(int argc, char** argv) {
    if (argc < 2) return 2;
    std::uint64_t M = 0, N = 0;
    Sink sp, sb, se;
    int blocks = 0;
    for (int i = 1; i < argc; ++i) {
        std::ifstream src(argv[i], std::ios::binary);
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
            Graph g(c);
            ++blocks;
            vector<Byte> out(g.text.size() + 16 * A + 4096);
            Tables tp = build(g, false), tb = build(g, true);
            kernel<0>(tp, out.data(), sp);
            auto check = [&](const char* what) {
                for (int a = 0; a < A; ++a) {
                    int p = g.pos[g.anchor[a]], q = int(g.text.size());
                    for (int b = 0; b < A; ++b) {
                        int r = g.pos[g.anchor[b]];
                        if (r > p && r < q) q = r;
                    }
                    if (std::memcmp(out.data() + tp.start_pos[a], g.text.data() + p, q - p))
                        throw std::runtime_error(what);
                }
            };
            check("plain kernel mismatch");
            std::fill(out.begin(), out.end(), 0);
            kernel<1>(tb, out.data(), sb);
            check("book kernel mismatch");
            kernel<2>(tb, out.data(), se);
            M += g.m; N += g.text.size();
        }
    }
    std::cout << "blocks " << blocks << " m " << M << " n " << N
              << " visits " << sp.visits << ' ' << sb.visits << ' ' << se.visits
              << " closing_cuts " << sb.pubs << " acc " << (sb.acc ^ se.acc) % 7 << '\n';
    return !blocks;
}
#endif

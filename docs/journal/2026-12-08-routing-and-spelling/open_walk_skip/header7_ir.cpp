// Instruction floor of the seven-slot shared-header edge layout (58da72a93, reread/cover)
// in a lean lane kernel: the same Open-shaped four-lane walk as inband_ir.cpp's `plain`,
// reading either 32-bit entries or packed groups (seven 16-bit cells + one 16-bit header
// per 16 bytes; cell bit 15 = escape to a full 32-bit entry; anchors forced to escape).
// Rows are named by physical cell index y = (G+1)*(x/G) + x%G, so the header is at y|G and no
// division happens in the walk (G = 7 by default; -DG=15 or -DG=31 for 32- or 64-byte groups). Run under Callgrind with --toggle-collect per kernel.
#define INBAND_NO_MAIN
#include "inband_ir.cpp"

struct Packed {
    vector<std::uint16_t> cell;  // 8 per group, slot 7 = header
    vector<W32> esc;
    int bits = 1;
    W32 mask = 0;
    array<int, A> anchor{};
    std::uint64_t escapes = 0;
};

#ifndef G
#define G 7
#endif
static_assert(((G + 1) & G) == 0, "G + 1 must be a power of two");
static inline int phys(int x) { return (G + 1) * (x / G) + x % G; }

Packed pack(const Tables& t) {
    Packed p;
    int M = phys(t.m - 1) + G + 1;
    while ((1 << p.bits) < M) ++p.bits;
    p.mask = (1u << p.bits) - 1;
    p.cell.assign(size_t(M) + G + 1, 0);
    vector<W32> v(t.m);
    for (int x = 0; x < t.m; ++x) {
        W32 e = t.edge[x];
        W32 code = (e & ~TAG) >> t.bits, succ = e & t.mask;
        assert((std::uint64_t(code) << p.bits) < (1ull << 31));
        v[x] = (code << p.bits) | W32(phys(int(succ))) | (e & TAG);
    }
    for (int g = 0; g * G < t.m; ++g) {
        int lo = g * G, hi = std::min(t.m, lo + G);
        // modal high key among untagged entries
        W32 best = 0; int bestc = -1;
        for (int i = lo; i < hi; ++i) {
            if (v[i] & TAG) continue;
            W32 k = v[i] >> 15; int c = 0;
            for (int j = lo; j < hi; ++j) c += !(v[j] & TAG) && (v[j] >> 15) == k;
            if (c > bestc) { bestc = c; best = k; }
        }
        assert(best < 0x10000);
        p.cell[size_t((G + 1) * g + G)] = std::uint16_t(best);
        for (int i = lo; i < hi; ++i) {
            int y = phys(i);
            if (!(v[i] & TAG) && (v[i] >> 15) == best) {
                p.cell[y] = std::uint16_t(v[i] & 0x7FFF);
            } else {
                assert(p.esc.size() < 0x8000);
                p.cell[y] = std::uint16_t(0x8000 | p.esc.size());
                p.esc.push_back(v[i]);
                ++p.escapes;
            }
        }
    }
    for (int a = 0; a < A; ++a) p.anchor[a] = phys(t.anchor[a]);
    return p;
}

static inline W32 load(const Packed& p, int y) {
    std::uint16_t c = p.cell[y];
    if (__builtin_expect(c >> 15, 0)) return p.esc[c & 0x7FFF];
    return (W32(p.cell[y | G]) << 15) | c;
}

__attribute__((noinline)) void kernel_packed(const Tables& t, const Packed& P, Byte* out, Sink& s) {
    const int bits = P.bits;
    const W32 mask = P.mask;
    int j[K], o[K], next = 0, live = 0;
    std::uint64_t visits = 0;
    auto begin = [&](int i) -> bool {
        while (next < A) {
            int a = next++;
            W32 e = load(P, P.anchor[a]) & ~TAG;
            o[i] = emit(t, out, t.start_pos[a], e >> bits);
            j[i] = int(e & mask);
            ++visits;
            if (!(load(P, j[i]) & TAG)) return true;
        }
        return false;
    };
    for (int i = 0; i < K; ++i) if (begin(i)) live = i + 1; else break;
    for (;;) {
        if (live == 0) break;
        W32 e[K], fold = 0;
        for (int i = 0; i < live; ++i) { e[i] = load(P, j[i]); fold |= e[i]; }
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

int main(int argc, char** argv) {
    if (argc < 2) return 2;
    Sink sp, sh;
    std::uint64_t M = 0, esc = 0, plain_bytes = 0, packed_bytes = 0;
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
            Tables tp = build(g, false);
            Packed P = pack(tp);
            vector<Byte> out(g.text.size() + 16 * A + 4096);
            kernel<0>(tp, out.data(), sp);
            vector<Byte> out2(out.size());
            kernel_packed(tp, P, out2.data(), sh);
            for (int a = 0; a < A; ++a) {
                int p0 = g.pos[g.anchor[a]], q = int(g.text.size());
                for (int b = 0; b < A; ++b) { int r = g.pos[g.anchor[b]]; if (r > p0 && r < q) q = r; }
                if (std::memcmp(out2.data() + tp.start_pos[a], g.text.data() + p0, q - p0))
                    throw std::runtime_error("packed kernel mismatch");
            }
            M += g.m; esc += P.escapes;
            plain_bytes += 4ull * g.m; packed_bytes += 2ull * P.cell.size() + 4ull * P.esc.size();
        }
    }
    std::cout << "blocks " << blocks << " m " << M << " visits " << sp.visits << ' ' << sh.visits
              << " escapes " << esc << " (" << double(esc) / M << ") bytes " << plain_bytes << " -> "
              << packed_bytes << '\n';
    return !blocks;
}

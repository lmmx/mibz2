// Cliff curve: how many cache fills Open's walk pays as a function of the
// bytes each retained edge occupies, on the same graph and the same visit order.
//
// The walk is modelled on the Graph of lane_reuse.cpp (Open's retained rows,
// successors f, codes and anchors, replayed independently from the column).
// Four lanes take the 16 anchor segments in text order, one visit each in
// turn; a lane that finishes takes the next untaken segment. Each visit
// touches three streams, as Open's run::<4> does:
//   edge   the line holding x's edge at byte floor(x * b), b bytes per edge;
//   word   the code's 16-byte inline record (or its LONG bytes);
//   output the lane's slab cursor, one write-allocate per new 64-byte line.
// The "L" arm numbers retained rows by (L letter, row), the band writer's other
// name that needs no map; it tests whether that order is more local.
// Strip-coded arms ("s") store one record per piece of good gaps instead of
// one per row; see the comment at the piece computation.
// Only b changes between arms, so the curve isolates the size of the random set.
// A set-associative LRU cache of size S and ways W is simulated per block,
// cold at the start of the walk (wiring before the walk is not modelled).
#define main lane_main
#include "lane_reuse.cpp"
#undef main
#include <cstdio>

struct Cache {
    int sets, ways; std::uint64_t clock = 0;
    vector<std::uint64_t> tag, stamp;
    Cache(long size, int w) : sets(int(size / 64 / w)), ways(w),
        tag(size_t(sets) * w, ~0ULL), stamp(size_t(sets) * w, 0) {}
    bool miss(std::uint64_t addr) {
        std::uint64_t line = addr >> 6; int s = int(line % sets);
        auto* t = &tag[size_t(s) * ways]; auto* st = &stamp[size_t(s) * ways];
        ++clock; int victim = 0;
        for (int i = 0; i < ways; ++i) {
            if (t[i] == line) { st[i] = clock; return false; }
            if (st[i] < st[victim]) victim = i;
        }
        t[victim] = line; st[victim] = clock; return true;
    }
};

constexpr double BYTES[] = {4.0, 3.0, 2.38, 2.0, 1.5, 1.0, 4.0, 2.38, 4.0};
constexpr int NB = 9;  // 6-7: strip-coded (one record per piece); 8: L-order names
constexpr bool STRIP[] = {0, 0, 0, 0, 0, 0, 1, 1, 0};
constexpr bool LNAME[] = {0, 0, 0, 0, 0, 0, 0, 0, 1};
struct Size { long bytes; int ways; const char* name; };
constexpr Size SIZES[] = {{262144, 4, "256K"}, {524288, 8, "512K"},
                          {1048576, 16, "1M"}, {2097152, 16, "2M"}};
constexpr int NS = 4;

struct Totals { std::uint64_t edge = 0, all = 0; };

int main(int argc, char** argv) {
    if (argc < 2) return 2;
    static Totals tot[NS][NB];
    std::uint64_t visits = 0, blocks = 0, mm = 0, codes = 0, dict_bytes = 0, pieces = 0;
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
            ++blocks; mm += g.m; codes += g.dict.entries.size();
            for (auto& e : g.dict.entries) dict_bytes += e.bytes.size() > 16 ? e.bytes.size() : 16;
            // segments in text order
            vector<int> seg(g.anchor.begin(), g.anchor.end());
            std::sort(seg.begin(), seg.end(), [&](int a, int b) { return g.pos[a] < g.pos[b]; });
            // visit order (lane-interleaved), recorded once and replayed per arm
            vector<int> order; order.reserve(g.m);
            vector<int> lane_of; lane_of.reserve(g.m);
            {
                int next = 0; array<int, K> x{}, live{};
                for (int l = 0; l < K; ++l) { x[l] = seg[next++]; live[l] = 1; }
                int alive = K;
                while (alive) {
                    for (int l = 0; l < K; ++l) {
                        if (!live[l]) continue;
                        order.push_back(x[l]); lane_of.push_back(l);
                        int y = g.f[x[l]];
                        if (g.bar[y] >= 0) {               // reached the next anchor
                            if (next < A) x[l] = seg[next++];
                            else { live[l] = 0; --alive; }
                        } else x[l] = y;
                    }
                }
                assert(int(order.size()) == g.m);
            }
            // Strip coding: x shares its lower neighbour's record when the two are a
            // good gap (adjacent successors, same code, neither an anchor). Pieces are
            // maximal runs of good gaps; a visit reads a bitmap word, a per-512-row
            // count and the piece's record.
            vector<int> piece(g.m);
            {
                int p = -1;
                for (int x = 0; x < g.m; ++x) {
                    bool join = x > 0 && g.f[x] == g.f[x - 1] + 1 && g.dict.code[x] == g.dict.code[x - 1]
                                && g.bar[x] < 0 && g.bar[x - 1] < 0
                                && g.bar[g.f[x]] < 0 && g.bar[g.f[x - 1]] < 0;
                    if (!join) ++p;
                    piece[x] = p;
                }
                pieces += p + 1;
                // one concrete piece of width >= 4, from the first block
                static bool shown = false;
                for (int x = 0; !shown && x + 3 < g.m; ++x)
                    if (piece[x + 3] == piece[x] && (x == 0 || piece[x - 1] != piece[x])
                        && g.dict.entries[g.dict.code[x]].bytes.size() >= 4) {
                        shown = true;
                        auto& w = g.dict.entries[g.dict.code[x]].bytes;
                        std::printf("example piece: retained ranks %d..%d -> successors %d..%d, code %d, word \"",
                                    x, x + 3, g.f[x], g.f[x + 3], g.dict.code[x]);
                        for (Byte ch : w) std::printf(ch >= 32 && ch < 127 ? "%c" : "\\x%02x", ch);
                        std::printf("\" (%zu bytes); text positions %d %d %d %d\n", w.size(),
                                    g.pos[x], g.pos[x + 1], g.pos[x + 2], g.pos[x + 3]);
                    }
            }
            // The band writer's other free name: number retained rows by (L letter, row)
            // instead of by row. L[row of x] is the text letter before x's visit.
            vector<int> lname(g.m);
            {
                int n = int(g.text.size());
                vector<int> idx(g.m); std::iota(idx.begin(), idx.end(), 0);
                auto lett = [&](int x) { return g.text[(g.pos[x] + n - 1) % n]; };
                std::stable_sort(idx.begin(), idx.end(), [&](int a, int b) { return lett(a) < lett(b); });
                for (int k = 0; k < g.m; ++k) lname[idx[k]] = k;
            }
            visits += order.size();
            for (int s = 0; s < NS; ++s) for (int b = 0; b < NB; ++b) {
                Cache cache(SIZES[s].bytes, SIZES[s].ways);
                const std::uint64_t D = 1ULL << 32, Lg = 2ULL << 32, O = 3ULL << 32;
                array<std::uint64_t, K> cursor{};
                array<int, K> cur_seg{}; for (int l = 0; l < K; ++l) cur_seg[l] = -1;
                std::uint64_t e = 0, all = 0;
                for (size_t v = 0; v < order.size(); ++v) {
                    int x = order[v], l = lane_of[v];
                    if (g.bar[x] >= 0) cursor[l] = O + std::uint64_t(g.pos[x]);
                    bool m1;
                    if (STRIP[b]) {
                        const std::uint64_t BM = 4ULL << 32, RC = 5ULL << 32;
                        all += cache.miss(BM + std::uint64_t(x / 8)) + cache.miss(RC + std::uint64_t(x / 512) * 4);
                        m1 = cache.miss(std::uint64_t(double(piece[x]) * BYTES[b]));
                    } else m1 = cache.miss(std::uint64_t(double(LNAME[b] ? lname[x] : x) * BYTES[b]));
                    e += m1; all += m1;
                    int h = g.dict.code[x];
                    auto& ent = g.dict.entries[h];
                    if (ent.bytes.size() <= 16) all += cache.miss(D + std::uint64_t(h) * 16);
                    else for (std::uint64_t a = Lg + ent.off; a < Lg + ent.off + ent.bytes.size(); a += 64)
                        all += cache.miss(a);
                    std::uint64_t end = cursor[l] + g.len[x];
                    for (std::uint64_t a = (cursor[l] + 63) & ~63ULL; a < end; a += 64) all += cache.miss(a);
                    cursor[l] = end;
                }
                tot[s][b].edge += e; tot[s][b].all += all;
            }
        }
    }
    std::printf("blocks %llu, retained visits %llu (mean m %.0f), pieces %llu (%.4f of m), codes %llu, mean word-table bytes %.0f\n",
        (unsigned long long)blocks, (unsigned long long)visits, double(mm) / blocks,
        (unsigned long long)pieces, double(pieces) / mm,
        (unsigned long long)codes, double(dict_bytes) / blocks);
    std::printf("%-6s %-6s %14s %14s %12s %12s\n", "cache", "B/edge", "edge fills", "all fills",
                "edge/visit", "all/visit");
    for (int s = 0; s < NS; ++s) for (int b = 0; b < NB; ++b)
        std::printf("%-6s %-5.2f%s %14llu %14llu %12.4f %12.4f\n", SIZES[s].name, BYTES[b], STRIP[b] ? "s" : LNAME[b] ? "L" : " ",
            (unsigned long long)tot[s][b].edge, (unsigned long long)tot[s][b].all,
            double(tot[s][b].edge) / visits, double(tot[s][b].all) / visits);
    return !blocks;
}

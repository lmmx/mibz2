// Price Seat B's encoded-length rank fold (exchange, 10 Dec 22:23) in release-shaped code.
// The residual tables come from the unchanged Open edge/word oracle (lane_reuse.cpp, which
// keeps its assertions). The fold itself is one noinline function with no assertions, so
// Callgrind can count it alone: --toggle-collect=fold_encoded*.
// Inputs to the fold, as Open would hold them: successor f[x] (u32), dictionary code per row
// (u32) and the dictionary's word lengths (u32), plus a ruler bitmap. Output per ruler: next
// ruler and encoded segment length. Checked against a direct walk on every block.
#define main lane_oracle_main
#include "lane_reuse.cpp"
#undef main
#include <cstdint>

struct Fold { uint32_t next, len; };

__attribute__((noinline)) void fold_encoded(int m, const uint32_t* f, const uint32_t* code,
        const uint32_t* dlen, const uint8_t* ruler, const uint32_t* marks, int k, Fold* H) {
    for (int x = 0; x < m; ++x) {
        if (ruler[x]) continue;
        uint32_t n = f[x], l = dlen[code[x]];
        while (!ruler[n] && n < uint32_t(x)) { Fold z = H[n]; l += z.len; n = z.next; }
        H[x] = {n, l};
    }
    for (int i = 0; i < k; ++i) {
        uint32_t x = marks[i], n = f[x], l = dlen[code[x]];
        while (!ruler[n]) { Fold z = H[n]; l += z.len; n = z.next; }
        H[x] = {n, l};
    }
}

// Shared row loop only: what a fused fold would get from wiring for free (the row visit, the
// successor and the length), plus the record store. fold_encoded minus this is the marginal
// work of absorbing summaries, i.e. the floor of a fold fused into an existing row pass.
__attribute__((noinline)) void fold_baseline(int m, const uint32_t* f, const uint32_t* code,
        const uint32_t* dlen, const uint8_t* ruler, Fold* H) {
    for (int x = 0; x < m; ++x) {
        if (ruler[x]) continue;
        H[x] = {f[x], dlen[code[x]]};
    }
}

int main(int argc, char** argv) {
    long long blocks = 0, rows = 0;
    std::cout << "block,m,k,checked_rulers\n";
    for (int file = 1; file < argc; ++file) {
        std::ifstream input(argv[file], std::ios::binary);
        if (!input) return 2;
        vector<Byte> data((std::istreambuf_iterator<char>(input)), {});
        Reader in{data, 0}; std::uint64_t magic = 0;
        while (in.bit + 48 < data.size() * 8) {
            magic = ((magic << 1) | in.read(1)) & 0xffffffffffffULL;
            if (magic != 0x314159265359ULL) continue;
            Column col;
            try { col = unpack(in); } catch (Incomplete&) { break; }
            magic = 0;
            if (col.n < 65536) continue;
            Graph g(col);
            vector<uint32_t> f(g.m), code(g.m), dlen;
            for (auto& e : g.dict.entries) dlen.push_back(e.bytes.size());
            for (int x = 0; x < g.m; ++x) {
                f[x] = g.f[x]; code[x] = g.dict.code[x];
                assert(dlen[code[x]] == uint32_t(g.len[x]));
            }
            int only = getenv("FOLD_K") ? atoi(getenv("FOLD_K")) : 0;
            for (int k : {16, 64}) {
                if (only && k != only) continue;
                vector<uint8_t> ruler(g.m);
                vector<uint32_t> marks(k);
                for (int i = 0; i < k; ++i) { marks[i] = (g.mark + i * (long long)g.m / k) % g.m; ruler[marks[i]] = 1; }
                vector<Fold> H(g.m);
                if (getenv("FOLD_BASELINE")) { vector<Fold> B(g.m); fold_baseline(g.m, f.data(), code.data(), dlen.data(), ruler.data(), B.data()); }
                fold_encoded(g.m, f.data(), code.data(), dlen.data(), ruler.data(), marks.data(), k, H.data());
                int checked = 0;
                for (uint32_t s : marks) {          // direct walk reference
                    uint32_t x = f[s], l = g.len[s];
                    while (!ruler[x]) { l += g.len[x]; x = f[x]; }
                    assert(H[s].next == x && H[s].len == l);
                    ++checked;
                }
                std::cout << blocks << ',' << g.m << ',' << k << ',' << checked << '\n';
            }
            ++blocks; rows += g.m;
        }
    }
    std::cerr << "blocks " << blocks << " rows " << rows << '\n';
    return blocks ? 0 : 1;
}

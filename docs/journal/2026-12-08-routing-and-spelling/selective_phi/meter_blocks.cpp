// T111 count-only adapter for validated, primitive benchmark blocks.
// Compile with the temporary observer header and the existing census parser.
#include <bzip_column.hpp>
#include <gapcontract.hpp>
#include <numeric>

int main(int argc, char** argv) try {
    if (argc < 2) throw std::runtime_error("supply input windows");
    std::cout << "file\tbit\tn\tdecoded\tr\tb\ts\tG\tg\tP\tI\tJ\tZ\tR\tA\tV\tW\tmerges"
                 "\tC\timmediate\tretire\tM\tK\tri\n";
    for (int k = 1; k < argc; ++k) {
        std::ifstream stream(argv[k],std::ios::binary);
        if (!stream) throw std::runtime_error("window read failed");
        std::vector<Byte> buf((std::istreambuf_iterator<char>(stream)),{});
        Reader in{buf,0};
        std::uint64_t window = 0;
        while (in.bit + 48 < 8 * buf.size()) {
            window = ((window << 1) | in.read(1)) & 0xffffffffffffULL;
            if (window != 0x314159265359ULL) continue;
            auto offset = in.bit - 48;
            Column col;
            try { col = unpack(in); }
            catch (Incomplete&) { break; }
            window = 0;
            if (col.n < 65536) continue; // same encoded-size filter as wiki.cpp
            if (col.primary >= col.n) throw std::runtime_error("bad primary");
            auto decoded = checked_bytes(col);
            std::vector<std::array<long long,3>> strips;
            int gcd = 0;
            for (auto const& run : col.runs) {
                gcd = std::gcd(gcd,run.len);
                strips.push_back({run.dest,run.source,run.len});
            }
            if (gcd != 1) throw std::runtime_error("reduce periodic inputs first");
            auto g = gap_contract(strips);
            auto const& m = g.ports;
            if (g.ties != g.b+g.s || g.completed != g.s || m.P+m.I != g.strict ||
                m.merges() < 0 || m.internal(g.b)+m.factors()+g.s != g.strict+g.ties)
                throw std::runtime_error("inconsistent scalar counts");
            std::cout << k << '\t' << offset << '\t' << col.n << '\t' << decoded;
            for (auto v : {g.r,g.b,g.s,g.ties+g.strict,m.initial,m.P,m.I,m.J,m.Z,m.R,
                           m.actions(g.b),m.split_retire,m.split_zip,m.merges(),
                           m.crossings,m.immediate(g.b),m.retire,m.internal(g.b),
                           m.factors(),m.ri})
                std::cout << '\t' << v;
            std::cout << '\n';
        }
    }
} catch (std::exception const& e) {
    std::cerr << e.what() << '\n';
    return 1;
}

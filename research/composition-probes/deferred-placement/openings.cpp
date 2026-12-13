// Export only the starting row of each pair. No alternate stream as input.
#include "switches.hpp"
using namespace switches;

int main(int argc, char** argv) {
    assert(argc == 2);
    Hidden h, again;
    Render r;
    u large = 0, shorts = 0, mass = 0;
    std::cout << "block\tfirst_rows\n";
    each(argv[1], [&](u id, const Block& z, const Lap& lap, const Bytes&) {
        auto side = h.project(z, z.symbol, 96, false);
        assert(again.project(z, h.known, 96, false) == Bytes(side.size(), 0));
        assert(again.pairs == h.pairs && again.known == h.known);
        if (z.n <= 450000) {
            assert(side.empty());
            return;
        }
        large++;
        assert(side.size() == 96);
        r.make(z.used, z.p, again.known, again.pairs);
        assert(r.slices.size() == 193);
        shorts += r.shorts;
        mass += r.shortmass;
        Tape pos;
        r.take(side, lap.decoded, z.crc, pos);
        std::cout << id;
        for (u j = 0; j < 96; ++j) std::cout << (j ? ',' : '\t') << again.pairs[j].x;
        std::cout << '\n';
    });
    assert(large == 233 && shorts == 4136 && mass == 49260);
}

// Extract I's LF program. This is outside all reader timings.
#include "research/synthesis/closing/close.hpp"

using namespace closing;

static void put(uint32_t x) {
    for (int i = 0; i != 4; ++i) std::cout.put(char((x >> (8*i)) & 255));
}

static void bytes(const Bytes& v) {
    std::cout.write(reinterpret_cast<const char*>(v.data()), v.size());
}

int main(int argc, char** argv) {
    assert(argc == 2);
    std::ios::sync_with_stdio(false);
    for (int b = 0; b != 431; ++b) {
        const auto file = diag::stem(argv[1], b);
        const auto c = diag::read(file);
        GraphInput a;
        a.load(c);
        closing::Reader r(a);
        r.run<false>();
        auto& p = r.p;
        auto decoded = diag::file(file + ".block");
        decoded.erase(decoded.begin(), decoded.begin()+4);
        assert(p.route.size() < 131072 && p.spell.size() < 32768);
        put(b);
        put(c.n);
        put(p.start);
        put(p.route.size());
        put(p.spell.size());
        put(diag::crc(decoded));
        for (auto s : p.route) {
            assert(size_t(s.next)<p.route.size() && size_t(s.record)<p.spell.size());
            put(s.next);
            put(s.record);
        }
        for (auto& word : p.spell) {
            assert(!word.empty() && word.size() <= 255);
            std::cout.put(char(word.size()));
        }
        for (auto& word : p.spell) bytes(word);
        bytes(p.raw(c.n));
    }
    std::cout.flush();
    assert(std::cout.good());
}

#include "colour_table.hpp"
using namespace colour;
template <u K, u p, u h>
void test(u block, const colour::Source &g, const Delivery &d, const Bytes &oracle) {
    Compact c(g, K, p, h);
    c.build(block);
    auto seed = c.starts<K>(), x = seed;
    Bytes used(1u << p), pages(1u << (p - 10)), lines(1u << (p - 4));
    for (u i = 0; i < d.m; i++) {
        auto &v = x[i % K];
        assert(!used[v]++ && v == c.location[g.id[d.cursor[i]]]);
        pages[v >> 10] = lines[v >> 4] = 1;
        u y = c.memory[v];
        auto got = colour::decode(unpack<p, h>(v, y));
        u z = d.cursor[i];
        auto ref = reorder::decode(d.s[z / 16], z % 16);
        assert(got.d == ref.d && got.high(got.d) == ref.high(ref.d));
        v = y & c.mask;
    }
    for (u j = 0; j < K; j++)
        assert(x[(d.m + j) % K] == seed[j]);
    auto list = seed;
    Bytes out(oracle.size() + 67, 0xad);
    auto len = deliver32<K, p, h>(c.memory.data(), d.m, list, out.data());
    assert(list == x && len == oracle.size() &&
           std::equal(oracle.begin(), oracle.end(), out.begin()));
    u crc = ~0u;
    for (u i = 0; i < len; i++)
        crc = feed(crc, out[i]);
    assert(~crc == d.expected);
    for (u i = len + 3; i < out.size(); i++)
        assert(out[i] == 0xad);
    std::cout << block << ' ' << d.m << ' ' << K << ' ' << p << ' ' << h << ' ' << c.radius
              << ' ' << c.cap << ' ' << c.peak << ' ' << c.initial << ' ' << c.moves << ' '
              << c.trials << ' ' << c.attempt << ' ' << c.reads << ' '
              << std::count(pages.begin(), pages.end(), 1) << ' '
              << std::count(lines.begin(), lines.end(), 1) << '\n';
}
int main(int argc, char **argv) {
    assert(argc == 3 || argc == 5);
    std::ifstream input(argv[1], std::ios::binary), answer(argv[2], std::ios::binary);
    Delivery d;
    Demand a;
    wide full = 0;
    std::cout
        << "block m k p h radius cap peak excess moves trials retries reads pages lines\n";
    for (u i = 0; i < 431; i++) {
        d.load(input, i);
        a.derive(d, d.ticks);
        Bytes oracle(a.output.size());
        answer.read((char *)oracle.data(), oracle.size());
        assert(answer && oracle == a.output);
        if (argc == 5 && (i < u(atoi(argv[3])) || i >= u(atoi(argv[4]))))
            continue;
        colour::Source g(d.s, d.n, d.primary);
        assert(g.slot.size() == d.m);
        test<1, 19, 2>(i, g, d, oracle);
        test<2, 19, 2>(i, g, d, oracle);
        test<4, 19, 2>(i, g, d, oracle);
        test<8, 19, 2>(i, g, d, oracle);
        test<16, 19, 2>(i, g, d, oracle);
        test<2, 20, 2>(i, g, d, oracle);
        test<2, 19, 4>(i, g, d, oracle);
        full += room::consume(oracle);
        if (i % 50 == 0)
            std::cerr << i << '\n';
    }
    assert(input.peek() == EOF && answer.peek() == EOF);
    if (argc == 3)
        assert(full * 4 == 2207528678264994632ULL);
    std::cerr << "fold " << full * 4 << '\n';
}

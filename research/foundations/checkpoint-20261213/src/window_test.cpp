#include "windows.hpp"
using namespace windows;
template <u K> wide run(u block, const Delivery &d, Arena &arena, const Bytes &expected) {
    Write<K> w(d.s, d.n, d.primary);
    w.scan();
    w.write(arena.s);
    auto stats = verify(w, arena.s, d);
    auto x = w.initial;
    Bytes output(expected.size() + 67, 0xad);
    u used = deliver<K, Overlap>(arena.s, d.m, x, output.data());
    assert(used == expected.size() &&
           std::equal(expected.begin(), expected.end(), output.begin()));
    for (u j = used + 3; j < output.size(); j++)
        assert(output[j] == 0xad);
    for (u j = 0; j < K; j++)
        assert(x[(d.m + j) % K] == w.initial[j]);
    output.resize(used);
    u crc = ~0u;
    for (b v : output)
        crc = feed(crc, v);
    assert(~crc == d.expected);
    std::cout << block << ' ' << K << ' ' << d.m << ' ' << d.active << ' ' << w.physical << ' '
              << w.focus << ' ' << stats.alias << ' ' << stats.initial << ' ' << stats.logical
              << ' ' << stats.base << ' ' << stats.pages << ' ' << stats.extra << '\n';
    return room::consume(output);
}
int main(int argc, char **argv) {
    assert(argc == 3 || argc == 5);
    std::ifstream input(argv[1], std::ios::binary), out(argv[2], std::ios::binary);
    Delivery d;
    Arena arena;
    Demand a;
    wide total = 0;
    std::cout << "block k visits active written front alias starts virtual_lines old_pages "
                 "physical_pages virtual_pages\n";
    for (u j = 0; j < 431; j++) {
        d.load(input, j);
        a.derive(d, d.ticks);
        Bytes truth(a.output.size());
        out.read((char *)truth.data(), truth.size());
        assert(out && truth == a.output);
        if (argc == 5 && (j < u(atoi(argv[3])) || j >= u(atoi(argv[4]))))
            continue;
        auto fold = run<1>(j, d, arena, truth);
        assert(run<2>(j, d, arena, truth) == fold);
        assert(run<4>(j, d, arena, truth) == fold);
        assert(run<8>(j, d, arena, truth) == fold);
        assert(run<16>(j, d, arena, truth) == fold);
        total += fold;
        if (j % 20 == 0)
            std::cerr << j << '\n';
    }
    assert(input.peek() == EOF && out.peek() == EOF);
    if (argc == 3)
        assert(total * 4 == 2207528678264994632ULL);
    std::cerr << "fold " << total * 4 << '\n';
}

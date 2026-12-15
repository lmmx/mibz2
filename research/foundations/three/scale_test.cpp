#include "scale.hpp"
using namespace scale;
template <u K, u p>
void check(const Names<p> &a, const Delivery &d, const Bytes &expected, V<u> &memory) {
    a.template write<K>(memory.data());
    auto seed = a.template initials<K>(), state = seed;
    // Check the lane semantics and the early availability before *any*
    // response from this group for all but the last arrival in it.
    for (u i = 0; i < d.m; i++) {
        auto z = state[i % K];
        u j = a.g.id[d.cursor[i]], v = a.g.id[d.cursor[(i + 1) % d.m]];
        assert(z == a.z[j]);
        if (i % K + 1 < K)
            assert(convert(z, state[i % K + 1]) == a.g.code[j]);
        else if (K > 1)
            assert(state[0] == a.z[v]);
        state[i % K] = memory[z & a.mask];
        assert(state[i % K] == a.z[a.g.id[d.cursor[(i + K) % d.m]]]);
    }
    Bytes out(expected.size() + 67, 0xad);
    auto x = seed;
    auto len = send<K, p>(memory.data(), d.m, x, out.data());
    assert(len == expected.size() && x == state);
    for (u j = 0; j < K; j++)
        assert(seed[j] == x[(d.m + j) % K]);
    assert(std::equal(expected.begin(), expected.end(), out.begin()));
    u crc = ~0u;
    for (u i = 0; i < len; i++)
        crc = feed(crc, out[i]);
    assert(~crc == d.expected);
    for (u i = len + 3; i < out.size(); i++)
        assert(out[i] == 0xad);
}
int main(int argc, char **argv) {
    assert(argc == 3 || argc == 5);
    std::ifstream input(argv[1], std::ios::binary), answer(argv[2], std::ios::binary);
    Delivery d;
    Demand a;
    wide full = 0;
    std::cout << "block m p trials peak used pages lines narrowpeak narrowviolations\n";
    V<u> memory(1u << 20);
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
        Names<20> s(g);
        s.build(i);
        s.verify();
        check<1>(s, d, oracle, memory);
        check<2>(s, d, oracle, memory);
        check<4>(s, d, oracle, memory);
        check<8>(s, d, oracle, memory);
        check<16>(s, d, oracle, memory);
        Bytes pages(1024), lines(65536), cells(32768);
        for (auto x : s.z) {
            auto v = x & s.mask;
            cells[v >> 5] = pages[v >> 10] = lines[v >> 4] = 1;
        }
        Names<19> small(g);
        small.start(i, 0);
        for (u j : {1, 2, 4, 8})
            small.step(j);
        if (small.assign())
            small.verify();
        auto total = [](const auto &v) { return std::count(v.begin(), v.end(), 1); };
        std::cout << i << ' ' << d.m << " 20 " << s.trials << ' ' << s.peak << ' '
                  << total(cells) << ' ' << total(pages) << ' ' << total(lines) << ' '
                  << small.peak << ' ' << small.excess << '\n';
        full += room::consume(oracle);
        if (i % 50 == 0)
            std::cerr << i << '\n';
    }
    assert(input.peek() == EOF && answer.peek() == EOF);
    if (argc == 3)
        assert(full * 4 == 2207528678264994632ULL);
    std::cerr << "fold " << full * 4 << '\n';
}

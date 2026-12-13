#include "triples.hpp"
using namespace triples;
template <u K>
void test(const colour::Source &g, const Selector &s, const Bytes &expected, V<u> &memory) {
    for (u i = 0; i < s.m; i++) {
        u dst = i;
        for (u j = 0; j < K; j++)
            dst = g.P[dst];
        u target = s.X[dst] | (g.code[i] << 21);
        memory[s.X[i]] = target;
        assert(unpack(s.X[i], s.X[g.P[i]], target) == g.code[i]);
    }
    Starts<K> seed{};
    for (u j = 0, x = g.primary; j < K; j++, x = g.P[x])
        seed[j] = s.X[x];
    auto x = seed;
    Bytes out(expected.size() + 67, 0xad);
    u length = send<K>(memory.data(), s.m, x, out.data());
    for (u j = 0; j < K; j++)
        assert(x[(s.m + j) % K] == seed[j]);
    assert(length == expected.size() &&
           std::equal(expected.begin(), expected.end(), out.begin()));
    for (u j = length + 3; j < out.size(); j++)
        assert(out[j] == 0xad);
}
void emit(const Selector &s, const char *key, u i) {
    std::cout << key << ' ' << i << ' ' << s.m << ' ' << s.start << ' ' << s.steps << ' '
              << s.fails << ' ' << s.joins << ' ' << s.closures << ' ' << s.peak << ' '
              << s.offers << ' ' << s.restart << '\n';
}
void overlaps() {
    for (u m = 6; m <= 15; m++) {
        V<u> p(m), d(m);
        for (u i = 0; i < m; i++)
            p[i] = (i + 1) % m;
        Selector s(p, d, 0, false);
        for (u j = 0; j < 8; j++) {
            for (u i = 0; i < m; i++)
                s.controls[i] = s.draw();
            for (u a = 0; a < m; a++)
                for (u b = 0; b < m; b++) {
                    if (a == b)
                        continue;
                    d[a] ^= s.triple(a) ^ s.triple(b);
                    assert(s.triple(a) == s.triple(b));
                    V<u> known(m, hole);
                    for (u i : {b, p[b], p[p[b]]})
                        known[i] = s.controls[i];
                    for (u i : {a, p[a], p[p[a]]})
                        known[i] = hole;
                    s.recover(a, b, known);
                    for (u i : {a, p[a], p[p[a]]})
                        assert(known[i] == s.controls[i]);
                }
        }
    }
}
int main(int argc, char **argv) {
    assert(argc == 3 || argc == 5);
    overlaps();
    std::cout << "family block m initial steps fails both_neighbours both_fail peak offers "
                 "restarts\n";
    for (u n : {6, 7, 8, 9, 11, 15, 16, 17, 257, 2048, 16384, 310689}) {
        V<u> P(n), D(n);
        for (u i = 0; i < n; i++)
            P[i] = (i + 1) % n;
        for (u i = 0; i < 4; i++) {
            for (u j = 0; j < n; j++)
                D[j] = i == 0   ? 0
                       : i == 1 ? (j % 2 ? 0 : full - 1)
                       : i == 2 ? j
                                : u(mix(j)) & (full - 1);
            Selector s(P, D, wide(i) << 32, true);
            s.run();
            emit(s, "art", i);
        }
    }
    std::ifstream input(argv[1], std::ios::binary), answer(argv[2], std::ios::binary);
    Delivery d;
    Demand a;
    V<u> memory(full);
    wide fold = 0;
    for (u i = 0; i < 431; i++) {
        d.load(input, i);
        a.derive(d, d.ticks);
        Bytes truth(a.output.size());
        answer.read((char *)truth.data(), truth.size());
        assert(answer && truth == a.output);
        if (argc == 5 && (i < u(atoi(argv[3])) || i >= u(atoi(argv[4]))))
            continue;
        colour::Source g(d.s, d.n, d.primary);
        assert(g.P.size() == d.m && d.m <= 310689);
        auto dlt = displacements(g);
        Selector s(g.P, dlt, wide(i) << 32, true);
        s.run();
        test<1>(g, s, truth, memory);
        test<2>(g, s, truth, memory);
        test<4>(g, s, truth, memory);
        test<8>(g, s, truth, memory);
        test<16>(g, s, truth, memory);
        emit(s, "pin", i);
        fold += room::consume(truth);
        if (i % 50 == 0)
            std::cerr << i << '\n';
    }
    assert(input.peek() == EOF && answer.peek() == EOF);
    if (argc == 3)
        assert(fold * 4 == 2207528678264994632ULL);
    std::cerr << "fold " << fold * 4 << '\n';
}

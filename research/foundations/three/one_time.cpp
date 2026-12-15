#include "scale.hpp"
#include <ctime>
using namespace scale;

static wide clock_ns(clockid_t tick = CLOCK_THREAD_CPUTIME_ID) {
    timespec v{};
    assert(!clock_gettime(tick, &v));
    return wide(v.tv_sec) * 1000000000 + v.tv_nsec;
}
template <u K>
void cost(const colour::Source &g, u bid, u rotate, const Bytes &expected, u rounds) {
    u n = g.P.size();
    auto start = clock_ns();
    V<wide> rank(n);
    for (u i = 0; i < n; i++) {
        u v = g.P[i];
        for (u j = 1; j < K; j++)
            v = g.P[v];
        rank[i] = (wide(g.code[i]) << 32) | v;
    }
    Starts<K> ord{};
    for (u j = 0, i = g.primary; j < K; j++, i = g.P[i])
        ord[j] = i;
    wide prepV = clock_ns() - start;
    start = clock_ns();
    Compact x(g, K, 19, 2);
    x.build(bid);
    auto xseed = x.starts<K>();
    wide prepX = clock_ns() - start;
    start = clock_ns();
    Names<20> adj(g);
    adj.build(bid);
    V<u> arithmetic(1u << 20);
    adj.write<K>(arithmetic.data());
    auto aseed = adj.initials<K>();
    wide prepS = clock_ns() - start;
    V<wide> twin(1u << 19);
    for (u i = 0; i < n; i++)
        twin[x.location[i]] = (wide(g.code[i]) << 32) | x.location[x.power[i]];
    Bytes out(expected.size() + 67);
    u seq = 0;
    constexpr u base[3][4] = {{0, 1, 2, 3}, {0, 2, 3, 1}, {0, 3, 1, 2}};
    constexpr u williams[4] = {0, 1, 3, 2};
    for (int r = -1; r < int(rounds); r++) {
        for (u i = 0; i < 4; i++) {
            u h = r < 0 ? (i + rotate + bid) % 4
                        : base[(u(r) / 4 + rotate) % 3][(williams[i] + r + bid + rotate) % 4];
            std::fill(out.begin(), out.end(), 0xad);
            auto initial = h == 0 ? ord : h == 3 ? aseed : xseed;
            auto z = initial;
            auto wall = clock_ns(CLOCK_MONOTONIC);
            auto cpu = clock_ns();
            u length = 0;
            switch (h) {
            case 0:
                length = deliver64<K>(rank.data(), n, z, out.data());
                break;
            case 1:
                length = deliver64<K>(twin.data(), n, z, out.data());
                break;
            case 2:
                length = deliver32<K, 19, 2>(x.memory.data(), n, z, out.data());
                break;
            case 3:
                length = send<K, 20>(arithmetic.data(), n, z, out.data());
                break;
            default:
                std::abort();
            }
            cpu = clock_ns() - cpu;
            wall = clock_ns(CLOCK_MONOTONIC) - wall;
            for (u j = 0; j < K; j++)
                assert(z[(n + j) % K] == initial[j]);
            assert(length == expected.size() &&
                   std::equal(expected.begin(), expected.end(), out.begin()));
            for (u j = length + 3; j < out.size(); j++)
                assert(out[j] == 0xad);
            wide ctor = h == 0 ? prepV : h == 3 ? prepS : h == 2 ? prepX : 0;
            std::cout << bid << ' ' << K << ' ' << n << ' ' << length << ' ' << r << ' ' << i
                      << ' ' << "VTXS"[h] << ' ' << cpu << ' ' << wall << ' ' << ctor << '\n';
            seq++;
        }
    }
    assert(seq == 4 * (rounds + 1));
}
int main(int argc, char **argv) {
    assert(argc == 5);
    std::ifstream input(argv[1], std::ios::binary), answer(argv[2], std::ios::binary);
    u turn = atoi(argv[3]), rounds = atoi(argv[4]);
    assert(rounds && rounds % 4 == 0);
    Delivery d;
    Demand a;
    wide fold = 0;
    std::cout << "block k visits bytes round pos mode cpu wall ctor\n";
    for (u i = 0; i < 431; i++) {
        d.load(input, i);
        a.derive(d, d.ticks);
        Bytes expected(a.output.size());
        answer.read((char *)expected.data(), expected.size());
        assert(answer && expected == a.output);
        fold += room::consume(expected);
        colour::Source g(d.s, d.n, d.primary);
        assert(g.slot.size() == d.m);
        for (u j = 0; j < 5; j++) {
            switch ((j + i + turn) % 5) {
            case 0:
                cost<1>(g, i, turn, expected, rounds);
                break;
            case 1:
                cost<2>(g, i, turn, expected, rounds);
                break;
            case 2:
                cost<4>(g, i, turn, expected, rounds);
                break;
            case 3:
                cost<8>(g, i, turn, expected, rounds);
                break;
            case 4:
                cost<16>(g, i, turn, expected, rounds);
                break;
            }
        }
        if (!(i % 20))
            std::cerr << i << '\n';
    }
    assert(input.peek() == EOF && answer.peek() == EOF && fold * 4 == 2207528678264994632ULL);
    std::cerr << "fold " << fold * 4 << '\n';
}

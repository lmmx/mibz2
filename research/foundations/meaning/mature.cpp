#include "settle_replay.hpp"
using namespace settlement;
void apply(Delivery &d, Demand &a, u k, bool over) {
    if (!over)
        return;
    for (u i = 0; i < d.m; i++) {
        u n = a.amount[i], price = n && n <= 3 ? 1 : n / 32 + std::popcount(n & 31);
        a.bytes[i + 1] = a.bytes[i] + price;
    }
    if (k == 1) {
        u t = 0, busy = 0;
        for (u i = 0; i < d.m; i++) {
            a.ready[i] = t - (i ? a.bytes[i - 1] : 0) + busy;
            busy += i ? a.bytes[i] - a.bytes[i - 1] : 0;
            busy -= std::min(busy, u(d.ticks[i]));
            t += d.ticks[i];
        }
    }
}
int main(int argc, char **argv) {
    assert(argc == 2 || argc == 4);
    std::ifstream input(argv[1], std::ios::binary);
    Delivery d;
    Demand a;
    wide sums[2][5]{};
    std::cout
        << "block k over m F hidden start easy all every extra naive relax opt relaxed_extra "
           "opt_extra repair scalar reused early bound peak rounds searches\n";
    for (u j = 0; j < 431; j++) {
        d.load(input, j);
        if (argc == 4 && (j < u(std::atoi(argv[2])) || j >= u(std::atoi(argv[3]))))
            continue;
        d.charge(512, 8);
        d.charge(4096, 24);
        for (u k : {1, 2, 4}) {
            Link link;
            assert(!link.bind(d, k));
            Bindings x(d, link, k);
            a.derive(d, d.ticks);
            for (u over : {0, 1}) {
                apply(d, a, k, bool(over));
                Clock clock(d, a, k);
                Cover c(d, clock, k);
                Instance p(d.m, d.active, 2 * d.s.size(), clock.free);
                x.demands(p);
                add_reaches(x, p, true);
                Solver optimistic(p, false), real(p, true);
                auto ar = optimistic.base(), br = real.base();
                assert(ar.lead <= br.lead && optimistic.low == real.low &&
                       real.low == c.lazy.lead);
                auto lo = optimistic.solve(ar.lead);
                auto z = real.solve(br.lead);
                assert(c.lazy.lead <= lo.lead && lo.lead <= z.lead && z.lead <= br.lead);
                Replay y(x, p, a, z);
                sums[over][k] += y.run();
                std::cout << j << ' ' << k << ' ' << over << ' ' << d.m << ' ' << d.active
                          << ' ' << link.hidden << ' ' << c.supply.lead << ' ' << c.lazy.lead
                          << ' ' << c.eager.lead << ' ' << br.lead << ' ' << br.updates << ' '
                          << ar.lead << ' ' << lo.lead << ' ' << z.lead << ' ' << lo.updates
                          << ' ' << z.updates << ' ' << y.repairs << ' ' << y.scalars << ' '
                          << y.reused << ' ' << y.early << ' ' << z.steps << ' ' << z.place
                          << ' ' << z.passes << ' ' << z.bisections << '\n';
            }
        }
        if (j % 20 == 0)
            std::cerr << "block " << j << '\n';
    }
    assert(input.peek() == EOF);
    if (argc == 2) {
        for (u over : {0, 1})
            for (u k : {1, 2, 4}) {
                assert(sums[over][k] * 4 == 2207528678264994632ULL);
                std::cerr << "fold k=" << k << " over=" << over << " " << sums[over][k] * 4
                          << '\n';
            }
    }
}

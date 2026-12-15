#include "time_replay.hpp"
using namespace events;
// Exact peak for the ordered producer with a fixed work profile.
static u capacity(Solver &s, const Cost &c) {
    const auto &a = s.a;
    if (c.profile.empty())
        s.charge<true>(c.profile, s.m);
    else
        s.charge(c.profile, s.m);
    V<u> end;
    u slack = ~0u, peak = 0, first = 0;
    for (u j = s.m; j--;) {
        auto &f = a.fields[j];
        auto due = c.lead + a.available[j];
        auto B = s.prices[j] + 2 * (c.profile.empty() ? f.admit : c.profile[j]);
        assert(B <= due);
        slack = std::min(slack, due - B);
        auto D = B + slack;
        if (f.ordered && !f.first) {
            assert(end.empty() || D <= end.back());
            end.push_back(D);
        }
        while (first < end.size() && end[first] >= due)
            first++;
        peak = std::max(peak, u(end.size()) - first);
    }
    return peak;
}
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
    bool bounded = argc > 2 && std::string(argv[argc - 1]) == "limited";
    if (bounded)
        argc--;
    assert(argc == 2 || argc == 4);
    std::ifstream input(argv[1], std::ios::binary);
    Delivery d;
    Demand a;
    wide sums[2][5]{};
    std::cout << "block k over m F easy peak finish booked displaced penalty newpeak aliases "
                 "changed conflict floor basic extra bpeak bqueries bsteps opt opt_extra opeak "
                 "oqueries osteps ofront\n";
    for (u j = 0; j < 431; j++) {
        d.load(input, j);
        if (argc == 4 && (j < u(std::atoi(argv[2])) || j >= u(std::atoi(argv[3]))))
            continue;
        d.charge(512, 8);
        d.charge(4096, 24);
        for (u k : {1, 2, 4}) {
            a.derive(d, d.ticks);
            for (u over : {0, 1}) {
                apply(d, a, k, bool(over));
                Clock clock(d, a, k);
                Clock2 q(d, a, k, clock);
                Instance p(d.m, d.active, 2 * d.s.size(), q.free);
                demands(p, d, k);
                u easy = 0, distinct = 0;
                for (u i = 0; i < d.m; i++) {
                    distinct += d.fresh[i];
                    auto due = 2 * (distinct + p.fields[i ? i - 1 : 0].admit);
                    if (!i) {
                        // Need native rows at the first k visits.
                        due = 2 * (distinct + 1);
                        for (u h = 1; h < std::min(k, d.m); h++)
                            due += 2 * d.fresh[h];
                    }
                    if (due > easy + clock.free[i])
                        easy = due - clock.free[i];
                }
                Solver solve(p, true);
                auto basic = solve.base(), opt = solve.solve(basic.lead);
                assert(easy <= solve.low && solve.low <= opt.lead && opt.lead <= basic.lead);
                std::cout << j << ' ' << k << ' ' << over << ' ' << d.m << ' ' << d.active
                          << ' ' << easy << ' ' << clock.pending << ' ' << clock.finish << ' '
                          << q.booked << ' ' << q.displaced << ' ' << q.finish - clock.finish
                          << ' ' << q.peak << ' ' << q.aliases << ' ' << q.changed << ' '
                          << q.conflict << ' ' << solve.low;
                wide fold = 0;
                for (auto cost : {&basic, &opt}) {
                    Auditor audit{d, a, p, q, k, cost->updates, cost->lead};
                    Replay r(d.n, d.primary, d.m, k, cost->lead, d.s, q.free,
                             cost == &basic ? nullptr : &cost->profile, audit);
                    if (bounded)
                        r.capacity = capacity(solve, *cost);
                    wide got = r.run();
                    if (bounded)
                        assert(r.peak == r.capacity);
                    if (cost == &basic)
                        fold = got;
                    else
                        assert(fold == got);
                    std::cout << ' ' << cost->lead << ' ' << cost->updates << ' ' << r.peak
                              << ' ' << r.queries << ' ' << r.steps;
                    if (cost == &opt)
                        std::cout << ' ' << r.chase;
                }
                sums[over][k] += fold;
                std::cout << '\n';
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

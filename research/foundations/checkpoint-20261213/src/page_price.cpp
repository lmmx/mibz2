#include "page_plan.hpp"
using namespace translation;
int main(int argc, char **argv) {
    assert(argc == 2 || argc == 4);
    std::ifstream input(argv[1], std::ios::binary);
    Delivery d;
    std::cout << "block k m ranking moving groups ties depth free H open positions redirects "
                 "need peak\n";
    for (u i = 0; i < 431; i++) {
        d.load(input, i);
        if (argc == 4 && (i < u(atoi(argv[2])) || i >= u(atoi(argv[3]))))
            continue;
        for (u k : {1, 2, 4}) {
            Plan t(d.s, d.n, d.primary, k);
            for (u h = 0; h <= t.deep; h++) {
                auto p = t.policy(h);
                t.assign(h, p);
                std::cout << i << ' ' << k << ' ' << d.m << ' ' << t.ranked << ' ' << t.moving
                          << ' ' << t.group.size() << ' ' << t.ties << ' ' << t.deep << ' '
                          << pages - p.m << ' ' << h << ' ' << p.unresolved << ' '
                          << p.positions << ' ' << p.redirects << ' ' << p.count - p.m << ' '
                          << p.peak << '\n';
            }
        }
    }
    assert(input.peek() == EOF);
}

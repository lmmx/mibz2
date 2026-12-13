#include "page_plan.hpp"
using namespace translation;
int main(int argc, char **argv) {
    assert(argc == 2);
    std::ifstream input(argv[1], std::ios::binary);
    Delivery d;
    std::cout << "block k n m active moving target pages maskrows masks\n";
    for (u i = 0; i < 431; i++) {
        d.load(input, i);
        for (u k : {1, 2, 4, 8, 16}) {
            Plan t(d.s, d.n, d.primary, k);
            V<u> mask(d.s.size(), 0);
            for (auto &g : t.group) {
                for (u j = 0; j < g.end - g.start; j++) {
                    u x = g.at[j], y = g.dst[x - g.start];
                    mask[y / 16] |= 1u << j;
                }
            }
            u h = 0, sum = 0;
            std::sort(mask.begin(), mask.end());
            u groups = 0, v = 0;
            for (auto q : mask)
                if (q) {
                    h++;
                    sum += std::popcount(q);
                    groups += v != q;
                    v = q;
                }
            std::cout << i << ' ' << k << ' ' << d.n << ' ' << d.m << ' ' << d.active << ' '
                      << t.moving << ' ' << h << ' ' << (h + 63) / 64 << ' ' << sum << ' '
                      << groups << '\n';
        }
    }
    assert(input.peek() == EOF);
}

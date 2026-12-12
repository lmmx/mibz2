#include "colour_table.hpp"
#include <map>
using namespace colour;
int main(int argc, char **argv) {
    assert(argc == 2);
    std::ifstream input(argv[1], std::ios::binary);
    Delivery d;
    V<u> counts(1u << 25), maximum(counts.size()), total(counts.size());
    std::cout << "block m distinct heavy too wider extreme peak unique codes lots\n";
    for (u i = 0; i < 431; i++) {
        d.load(input, i);
        colour::Source g(d.s, d.n, d.primary);
        V<u> codes;
        for (u v : g.code) {
            if (!counts[v]++)
                codes.push_back(v);
            total[v]++;
        }
        u hi = 0, excess = 0, widecount = 0, big = 0, mx = 0, one = 0, classes = 0, many = 0;
        for (u v : codes) {
            u f = counts[v];
            maximum[v] = std::max(maximum[v], f);
            hi += f > 64;
            excess += f > 127;
            widecount += f > 255;
            big += f > 2048;
            classes += std::bit_ceil(f);
            many += f > 4096;
            mx = std::max(mx, f);
            one += f == 1;
            counts[v] = 0;
        }
        std::cout << i << ' ' << d.m << ' ' << codes.size() << ' ' << hi << ' ' << excess << ' '
                  << widecount << ' ' << big << ' ' << mx << ' ' << one << ' ' << classes << ' '
                  << many << '\n';
    }
    std::cerr << "code max sum\n";
    for (u j = 0; j < total.size(); j++)
        if (total[j])
            std::cerr << j << ' ' << maximum[j] << ' ' << total[j] << '\n';
}

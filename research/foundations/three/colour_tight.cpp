#include "colour.hpp"
using namespace colour;
int main(int argc, char **argv) {
    assert(argc == 2 || argc == 4);
    std::ifstream f(argv[1], std::ios::binary);
    Delivery d;
    std::cout << "block m k p h radius cap peak over excess considered tries repairs left\n";
    for (u i = 0; i < 431; i++) {
        d.load(f, i);
        if (argc == 4 && (i < u(atoi(argv[2])) || i >= u(atoi(argv[3]))))
            continue;
        V<u> w, seed;
        for (u x : d.cursor) {
            auto word = reorder::decode(d.s[x / 16], x % 16);
            u v = encode(word);
            auto copy = colour::decode(v);
            assert(copy.d == word.d && copy.high(copy.d) == word.high(word.d));
            w.push_back(v);
            seed.push_back(u(mix((wide(i) << 32) | x)));
        }
        for (u k : {2})
            for (u p : {19, 20})
                for (u h = 6; h <= 7; h++) {
                    Lab c(p, h, d.m, k);
                    c.make(w, seed);
                    c.heal();
                    c.check(w);
                    auto r = c.r;
                    std::cout << i << ' ' << d.m << ' ' << k << ' ' << p << ' ' << h << ' '
                              << c.radius << ' ' << c.cap << ' ' << r.maxload << ' ' << r.over
                              << ' ' << r.before << ' ' << r.considered << ' ' << r.tries << ' '
                              << r.repaired << ' ' << r.excess << '\n';
                }
        if (i % 50 == 0)
            std::cerr << i << '\n';
    }
    assert(f.peek() == EOF);
}

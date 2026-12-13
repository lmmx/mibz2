#include "sockets.hpp"
#include <iostream>
#include <fstream>
#include <string>
using namespace sockets;
int main(int argc, char **argv) {
    assert(argc == 3 || argc == 4);
    u h = std::stoul(argv[1]), b = std::stoul(argv[2]);
    Bytes in{std::istreambuf_iterator<char>(std::cin), std::istreambuf_iterator<char>()};
    Bytes y, z;
    Family f(h, b), g(h, b);
    bool a = f.decode(in, Family::Method::Batch, y);
    bool m = g.decode(in, Family::Method::Fixed, z);
    assert(a == m && y == z);
    if (!a)
        return 1;
    assert(f.c == g.c && f.price.packets == g.price.packets);
    if (argc == 4) {
        std::ofstream s(argv[3], std::ios::app);
        assert(s);
        s << h << ' ' << b << ' ' << f.c << ' ' << f.n << ' ' << f.price.sites << ' '
          << f.price.reads << ' ' << f.price.turns << ' ' << f.price.variable << ' '
          << g.price.switched << '\n';
    }
    std::cout.write((const char *)y.data(), y.size());
}

#include "sockets.hpp"
#include <iostream>
#include <fstream>
#include <string>
#include <ctime>
using namespace sockets;
extern "C" b *native(const b *, size_t, size_t *, size_t *);
extern "C" void dispose(b *, size_t, size_t);

struct Dense {
    Family &f;
    Bytes last;
    u pos = 0;
    Dense(Family &f) : f(f), last(f.n) {}
    void collect(u d, u prefix, u type) {
        if (d < f.h) {
            for (u k = 0; k < 2; k++)
                if (k != type)
                    for (u j : {0, 1})
                        collect(d + 1, 2 * prefix + j, k);
        }
        if (type == 1)
            return;
        if (d == f.h) {
            for (u s = 0; s < S; s++)
                last[pos++] = 4 + (s + 1) % S;
            return;
        }
        u n = (f.M >> d) / 2;
        u base = 2 * (d & 1);
        for (u s = 0; s < S; s++) {
            auto &tape = f.tape(s, d);
            for (u i = 0; i < n; i++) {
                u z = base + f.get(tape, prefix * n + i);
                last[pos++] = z;
                last[pos++] = z ^ 1;
            }
        }
    }
    Bytes read() {
        collect(0, 0, 2);
        assert(pos == f.n);
        std::array<u, 15> hist{};
        for (auto x : last)
            hist[x + 1]++;
        for (u i = 0; i < 14; i++)
            hist[i + 1] += hist[i];
        std::vector<u> links(f.n);
        for (u i = 0; i < f.n; i++)
            links[i] = (u(last[i]) << 24) | hist[last[i]]++;
        Bytes out(f.n);
        u v = f.n - f.M * S;
        for (u i = f.n; i--;) {
            auto y = links[v];
            out[i] = b(y >> 24);
            v = y & 0xffffff;
        }
        assert(v == f.n - f.M * S);
        return out;
    }
};
[[gnu::noipa]] static Bytes run(const Bytes &raw, u p, u mode) {
    Family f(12, p);
    Bytes z;
    if (mode == 2) {
        Header h{raw};
        assert(h.parse(f.n, f.n - S * f.M));
        u start = h.pos;
        assert(f.visit(h, 0, 0, 2) && h.pos == start + 4 * f.n && f.verify());
        z = Dense(f).read();
        assert(crc(z) == h.expected);
    } else {
        assert(mode < 2 &&
               f.decode(raw, mode == 0 ? Family::Method::Batch : Family::Method::Fixed, z));
    }
    return z;
}

static w clockns(clockid_t id = CLOCK_THREAD_CPUTIME_ID) {
    struct timespec v{};
    assert(clock_gettime(id, &v) == 0);
    return w(v.tv_sec) * 1000000000 + v.tv_nsec;
}
void test(const std::string &path, u p, u turn, u id, u rounds) {
    std::ifstream f(path, std::ios::binary);
    assert(f);
    Bytes raw{std::istreambuf_iterator<char>(f), std::istreambuf_iterator<char>()};
    Bytes truth = run(raw, p, 0);
    assert(raw.size() == 267611 && truth.size() == 532480);
    constexpr u order[4] = {0, 1, 3, 2};
    constexpr u perm[3][4] = {{0, 1, 2, 3}, {0, 2, 3, 1}, {0, 3, 1, 2}};
    for (int r = -1; r < int(rounds); r++) {
        for (u i = 0; i < 4; i++) {
            u mode = r < 0
                         ? (i + id + turn) % 4
                         : perm[(turn + id + u(r) / 4) % 3][(order[i] + id + turn + u(r)) % 4];
            Bytes got;
            b *y = nullptr;
            size_t len = 0, cap = 0;
            auto wall = clockns(CLOCK_MONOTONIC);
            auto cpu = clockns();
            if (mode == 3)
                y = native(raw.data(), raw.size(), &len, &cap);
            else
                got = run(raw, p, mode);
            cpu = clockns() - cpu;
            wall = clockns(CLOCK_MONOTONIC) - wall;
            if (mode == 3) {
                assert(y && len == truth.size() && std::equal(truth.begin(), truth.end(), y));
                dispose(y, len, cap);
            } else
                assert(got == truth);
            std::cout << id << ' ' << p << ' ' << r << ' ' << i << ' ' << "AFRN"[mode] << ' '
                      << cpu << ' ' << wall << '\n';
        }
    }
}
int main(int argc, char **argv) {
    assert(argc == 4);
    auto dir = std::string(argv[1]);
    u turn = std::stoul(argv[2]), rounds = std::stoul(argv[3]);
    assert(rounds && rounds % 4 == 0);
    u id = 0;
    std::cout << "id b round pos mode cpu wall\n";
    for (u p : {6, 8, 9, 10, 11}) {
        for (u i = 0; i < (p == 6 ? 2 : 4); i++) {
            auto name = std::string("t12-") + (p < 10 ? "0" : "") + std::to_string(p) + "-" +
                        std::to_string(i) + ".bz2";
            test(dir + "/" + name, p, turn, id, rounds);
            id++;
        }
    }
    assert(id == 18);
}

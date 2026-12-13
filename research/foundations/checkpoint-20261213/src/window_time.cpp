#include "windows.hpp"
#include <ctime>
using namespace windows;
constexpr u k = 2;
struct Plain {
    Slot *s;
    Plain() {
        auto raw = mmap(nullptr, Arena::bytes, PROT_READ | PROT_WRITE,
                        MAP_ANONYMOUS | MAP_PRIVATE, -1, 0);
        assert(raw != MAP_FAILED);
        s = static_cast<Slot *>(raw);
        std::memset(s, 0, Arena::bytes);
    }
    ~Plain() { assert(munmap(s, Arena::bytes) == 0); }
    Plain(const Plain &) = delete;
    Plain &operator=(const Plain &) = delete;
};
struct Item {
    const Slot *s;
    Starts<k> initial;
};
static wide timer(clockid_t clk) {
    timespec tp{};
    assert(!clock_gettime(clk, &tp));
    return wide(tp.tv_sec) * 1000000000 + tp.tv_nsec;
}
static void block(u bid, const Delivery &d, Arena &arena, Plain &raw, Plain &compact,
                  Plain &mirror, const Bytes &expected, u turn) {
    Link l;
    assert(!l.bind(d, k));
    std::memcpy(raw.s, l.table.data(), l.table.size() * 64);
    V<u> loc(d.s.size(), ~0u);
    for (u x : d.cursor)
        loc[x / 16] = 0;
    u placed = 0;
    for (u i = 0; i < d.s.size(); i++)
        if (loc[i] != ~0u) {
            loc[i] = placed;
            compact.s[placed++] = l.table[i];
        }
    assert(placed == d.active);
    auto reduce = [&](u x) {
        assert(x < d.n && loc[x / 16] < placed);
        return loc[x / 16] * 16 + x % 16;
    };
    for (u j : d.cursor) {
        u x = l.id[j];
        auto y = l.table[x / 16].a[x % 16] & address;
        put(compact.s[loc[x / 16]], x % 16, reduce(y));
    }
    Starts<k> initial{}, canon{};
    for (u h = 0; h < k; h++) {
        initial[h] = l.id[d.cursor[h % d.m]];
        canon[h] = reduce(initial[h]);
    }
    Write<k> w(d.s, d.n, d.primary);
    w.scan();
    w.write(arena.s);
    std::memcpy(mirror.s, arena.s, Arena::bytes);
    assert(!std::memcmp(mirror.s, arena.s, Arena::bytes));
    Item q[4] = {
        {raw.s, initial}, {compact.s, canon}, {mirror.s, w.initial}, {arena.s, w.initial}};
    Bytes buffer(expected.size() + 67);
    constexpr u base[3][4] = {{0, 1, 2, 3}, {0, 2, 3, 1}, {0, 3, 1, 2}};
    constexpr u williams[4] = {0, 1, 3, 2};
    for (int r = -1; r < 12; r++) {
        for (u i = 0; i < 4; i++) {
            auto m = r < 0 ? (bid + turn + i) % 4
                           : base[(u(r) / 4 + turn) % 3][(williams[i] + r + bid + turn) % 4];
            auto v = q[m];
            std::fill(buffer.begin(), buffer.end(), 0xad);
            auto z = v.initial;
            auto wall = timer(CLOCK_MONOTONIC);
            auto cpu = timer(CLOCK_THREAD_CPUTIME_ID);
            auto len = deliver<k, Overlap>(v.s, d.m, z, buffer.data());
            cpu = timer(CLOCK_THREAD_CPUTIME_ID) - cpu;
            wall = timer(CLOCK_MONOTONIC) - wall;
            for (u j = 0; j < k; j++)
                assert(z[(d.m + j) % k] == v.initial[j]);
            assert(len == expected.size() &&
                   std::equal(expected.begin(), expected.end(), buffer.begin()));
            for (u j = len + 3; j < buffer.size(); j++)
                assert(buffer[j] == 0xad);
            std::cout << bid << ' ' << r << ' ' << i << ' ' << "RCMA"[m] << ' ' << len << ' '
                      << cpu << ' ' << wall << '\n';
        }
    }
}
int main(int argc, char **argv) {
    assert(argc == 4);
    std::ifstream input(argv[1], std::ios::binary), out(argv[2], std::ios::binary);
    u turn = atoi(argv[3]);
    Delivery d;
    Demand a;
    Arena arena;
    Plain raw, compact, mirror;
    wide fold = 0;
    std::cout << "block round pos mode bytes cpu wall\n";
    for (u j = 0; j < 431; j++) {
        d.load(input, j);
        a.derive(d, d.ticks);
        Bytes truth(a.output.size());
        out.read((char *)truth.data(), truth.size());
        assert(out && truth == a.output);
        fold += room::consume(truth);
        block(j, d, arena, raw, compact, mirror, truth, turn);
        if (!(j % 20))
            std::cerr << j << '\n';
    }
    assert(input.peek() == EOF && out.peek() == EOF && fold * 4 == 2207528678264994632ULL);
    std::cerr << "fold " << fold * 4 << '\n';
}

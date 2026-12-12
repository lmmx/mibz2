#include "stack_read.hpp"
using namespace stacks;
mt19937 rng(55603);
long long books = 0, programs = 0, letters = 0, unary = 0, combined = 0, backward = 0, cyc = 0;
template <int H> void check(const Book &p, bool dense) {
    Reader<H> r(p);
    for (int j = dense ? 257 : int(p.r.size() - 1); j < int(p.r.size()); j++) {
        auto x = p.expand(j), w = r.expand(j);
        assert(x == w);
        for (int a = 0; a < min<int>(x.size(), H); a++)
            assert(x[a] == Byte(r.prefix[j] >> (8 * a)));
        programs++;
        letters += w.size();
    }
    unary += r.unary;
    combined += r.combined;
    backward += r.fromback;
    cyc += r.cyclic;
}
void all(const Book &p, bool dense) {
    check<1>(p, dense);
    check<2>(p, dense);
    check<3>(p, dense);
    check<4>(p, dense);
    check<7>(p, dense);
    check<8>(p, dense);
    books++;
}
int run(mt19937 &r, int n) {
    return int(r() % n);
}
void build() {
    Book p;
    int layers = 3 + run(rng, 8), k = 3 + run(rng, 15);
    for (int i = 0; i < layers; i++) {
        int n = k + run(rng, k + 5), start = p.a.size(), first = p.r.size();
        for (int j = 0; j < n; j++) {
            int label = 1 + run(rng, 256);
            if (i && rng() % 3) {
                int z = 257 + run(rng, first - 257);
                if (p.length(z) <= 3231)
                    label = z;
            }
            p.a.push_back({label, start + run(rng, n), start + run(rng, n)});
        }
        auto path = [&](bool rev, int steps) {
            Path t{start + run(rng, n), steps, 0};
            int x = t.start;
            for (int q = 0; q < steps; q++) {
                auto h = p.a[x];
                t.len += p.length(h.word);
                x = rev ? h.prev : h.next;
            }
            return t;
        };
        for (int j = 0; j < k; j++) {
            int a = 1 + run(rng, 8), b = run(rng, 16);
            auto f = path(false, a), u = path(true, b);
            if (f.len + u.len > 12000) {
                f = path(false, 1);
                u = path(true, 1);
            }
            p.name(f, u);
        }
        p.stages.push_back({start, n, first, int(p.r.size())});
    }
    all(p, true);
}
void ladder(int type) {
    Book p;
    p.a.push_back({55, 0, 0});
    int last = p.name({0, 15, 15}, {0, 9, 9});
    p.stages.push_back({0, 1, 257, 258});
    for (int t = 0; t < 300; t++) {
        int l = 1 + run(rng, 3), r = run(rng, 3), n = l + r + 1, v = p.a.size(),
            root = p.r.size();
        int j = type == 0 ? n : (type == 1 ? 1 : 1 + run(rng, n));
        for (int i = 0; i < n; i++) {
            int pos = i < j ? i : n - 1 - i + j;
            int label = pos == l ? last : 1 + run(rng, 256);
            p.a.push_back({label, i + 1 < n ? v + i + 1 : -1, i + 1 < n ? v + i + 1 : -1});
        }
        last = p.name({v, j, j + (l < j ? p.length(last) - 1 : 0)},
                      {v + j, n - j, n - j + (l >= j ? p.length(last) - 1 : 0)});
        p.stages.push_back({v, n, root, int(p.r.size())});
    }
    all(p, false);
}
int main() {
    for (int i = 0; i < 120; i++)
        ladder(i % 3);
    for (int i = 0; i < 200; i++)
        build();
    cout << "books " << books << " checks " << programs << " letters " << letters << " unary "
         << unary << " combined " << combined << " fromback " << backward << " cyclic " << cyc
         << endl;
}

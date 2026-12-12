#include "interrupted.hpp"
using namespace interrupted;
using roulette::alpha;
using roulette::Tree;
struct ColumnBuilder {
    Tape lo, hi;
    void visit(const Tree &t, int path = 0, int d = 0) {
        if (d < t.h) {
            visit(t, path, d + 1);
            visit(t, path | (1 << d), d + 1);
        }
        int i = (1 << d) + path, n = t.cnt[i];
        if (d < t.h)
            lo.append(t.a[i]);
        else
            lo.run(0, n);
        hi.run(d == t.h, n);
    }
    Bytes binary() {
        Tape z;
        z.run(1, lo.n);
        for (auto u : alpha.proper) {
            for (int j = 0; j < lo.words(); j++) {
                U x = lo.b[j], y = hi.b[j], m = circulation::mask(min(64, lo.n - j * 64));
                U a[3] = {~x & ~y, x, y}, s = 0, t = 0;
                for (int b = 0; b < 3; b++) {
                    if ((u.count >> b) & 1)
                        s |= a[b];
                    if ((u.one >> b) & 1)
                        t |= a[b];
                }
                s &= m;
                z.push(measure::extract(t, s), popcount(s));
            }
        }
        assert(z.n == alpha.bits * lo.n);
        Bytes out;
        for (int j = 0; j < z.n; j++)
            out.push_back(z.bit(j));
        return out;
    }
};
int main() {
    Cost cost;
    mt19937 g(7792);
    long long tests = 0, n = 0, rows = 0;
    auto test = [&](int h, V a, int k) {
        auto t = Tree::encode(h, a);
        ColumnBuilder b;
        b.visit(t);
        auto l = b.binary();
        int root = t.r * h;
        Bits ask(l.size());
        ask.fill(root, root + t.r);
        Column c(l);
        Index ix(c);
        Solver s(ix, ask, k, cost);
        V seen(t.r);
        for (int i = 0; i < t.r; i++) {
            auto &p = s.path(root + i);
            assert(!seen.at(p.to - root)++ && int(p.word.size()) == alpha.bits * (h + 1));
            for (int j = 0; j <= h; j++) {
                int d = j == h ? 2 : (a[i] >> (h - 1 - j)) & 1;
                for (int z = 0; z < alpha.bits; z++)
                    assert(p.word[j * alpha.bits + z] == ((alpha.code[d] >> z) & 1));
            }
        }
        tests++;
        n += t.r;
        rows += l.size();
    };
    for (int h = 1; h <= 4; h++) {
        for (int m = 1; m * h <= 8; m++)
            for (int i = 0; i < (1 << (m * h)); i++) {
                V a(m);
                for (int j = 0; j < m; j++)
                    a[j] = (i >> (j * h)) & ((1 << h) - 1);
                test(h, a, 1 + g() % 6);
            }
    }
    for (int j = 0; j < 70; j++) {
        int h = 1 + g() % 10, m = 1 + g() % 175;
        V a(m);
        for (int &x : a)
            x = j % 7 ? g() % (1 << h) : 17 % (1 << h);
        test(h, a, 1 + g() % 12);
    }
    assert(rows == cost.digits && n == cost.requests);
    cout << "tests " << tests << " words " << n << " rows " << rows << " ordinary "
         << cost.ordinary << " periodic " << cost.open << " closed " << cost.loop << endl;
}

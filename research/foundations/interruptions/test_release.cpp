#include "release.hpp"
using namespace release;
Cost work;
mt19937 gen(1328484);
long long trials = 0, shorter = 0, bad = 0, ok = 0, bytes = 0, inlinebytes = 0;
int slowest = 0;
Bytes validate(const Bytes &l, int p, const Pending &plan, const Pieces &parts, int block = -1,
               C wanted = 0) {
    auto q = plan.confirm(span(l).subspan(plan.lo, plan.hi - plan.lo));
    auto a = parts.choose(q);
    trials++;
    if (a.raw < int(l.size())) {
        assert(block < 0);
        shorter++;
        return {};
    }
    assert(a.raw == int(l.size()));
    auto raw = oracle(l, p);
    State s;
    Bytes expected;
    for (Byte c : raw)
        s.put(c, expected);
    assert(s == a.state && expected.size() == size_t(a.n) && crc(expected) == a.checksum());
    if (s.d == 4) {
        assert(block < 0 && !a.valid());
        bad++;
        return {};
    }
    assert(a.valid());
    if (block >= 0)
        assert(a.checksum() == wanted);
    auto z = a.text(parts.pool);
    assert(z == expected && z == finish(raw));
    slowest = max(slowest, a.longest);
    inlinebytes += a.shorts;
    bytes += z.size();
    ok++;
    if (block >= 0)
        cout << block << ',' << l.size() << ',' << plan.hi - plan.lo << ',' << parts.a.size()
             << ',' << parts.raw_prefix << ',' << parts.prefix << ',' << parts.tail << ','
             << parts.pool.size() << ',' << a.spans.size() << ',' << a.shorts << ',' << z.size()
             << ',' << a.longest << ',' << a.checksum() << endl;
    return z;
}
void one(Bytes l, int p, int lo, int hi, int k, bool permute) {
    Pending plan(l, lo, hi, p);
    Column c(plan.base);
    Index ix(c);
    Solver s(ix, plan.mask, k, work);
    Pieces h(s, p);
    validate(l, p, plan, h);
    if (permute)
        for (int i = 0; i < 4; i++) {
            shuffle(l.begin() + lo, l.begin() + hi, gen);
            validate(l, p, plan, h);
        }
}
// Independent naive BWT in the cyclic order, for count-site stress cases.
pair<Bytes, int> rotation(const Bytes &x) {
    int n = x.size();
    V r(n);
    iota(r.begin(), r.end(), 0);
    sort(r.begin(), r.end(), [&](int a, int b) {
        for (int j = 0; j < n; j++)
            if (x[(a + j) % n] != x[(b + j) % n])
                return x[(a + j) % n] < x[(b + j) % n];
        return a < b;
    });
    int p = 0;
    Bytes l;
    for (int i = 0; i < n; i++) {
        l.push_back(x[(r[i] + n - 1) % n]);
        if (!r[i])
            p = i;
    }
    assert(oracle(l, p) == x);
    return {l, p};
}
void toy() {
    for (int n = 1; n <= 6; n++)
        for (int j = 0; j < (1 << n); j++) {
            Bytes l(n);
            for (int i = 0; i < n; i++)
                l[i] = (j >> i) & 1;
            for (int p = 0; p < n; p++)
                for (int i = 0; i <= n; i++) {
                    int b = gen() % (i + 1);
                    one(l, p, b, i, 1 + gen() % 3, false);
                }
        }
    for (int k = 0; k < 700; k++) {
        int n = 1 + gen() % 100;
        Bytes a;
        for (int j = 0; j < n; j++) {
            int c = k % 4 ? gen() % 32 : ((j & 1) ? 22 : 18);
            a.insert(a.end(), k % 3 ? 1 + gen() % 5 : 4, Byte(c));
            if (k % 2 == 0)
                a.push_back(gen());
        }
        a.push_back(254);
        a.push_back(253);
        auto [l, p] = rotation(a);
        int z = l.size(), lo = gen() % z, hi = lo + gen() % (z - lo + 1);
        one(l, p, lo, hi, 1 + gen() % 4, true);
        one(l, p, z - 1, z, 1 + gen() % 4, false);
    }
}
int main(int argc, char **argv) {
    ios::sync_with_stdio(false);
    if (argc == 1)
        toy();
    else {
        cout << "block,n,late,pieces,headraw,heads,tail,pool,spans,inline,output,most,crc\n";
        int k = atoi(argv[1]), limit = argc > 2 ? atoi(argv[2]) : 64;
        bool paired = argc > 3;
        Block b;
        while (b.read(cin)) {
            int n = b.n, p = b.p;
            auto l = b.last();
            Pending plan(l, max(0, n - limit), n, p);
            Column col(plan.base);
            Index ix(col);
            Solver solver(ix, plan.mask, k, work);
            Pieces h(solver, p);
            auto out = validate(l, p, plan, h, b.id, b.crc);
            if (paired) {
                assert(b.id == 0);
                bool next = b.read(cin);
                assert(next && b.n == n && b.p == p);
                auto r = b.last();
                Pending other(r, max(0, n - limit), n, p);
                assert(plan.base == other.base);
                auto second = validate(r, p, plan, h, b.id, b.crc);
                int diff = 0;
                for (int i = 0; i < n; i++)
                    diff += out[i] != second[i];
                assert(diff == n - 2 && out.front() == second.front() &&
                       out.back() == second.back());
            }
        }
    }
    (argc == 1 ? cout : cerr) << "trials " << trials << " short " << shorter << " badtail "
                              << bad << " ok " << ok << " bytes " << bytes << " inline "
                              << inlinebytes << " maxreads " << slowest << " prepared "
                              << work.digits << " asks " << work.requests << " table "
                              << work.schedule.lookups << " pieces " << work.pieces << endl;
}

#include "input.hpp"

using namespace tiles;
template <int T>
void check(const Block &b, const Graph &g, const vector<Byte> &truth, const Program &oracle) {
    Make<T> a(g, b.n);
    auto &h = a.h;
    auto p = h.compile();
    auto f = audit(p);
    if (f.emit() != truth)
        abort();
    literal::Plan q(oracle, truth, T);
    bool same = p.runs == q.runs && p.stream == q.stream;
    auto u = p.copies, v = q.copies;
    sort(u.begin(), u.end());
    sort(v.begin(), v.end());
    bool matches = u == v;
    cerr << b.id << ',' << b.n << ',' << T << ',' << a.stats.wires << ',' << h.stats.big << ','
         << h.a.size() << ',' << h.pool.size() << ',' << h.weight() << ',' << p.runs.size()
         << ',' << p.amount() << ',' << p.copies.size() << ',' << p.bytes() << ',' << !same
         << ',' << !matches << ',' << (p.k == 1 && T > 1) << '\n';
}

int main() {
    ios::sync_with_stdio(false);
    cerr << "block,n,k,states,big,tiles,packed,pattern,runs,literals,copies,plan,diff_lit,diff_"
            "copy,small\n";
    Block b;
    while (b.read(cin)) {
        vector<uint16_t> all;
        for (auto [c, w] : b.runs) {
            while (w > 0) {
                int k = min(255, w);
                all.push_back(uint16_t((c << 8) | k));
                w -= k;
            }
        }
        auto g = trial::initial({all.size(), size_t(b.p), size_t(b.n), all.data()});
        auto truth = oracle(b.last(), b.p);
        boundary::Data r(g, b.n);
        boundary::Construction s(r);
        auto &p = s.z.p;
        check<4>(b, g, truth, p);
        check<8>(b, g, truth, p);
        check<16>(b, g, truth, p);
        auto w = finish(truth);
        cout.write((const char *)w.data(), w.size());
    }
}

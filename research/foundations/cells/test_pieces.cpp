#include "fragments.hpp"
#include "pieces.hpp"
using namespace piece;
struct Totals {
    I leaves = 0, cells = 0, symbols = 0, cuts = 0, packets = 0, extras = 0, zero = 0,
      twice = 0, mass = 0;
    void check(const Script &t, const V &l, const Dictionary &d) {
        using namespace cocycle;
        auto &m = t.m;
        Coded a(l, Output::add, m.Hmax);
        a.check();
        assert(a.root == m.sz &&
               (m.Hmax == m.W || Coded(l, Output::add, m.Hmax + 1).width(1) > 16));
        for (int j = 1; j <= m.sz; j++)
            for (int u = 0; u < 2; u++) {
                auto e = a.edge[j][u];
                auto f = m.step(j, u);
                assert(e.to == f.to && e.v == f.val);
            }
        for (int v = 0; v <= (int)l.size() - 1; v++) {
            U x = __builtin_bswap64(U(a.code[v]) << (64 - l[v]));
            auto [h, c] = m.leaf((const Byte *)&x, 0);
            assert(h == l[v] && c == v);
            leaves++;
        }
        for (int u = 0; u < 256; u++) {
            int j = u >> 7;
            Byte nxt[16], mask[16], val[16];
            memcpy(nxt, &t.rows[u].next, 16);
            memcpy(mask, &t.rows[u].mask, 16);
            memcpy(val, &t.rows[u].v, 16);
            for (int q = 0; q < m.n[j]; q++) {
                auto x = a.run(m.q[j][q], u, 7);
                assert((x.mask | 128 * (x.target < 0)) == mask[q]);
                assert(nxt[q] == (x.target < 0 ? 128 : m.id[u & 1][x.target]));
                if (x.target >= 0 || x.p.n)
                    assert(val[q] == Byte(x.p.x));
                X init = _mm_set1_epi8(q);
                Packet p;
                t.group(U(u) << 56, init, p);
                assert(Byte(p.v) == val[q]);
                U y = d.y[Byte(p.z)];
                assert((y >> 56) == (U)x.p.n);
                U pred = ((y & ~(U(255) | (U(255) << 56))) | val[q]);
                if (x.p.n)
                    pred |= U(Byte(y)) << (8 * x.p.n);
                U keep = x.target < 0 ? (U(1) << (8 * x.p.n)) - 1 : ~U(0);
                assert((pred & keep) == x.p.x);
                cells++;
            }
        }
    }
    void test(const Header &h) {
        Script s[6];
        Dictionary y[6];
        for (int g = 0; g < (int)h.t.size(); g++)
            if (!h.t[g].lut.empty()) {
                auto &l = h.t[g].lengths;
                s[g].build(l);
                y[g].build(s[g].m);
                check(s[g], l, y[g]);
            }
        auto rs = coalesce(h);
        vector<Packet> buf(h.size() + 1);
        vector<Dir> path(h.size() + 1);
        auto r =
            scan(h.data.v.data(), h.start, s, rs.data(), rs.size(), buf.data(), path.data());
        assert(r.at == h.end && r.words == h.size() && r.cuts <= r.words &&
               r.packets <= r.words);
        vector<Byte> a(r.words + 64);
        vector<uint16_t> b(a.size());
        assert(spell(buf.data(), path.data(), r.cuts, y, a.data()) == r.words);
        assert(spell(buf.data(), path.data(), r.cuts, y, b.data()) == r.words);
        assert(equal(h.symbol.begin(), h.symbol.end(), a.begin()));
        assert(equal(h.symbol.begin(), h.symbol.end(), b.begin()));
        symbols += r.words;
        cuts += r.cuts;
        packets += r.packets;
        int k = 0;
        for (int i = 0; i < r.cuts; i++) {
            auto [to, w, g, e] = path[i];
            extras += e >= 0;
            int gap = 0;
            for (; k < to; k++)
                for (int j = 0; j < 8; j++) {
                    int z = Byte(buf[k].z >> (8 * j));
                    zero += z == 0;
                    twice += !z && gap;
                    gap = !z;
                    mass += y[g].y[z] >> 56;
                }
        }
    }
};
int main(int argc, char **argv) {
    assert(argc == 2);
    Totals t;
    visit(argv[1], cin, [&](const Header &h) { t.test(h); });
    auto [l, c, w, k, p, e, z, f, m] = t;
    cout << "leaves " << l << " cells " << c << " symbols " << w << " segments " << k
         << " packets " << p << " extras " << e << " empty " << z << " consecutive " << f
         << " computed " << m << " bytes " << p * sizeof(Packet) + k * sizeof(Dir) << '\n';
}

#include "early.hpp"
using namespace ticket;
struct Tally {
    I cuts = 0, words = 0, pk = 0, tests = 0, stops = 0, no = 0, poison = 0, deep = 0,
      extras = 0;
    template <bool depth> void check(Program &t, const V &l) {
        t.build<depth>(l);
        Tree a(l, t.letters.H, true);
        const auto &s = t.slots;
        for (int u = 0; u < 256; u++) {
            Byte next[16];
            memcpy(next, t.row + u, 16);
            for (int j = 0; j < 16; j++) {
                int q = s.shape[u >> 7][j], m = 0;
                if (!q)
                    continue;
                for (int i = 0; i < 7; i++) {
                    int g = a.branch[q][(u >> (6 - i)) & 1];
                    if (g < 0) {
                        q = -1;
                        break;
                    }
                    if (!g)
                        m |= 1 << i;
                    q = g ? g : a.root;
                }
                int code = next[j];
                assert(t.mask(u, j) == m);
                assert(ticket::count<depth>(code) == (U)__builtin_popcount(m));
                assert((code >= 128) == (q < 0));
                if (q >= 0) {
                    assert(s.shape[u & 1][code & 15] == q);
                    if constexpr (depth)
                        if (m)
                            assert(s.enddepth[u & 1][code] == 6 - (31 - __builtin_clz(m)));
                } else
                    stops++;
                tests++;
            }
        }
    }
    template <bool depth> void visitBlock(const Header &h) {
        auto t = make_unique<Program[]>(6);
        for (int g = 0; g < (int)h.t.size(); g++)
            if (!h.t[g].lut.empty())
                check<depth>(t[g], h.t[g].lengths);
        auto run = coalesce(h);
        vector<Packet> buf(h.size() + 8);
        vector<Dir> dir(h.size() + 8);
        auto r = scan<depth>(h.data.v.data(), h.start, t.get(), run.data(), run.size(),
                             buf.data(), dir.data());
        vector<Packet> a(h.size() + 8);
        vector<Dir> b(h.size() + 8);
        auto z = early::scan(h.data.v.data(), h.start, t.get(), run.data(), run.size(),
                             a.data(), b.data());
        assert(z.at == r.at && z.words == r.words && z.packets == r.packets &&
               z.runs == r.runs);
        assert(!memcmp(a.data(), buf.data(), r.packets * sizeof(Packet)));
        assert(!memcmp(b.data(), dir.data(), r.runs * sizeof(Dir)));
        assert(h.end == r.at && h.size() == r.words);
        words += r.words;
        cuts += r.runs;
        pk += r.packets;
        // Only inspect the receipt and length-derived dictionary to obtain labels.
        int k = 0, w = 0;
        for (int l = 0; l < r.runs; l++) {
            auto [g, through, n, extra] = dir[l];
            auto &a = t[g];
            int before = start(a, buf[k].raw), d = 0;
            U raw = 0;
            bool ended = false;
            for (; k < through; k++) {
                auto p = buf[k];
                U c = ticket::count<depth>(p.state);
                for (int j = 0; j < 8; j++) {
                    if (ended)
                        break;
                    int b = Byte(p.raw >> (56 - 7 * j)) & 127;
                    raw = (raw << 7) | b;
                    U high = raw << (64 - 7 - d);
                    int amt = Byte(c >> (8 * j));
                    int code = Byte(p.state >> (8 * j));
                    int end;
                    if (code >= 128) {
                        assert(k + 1 == through);
                        poison++;
                        int miss = p.raw & 127;
                        assert(__builtin_popcount(miss) == amt);
                        end = miss ? 7 - (32 - __builtin_clz(miss)) : d + 7;
                        ended = true;
                    } else if constexpr (depth)
                        end = amt ? a.slots.enddepth[b & 1][code] : d + 7;
                    else {
                        int mask = atmask(a, p, before, j);
                        assert(__builtin_popcount(mask) == amt);
                        end = mask ? 7 - (32 - __builtin_clz(mask)) : d + 7;
                    }
                    int total = 0;
                    for (int i = 0; i < amt; i++) {
                        auto [z, y] = a.letters.get(high);
                        high <<= z;
                        total += z;
                        if (w < n) {
                            assert(y == h.symbol.at(w) && g == h.sel.at(w / 50));
                            w++;
                        }
                    }
                    assert(total + end == d + 7);
                    no += !amt;
                    d = end;
                    if (w == n)
                        ended = true;
                    if (!ended)
                        assert(d < a.letters.H);
                    deep += d >= 7;
                }
                before = p.state >> 56;
            }
            assert(w == n);
            if (extra >= 0) {
                assert(h.symbol.at(w) == extra && h.sel.at(w / 50) == g);
                extras++;
                w++;
            }
        }
        assert(w == r.words && k == r.packets);
    }
    void print() const {
        cout << "actions " << tests << " stops " << stops << " words " << words << " packets "
             << pk << " cuts " << cuts << " poison " << poison << " empty " << no << " deep "
             << deep << " escapes " << extras << " bytes "
             << pk * sizeof(Packet) + cuts * sizeof(Dir) << '\n';
    }
};
int main(int argc, char **argv) {
    assert(argc == 2);
    Tally simple, rich;
    visit(argv[1], cin, [&](const Header &h) {
        simple.visitBlock<false>(h);
        rich.visitBlock<true>(h);
    });
    simple.print();
    rich.print();
}

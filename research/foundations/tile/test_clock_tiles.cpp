#include "clock_tiles.hpp"
using namespace cone;
struct Tally {
    I words = 0, groups = 0, bits = 0, off = 0, starts = 0, miss = 0, empty = 0, tail = 0,
      switches = 0, all = 0, blocks = 0, maxgroups = 0;
    void check(const Input &a, int start, const Book *b, const vector<Stretch> &s, const V &pos,
               int end, const Header &cmp) {
        vector<U> buf(end - start + 1);
        Seen z = read_tiles(a.v.data(), start, b, s.data(), s.size(), buf.data());
        Seen y = read_tiles<false>(a.v.data(), start, b, s.data(), s.size(), buf.data());
        assert(z.at == end && z.words + 1 == (int)pos.size() && y.words == z.words &&
               y.at == z.at);
        int h = 0, i = 0, p = start, last = start;
        vector<array<V, 21>> perm(cmp.t.size());
        for (size_t g = 0; g < cmp.t.size(); g++) {
            auto &l = cmp.t[g].lengths;
            for (int c = 0; c < (int)l.size(); c++)
                perm[g][l[c]].push_back(c);
        }
        // Compare each spelling using just its two recovered limits, the occupied
        // canonical interval at this depth and the bytes of the payload.
        auto spell = [&](int next) {
            int g = s[h].book, d = next - last;
            assert(d > 0 && d <= 20);
            auto &ls = perm[g][d];
            int j = (1 << d) - 1 - int(a.peek(last, d));
            int rev = j - b[g].split[d];
            assert(rev >= 0 && rev < (int)ls.size());
            assert(ls[ls.size() - 1 - rev] == cmp.symbol.at(i));
        };
        int used = 0, goal = s[0].count;
        for (U *t = buf.data(); t < z.finish; t++) {
            U u = *t;
            int top = u >> 56;
            U mask = u & ((U(1) << 56) - 1);
            for (U m = mask; m; m &= m - 1) {
                spell(p + __builtin_ctzll(m) + 1);
                last = p + __builtin_ctzll(m) + 1;
                assert(i < z.words && last == pos[++i]);
                used++;
            }
            if (!top) {
                assert(mask && used < goal);
                p += 56;
            } else {
                assert(!(top & 128));
                if (int q = top & 63) {
                    assert(q <= 20);
                    miss++;
                    empty += !mask;
                    tail += last < p;
                    spell(last + q);
                    assert(i < z.words && pos[++i] == last + q);
                    last += q;
                    used++;
                }
                p = last;
                if (top & 64) {
                    switches++;
                    assert(used <= goal);
                    if (i < z.words) {
                        assert(used == goal && ++h < (int)s.size());
                        used = 0;
                        goal = s[h].count;
                    }
                } else
                    assert(used < goal);
            }
        }
        assert(i == z.words && p == end && ((z.finish[-1] >> 56) & 64));
        words += z.words;
        groups += z.finish - buf.data();
        bits += end - start;
        maxgroups = max(maxgroups, (I)(z.finish - buf.data()));
        blocks++;
    }
    void report() {
        cout << "blocks " << blocks << " symbols " << words << " bits " << bits << " groups "
             << groups << " maxgroups " << maxgroups << " stops " << miss << " empty " << empty
             << " back " << tail << " cuts " << switches << '\n';
    }
};
void tables(Book &b, const V &l) {
    b.build(l);
    Tree t(l, b.ceiling, true);
    for (int u = 0; u < 256; u++) {
        int a = u >> 7;
        Byte x[16], m[16];
        memcpy(x, &b.tab[u].next, 16);
        memcpy(m, &b.tab[u].mask, 16);
        for (int j = 0; j < b.ids[a]; j++) {
            int s = b.live[a][j], expect = 0;
            for (int i = 0; i < 7; i++) {
                int p = t.branch[s][u >> (6 - i) & 1];
                if (!p)
                    expect |= 1 << i;
                if (p == -1) {
                    s = -1;
                    expect |= 128;
                    break;
                }
                s = p == 0 ? t.root : p;
            }
            assert(expect == m[j] && x[j] == (s == -1 ? 128 : b.label[u & 1][s]));
        }
    }
}
int main(int argc, char **argv) {
    assert(argc == 2);
    Tally t;
    unique_ptr<Book[]> b(new Book[6]);
    visit(argv[1], cin, [&](const Header &h) {
        for (int i = 0; i < (int)h.t.size(); i++)
            if (!h.t[i].lut.empty())
                tables(b[i], h.t[i].lengths);
        t.check(h.data, h.start, b.get(), coalesce(h), h.position, h.end, h);
    });
    t.report();
}

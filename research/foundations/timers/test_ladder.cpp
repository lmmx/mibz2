#include "ladder.hpp"
#ifdef TIMED
#include "timed_orbit.hpp"
void verify(const ladder::Binary &u, const ladder::Tape &answer, int k, int window) {
    auto l = u.bytes();
    measure::Column col(l);
    decisions::Index ix(col);
    decisions::Bits mask(ix.n);
    mask.set(u.p);
    timed::Report z;
    timed::Solve s(ix, mask, window, z);
    auto &r = s.path(u.p);
    assert(r.to == u.p && int(r.word.size()) == ix.n);
    for (int j = 0; j < ix.n; j++)
        assert(r.word[j] == answer.bit(j));
    auto &e = z.roots;
    auto &t = z.timer;
    cerr << k << ',' << window << ',' << ix.n << ',' << e.contexts << ',' << e.periodic << ','
         << e.roots << ',' << e.chosen << ',' << e.nodes << ',' << e.leaves << ',' << z.active
         << ',' << t.depth << ',' << t.runs << ',' << t.pieces << ',' << t.bursts << ','
         << t.switches << ',' << z.batch.pieces << ',' << z.height << ',' << t.peak << endl;
}
#endif
using namespace ladder;
struct Cost {
    long long listed = -1, worst = -1, total = -1, singles = 0, checked = 0;
};
Cost dp(const Layers &z, const VV &phases) {
    int m = z.m, H = z.H * len;
    vector<vector<Byte>> mask;
    for (auto &v : phases) {
        V x = v, y(x.size());
        for (int i = 0; i < len; i++) {
            vector<Byte> b(m);
            int k = 0;
            for (int j = 0; j < m; j++)
                k += !(b[j] = (alphabet.x[x[j]] >> i) & 1);
            int t = 0;
            for (int j = 0; j < m; j++)
                y[b[j] ? k++ : t++] = x[j];
            mask.push_back(move(b));
            x.swap(y);
        }
    }
    Cost c;
    V d(m, H), e(m, H), freq(H + 1), s(m);
    VV runs(H, V(H + 1)), best(H, V(H + 1));
    for (int q = 2 * H - 1; q >= 0; q--) {
        int phase = q % H;
        const auto &a = mask[phase];
        int u = count(a.begin(), a.end(), Byte(0)), k = 0;
        for (int j = 0; j < m; j++)
            s[j] = a[j] ? u++ : k++;
        fill(freq.begin(), freq.end(), 0);
        for (int j = 0; j + 1 < m; j++) {
            e[j] = 0;
            if (a[j] == a[j + 1]) {
                assert(s[j] + 1 == s[j + 1]);
                e[j] = min(H, d[s[j]] + 1);
            }
            freq[e[j]]++;
        }
        e.swap(d);
        if (q >= H)
            continue;
        int r = 1, observed = 0;
        for (int l = 1; l <= H; l++) {
            int x = (q + l - 1) % H;
            if (x % len == 1 && x / len < z.h / 2)
                observed++;
            r += freq[l - 1];
            assert(4 * r >= z.b * observed);
            runs[q][l] = r;
            c.checked++;
            if (m == 256 && l <= 20) {

                if (l == 1 || l == 3 || l == 9 || l == 20) {
                    // Compare against composing the actual emitted words.
                    V v(m), who(m), tmp(m);
                    iota(who.begin(), who.end(), 0);
                    for (int i = 0; i < l; i++) {
                        auto &t = mask[(q + i) % H];
                        int a = 0, b = count(t.begin(), t.end(), Byte(0));
                        for (int j = 0; j < m; j++) {
                            int id = who[j];
                            v[id] = v[id] * 2 + t[j];
                            tmp[t[j] ? b++ : a++] = id;
                        }
                        tmp.swap(who);
                    }
                    int cnt = 1;
                    for (int j = 1; j < m; j++)
                        cnt += v[j] != v[j - 1];
                    assert(cnt == r);
                }
            }
        }
        c.singles += runs[q][1];
    }
    for (int l = 2; l <= H; l++) {
        for (int i = 0; i < H; i++) {
            int v = INT_MAX;
            for (int j = 1; j < l; j++) {
                int z = i + j;
                if (z >= H)
                    z -= H;
                v = min(v, best[i][j] + best[z][l - j]);
            }
            best[i][l] = runs[i][l] + v;
        }
    }
    c.listed = LLONG_MAX;
    c.worst = 0;
    c.total = 0;
    for (int i = 0; i < H; i++) {
        c.listed = min(c.listed, 1LL * best[i][H]);
        c.worst = max(c.worst, 1LL * best[i][H]);
        c.total += best[i][H];
    }
    assert(4 * c.listed >= 1LL * z.b * (z.h / 2) * (z.d - 1));
    assert(c.worst <= c.singles * bit_width(unsigned(H - 1)));
    return c;
}
void general(const Layers &z, mt19937 &gen) {
    V a(z.m), u(z.h);
    iota(u.begin(), u.end(), 0);
    for (int j = 0; j < z.b; j++) {
        shuffle(u.begin(), u.end(), gen);
        copy(u.begin(), u.end(), a.begin() + j * z.h);
    }
    vector<Tape> lists(z.h);
    for (int rank : a)
        for (int t = 0; t <= rank; t++)
            lists[t].push(t == rank, 1);
    assert(z.unpack([&](int t, int j, int k) { return lists[t].first(j, k); }) == a);
}
int main(int argc, char **argv) {
    mt19937 gen(154899);
#ifdef TIMED
    cerr << "k,window,n,contexts,periodic,roots,chosen,nodes,leaves,active,depth,runs,events,"
            "bursts,switches,pieces,height,peak"
         << endl;
#endif
    cout << "k,h,B,m,n,native,run_count,deposit_checks,single_runs,bracketing_min,bracketing_"
            "max,subproducts"
         << endl;
    for (int k = 8; k <= (argc > 1 ? atoi(argv[1]) : 16); k++) {
        Layers z(k);
        for (int j = 0; j < 20; j++)
            general(z, gen);
        V sw(z.m / 2);
        for (auto &x : sw)
            x = gen() & 1;
        VV phases;
        bool price = k == 8 || k == 10 || k == 13 || k == 16;
        int a;
        Binary u = z.column(sw, &a, price ? &phases : nullptr);
        long long words = 0;
        V ans = z.recognize(u, &words);
        assert(int(ans.size()) == z.m);
        for (int i = 0; i < z.m; i++)
            assert(ans[i] == (sw[i / 2] ^ (i % z.h)));
        auto out = z.emit(ans);
        if (k <= 16) {
            auto l = u.bytes();
            auto f = standard(l);
            int x = u.p;
            for (int i = 0; i < z.n; i++) {
                assert(l[x] == out.bit(i));
                x = f[x];
                assert((x == u.p) == (i + 1 == z.n));
            }
        }
#ifdef TIMED
        if (price)
            verify(u, out, k, argc > 2 ? atoi(argv[2]) : 32);
#endif
        Cost c;
        if (price)
            c = dp(z, phases);
        int r = runs(u.col);
        assert(r >= a);
        cout << k << ',' << z.h << ',' << z.b << ',' << z.m << ',' << z.n << ',' << a << ','
             << r << ',' << words << ',' << c.singles << ',' << c.listed << ',' << c.worst
             << ',' << c.checked << endl;
        for (int j = 0; j < (k <= 12 ? 30 : 2); j++) {
            int pos = gen() % z.n;
            auto &row = u.col.b[pos / 64];
            row ^= U(1) << (pos % 64);
            assert(z.recognize(u).empty());
            row ^= U(1) << (pos % 64);
        }
    }
}

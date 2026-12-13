// Fixed-output words, including partial pieces and unaligned block boundaries.
// Only regular and well-spaced 96 certificates, up to 255 alternatives each.
#include "weave_replay.hpp"
using Row = bitset<256>;
using A = array<U, 2>;
constexpr int K = 10;
constexpr array<int, K> windows = {1, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192};
int hexd(char c) {
    int v = (c <= '9' ? c - '0' : c - 'a' + 10);
    assert(v >= 0 && v < 16);
    return v;
}
Row decode(string raw, bool little) {
    if (!little)
        reverse(raw.begin(), raw.end());
    Row q;
    assert(raw.size() <= 64);
    for (int j = 0; j < int(raw.size()); j++) {
        int v = hexd(raw[j]);
        for (int b = 0; b < 4; b++)
            q[4 * j + b] = v >> b & 1;
    }
    return q;
}
template <class T> struct Elim {
    array<T, 256> at{};
    int r = 0;
    bool add(T x) {
        while (x.any()) {
            int i = x._Find_first();
            if (!at[i][i]) {
                r++;
                at[i] = x;
                return true;
            }
            x ^= at[i];
        }
        return false;
    }
};
struct Relations {
    int n, d;
    array<int, K> size;
    vector<Row> x;
    vector<V> use;
    Relations(istream &rel, const Case &c, const Stream &s) {
        int b;
        rel >> b >> n >> d;
        assert(rel && b == c.id && 0 < d && d <= n && n <= 255 && n == int(c.sel.size()) &&
               s.flip.size() == 96);
        for (int &i : size)
            rel >> i;
        assert(size[0] == d && is_sorted(size.rbegin(), size.rend()) && size.back() >= 0);
        string data;
        vector<Row> r;
        Elim<Row> yr;
        for (int i = 0; i < d; i++) {
            rel >> data;
            Row q = decode(data, false);
            assert(rel && (q >> n).none() && yr.add(q));
            use.emplace_back();
            for (int j = 0; j < n; j++)
                if (q[j])
                    use.back().push_back(j);
            r.push_back(q);
        }
        for (auto &j : c.sel) {
            x.push_back(decode(j, true));
            assert((x.back() >> 96).none());
        }
        V low, high;
        for (auto &f : s.flip) {
            low.push_back(*min_element(f.begin(), f.end()));
            high.push_back(*max_element(f.begin(), f.end()));
            if (low.size() > 1)
                assert(high[low.size() - 2] < low.back());
        }
        // At every precision independently re-create all projection
        // columns from bit supports. Verify their rank and annihilation.
        Elim<Row> base;
        for (int step = 0; step < K; step++) {
            int w = windows[step];
            for (int i = 0; i < 96; i++) {
                int j = i + 1;
                while (j < 96 && low[j] - high[i] < w)
                    j++;
                Row f;
                for (int t = i; t < j; t++)
                    f.set(t);
                unordered_map<Row, Row> p;
                for (int h = 0; h < n; h++) {
                    Row z = x[h] & f;
                    if (z.any())
                        p[z].set(h);
                }
                for (auto &[key, q] : p) {
                    if (base.add(q))
                        for (int u = 0; u < size[step]; u++)
                            assert(q.count() && ((q & r[u]).count() & 1) == 0);
                }
                if (base.r == n)
                    break;
            }
            assert(base.r == n - size[step]);
        }
    }
};
struct Counters {
    I observed = 0, changing = 0, words = 0, total = 0;
    int edge0 = 0, edge1 = 0;
    array<int, 65> hist{};
    void add(int j, int l, U r, U touched) {
        constexpr U mask = 0x0101010101010101ull;
        hist[r]++;
        total += r;
        words += touched != 0;
        observed += popcount(touched);
        if (!j)
            edge0 = touched != 0;
        if (j + 1 == l)
            edge1 = touched != 0;
        U x = touched;
        x |= x >> 4;
        x |= x >> 2;
        x |= x >> 1;
        changing += popcount(x & mask);
    }
};
struct Basis {
    U p[64] = {};
    int r = 0;
    void add(U x) {
        while (x) {
            U &v = p[countr_zero(x)];
            if (!v) {
                v = x;
                ++r;
                return;
            }
            x ^= v;
        }
    }
};
using Words = vector<U>;
void trial(int start, const Case &c, const Relations &r, const Y &truth) {
    int n = r.n, d = r.d, l = truth.size();
    int off = start % 8, words = (l + off + 7) / 8;
    V pos(c.w.size(), -1), succ(c.w.size());
    int h = 0;
    for (int i = 0; i < int(c.p.size()); i++) {
        int x = c.p[i];
        assert(pos.at(x) == -1);
        pos[x] = h;
        h += c.w[x];
        succ[x] = c.p[(i + 1) % c.p.size()];
    }
    assert(h == l);
    // Flat alternate bytes. Input CRC and stream integrity checked in weave_bzip.
    vector<Words> a(n + 1, Words(words));
    memcpy((Byte *)a[n].data() + off, truth.data(), l);
    Words changes(words, 0);
    for (int j = 0; j < n; j++) {
        int k = off, x = 0;
        Byte *dest = (Byte *)a[j].data();
        for (int u = 0; u < int(pos.size()); u++) {
            assert((x == 0) == (u == 0) && c.w[x] > 0 && k + c.w[x] <= off + l);
            memcpy(dest + k, truth.data() + pos[x], c.w[x]);
            k += c.w[x];
            x = succ[x];
            if (x && r.x[j][(x - 1) / 2])
                x = 1 + ((x - 1) ^ 1);
        }
        assert(k == off + l && !x);
        for (int i = 0; i < words; i++)
            changes[i] |= a[j][i] ^= a[n][i];
    }
    array<Counters, K + 1> sum;
    constexpr int stripe = 128;
    vector<array<U, stripe>> z(d);
    for (int t = 0; t < words; t += stripe) {
        int len = min(stripe, words - t);
        for (int j = 0; j < d; j++) {
            U *b = z[j].data();
            fill_n(b, stripe, U(0));
            for (int row : r.use[j]) {
                U *p = &a[row][t];
                for (int k = 0; k < len; k++)
                    b[k] ^= p[k];
            }
        }
        for (int k = 0; k < len; k++) {
            Basis basis;
            int j = 0;
            U y = 0;
            for (int i = K - 1; i >= 0; i--) {
                while (j < r.size[i]) {
                    U v = z[j++][k];
                    basis.add(v);
                    y |= v;
                }
                sum[i].add(t + k, words, basis.r, y);
            }
            assert(!(y & ~changes[t + k]));
            sum[K].add(t + k, words, 0, changes[t + k]);
        }
    }
    for (int i = 0; i <= K; i++) {
        auto &s = sum[i];
        cout << c.id << ',' << start << ',' << l << ',' << (i == K ? 0 : windows[i]) << ','
             << (i == K ? n : r.size[i]) << ',' << words << ',' << s.edge0 << ',' << s.edge1
             << ',' << s.words << ',' << s.changing << ',' << s.observed << ',' << s.total;
        for (int j : s.hist)
            cout << ',' << j;
        cout << '\n';
    }
    cout.flush();
}
int main(int argc, char **argv) {
    assert(argc == 6 || argc == 8);
    int lo = argc == 8 ? stoi(argv[6]) : 0, hi = argc == 8 ? stoi(argv[7]) : 431;
    ios::sync_with_stdio(false);
    ifstream answer(argv[2], ios::binary), shapes(argv[3]), orders(argv[4]), rel(argv[5]);
    assert(answer && shapes && orders && rel);
    vector<Case> tab(431);
    Case c;
    string line;
    getline(shapes, line);
    while (c.read(shapes))
        tab.at(c.id) = c;
    int k, r;
    while (orders >> k >> r >> line) {
        auto &t = tab.at(k).sel;
        assert(r == int(t.size() + 1));
        t.push_back(line);
    }
    assert(orders.eof());
    cout << "block,start,bytes,w,residual,words,left,right,with_signal,byte_signal,bit_signal,"
            "rank";
    for (int j = 0; j <= 64; j++)
        cout << ",r" << j;
    cout << '\n';
    phase::visit(argv[1], cin, [&](const Header &h, const Block &b) {
        if (b.n <= 500000) {
            answer.seekg(finish(oracle(b.last(), b.p)).size(), ios::cur);
            return;
        }
        auto &a = tab[b.id];
        assert(!a.p.empty() && a.id == b.id);
        int start = answer.tellg();
        Y y(accumulate(a.w.begin(), a.w.end(), 0));
        answer.read((char *)y.data(), y.size());
        assert(answer);
        if (b.id < lo || b.id >= hi)
            return;
        auto t = clock();
        Stream s(h, a);
        Relations rr(rel, a, s);
        trial(start, a, rr, y);
        cerr << b.id << ',' << 1000. * (clock() - t) / CLOCKS_PER_SEC << '\n';
    });
    assert(answer.peek() == EOF);
    assert(!(rel >> line));
}

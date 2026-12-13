#include "banks.hpp"
using namespace bank;
enum Fix { Full, First, Local, Free, Exact, Total };
struct Seen {
    struct cell {
        uint8_t e, q, n, d, w, u, z, mask;
    };
    vector<cell> entries;
    static int need(const vector<cell> &v, Fix f) {
        if (v.empty())
            return 0;
        if (!v[0].n)
            return 1;
        bitset<128> a;
        int high = 0;
        for (auto t : v) {
            if (f == Full)
                a.set(t.mask);
            else if (f == First)
                a.set(t.w);
            else if (f == Local)
                a.set(t.z);
            else {
                int cut = 0;
                for (auto j : v)
                    if (t.u == j.u)
                        cut++;
                high = max(high, cut);
            }
        }
        if (f == Local) {
            for (int x = 1; x < 128; x++)
                if (a.test(x)) {
                    int m = 0;
                    for (int k = 0; k <= 31 - __builtin_clz(x); k++)
                        m += a.test((1 << k) | (x & ((1 << k) - 1)));
                    high = max(m, high);
                }
        } else if (f == Full || f == First)
            high = a.count();
        return high;
    }
    explicit Seen(const Survey &t, int b) {
        for (int u = 0; u < (1 << b); u++) {
            // first-hit times possible for this raw address.
            bitset<8> seen;
            for (int q = 1; q <= t.a.root; q++) {
                auto z = t.a.run(q, u, b);
                if (z.target < 0)
                    continue;
                int w = z.mask ? __builtin_ctz(z.mask) + 1 : 0;
                if (w && seen.test(w))
                    continue;
                seen.set(w);
                int suffix = w ? (1 << (b - w)) | (u & ((1 << (b - w)) - 1)) : 0;
                int depth = w ? b - (32 - __builtin_clz(z.mask)) : 0;
                entries.push_back(cell{Byte(u & 1), Byte(z.target), Byte(z.p.n), Byte(depth),
                                       Byte(w), Byte(u), Byte(suffix), Byte(z.mask)});
            }
        }
        // For Local accept arbitrary left padding. Include all legal lengths
        // 1..W independent of spelling to see all z, also in contexts where
        // the final raw bit of the completion is forced.
        for (int k = 0; k < b; k++)
            if (b - k <= t.maxlen) {
                for (int x = 0; x < (1 << k); x++) {
                    auto z = t.a.run(t.a.root, x, k);
                    if (z.target < 0)
                        continue;
                    for (int e : {0, 1})
                        if (!k || (x & 1) == e)
                            padded.push_back(cell{Byte(e), Byte(z.target), Byte(z.p.n + 1),
                                                  Byte(0), Byte(b - k), Byte(0),
                                                  Byte((1 << k) | x), Byte(0)});
                }
            }
    }
    vector<cell> padded;
    Profiles profile(const Survey &t, int b, Fix f) const {
        Profiles p(t, b);
        p.hi = p.spread = p.best = 0;
        auto &src = f == Local ? padded : entries;
        for (int e = 0; e < 2; e++) {
            int s = 0, d = 0;
            for (auto &v : p.states[e]) {
                int sum = 0;
                for (int n = 0; n <= b; n++) {
                    if (!v.need[n])
                        continue;
                    vector<cell> a;
                    for (auto j : src)
                        if (j.e == e && j.q == v.q && j.n == n)
                            a.push_back(j);
                    if (f == Exact) {
                        int m = 0;
                        array<bitset<8>, 128> x{};
                        for (auto j : a) {
                            auto &at = x[j.u];
                            at.set(j.d);
                            m = max(m, int(at.count()));
                        }
                        v.need[n] = m;
                    } else if (n > 0 || f != Local)
                        v.need[n] = need(a, f);
                    sum += v.need[n];
                }
                p.hi = max(p.hi, sum);
                s += max(1, (sum + 7) / 8);
                d += max(1, *max_element(v.need.begin(), v.need.end()));
            }
            p.best = max(p.best, s);
            p.spread = max(p.spread, d);
        }
        return p;
    }
};
int main(int argc, char **argv) {
    assert(argc == 2);
    cout << "block,book,h,mass,lost,width,mode,best,direct,hard,mild,hi\n";
    visit(argv[1], cin, [&](const Header &h) {
        vector<V> cnt(h.t.size(), V(h.eob + 1));
        for (int j = 0; j < h.size(); j++)
            cnt[h.sel[j / 50]][h.symbol[j]]++;
        for (int j = 0; j < (int)cnt.size(); j++)
            if (!h.t[j].lut.empty()) {
                auto &l = h.t[j].lengths;
                int mass = accumulate(cnt[j].begin(), cnt[j].end(), 0);
                for (int k = h.t[j].width; k >= 1; k--) {
                    Survey t(l, k);
                    if (t.a.root <= 0)
                        break;
                    Profiles d(t);
                    if (d.width > 16)
                        continue;
                    int lost = mass;
                    for (int x : t.a.letters)
                        lost -= cnt[j][x];
                    Seen s(t, B);
                    for (auto f : {Full, First, Local, Free, Exact}) {
                        auto v = s.profile(t, B, f);
                        Plan a, b;
                        a.B = {1, 4, 2, 1, 0, 0, 0, 0};
                        cout << h.index << ',' << j << ',' << k << ',' << mass << ',' << lost
                             << ',' << d.width << ',' << int(f) << ',' << v.best << ','
                             << v.spread << ',' << a.price(v) << ',' << b.price(v) << ','
                             << v.hi << '\n';
                    }
                }
            }
    });
}

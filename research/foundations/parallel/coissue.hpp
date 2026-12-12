#pragma once
// Proof checker for "Bounded time forces migration or many starts".
// Trusted parameters, artificial mathematical columns. No bzip2 code.
#include <bits/stdc++.h>
#include "measure.hpp"

namespace coissue {
using namespace std;
using V = vector<int>;
using U = uint64_t;
using Wide = int64_t;
constexpr int alphabet = 12, len = 11;

struct Tape {
    int n = 0;
    vector<U> bits;
    int bit(int i) const {
        assert(0 <= i && i < n);
        return measure::bit(bits, i);
    }
    int count() const {
        int s = 0;
        for (U x : bits)
            s += popcount(x);
        return s;
    }
    int runs() const {
        int z = n > 0;
        for (int i = 0; i < n - 1; i += 64) {
            int h = min(64, n - 1 - i);
            z += popcount(measure::take(bits, i, h) ^ measure::take(bits, i + 1, h));
        }
        return z;
    }
    void send(U x, int w) {
        if (!w)
            return;
        assert(w > 0 && w <= 64 && Wide(n) + w + 63 < INT_MAX);
        bits.resize((n + w + 63) / 64);
        measure::put(bits, n, x & measure::low(w), w);
        n += w;
    }
    void run(int b, int w) {
        for (int i = 0; i < w; i += 64)
            send(-U(b), min(w - i, 64));
    }
    void append(const Tape &a) {
        for (int i = 0; i < a.n; i += 64)
            send(a.bits[i / 64], min(a.n - i, 64));
    }
    bool operator==(const Tape &) const = default;
};

struct Code {
    int word[alphabet]{}, suffix[alphabet][len]{};
    U block[4][32]{};
    int groups = 0;
    Code() {
        string str[alphabet];
        map<string, int> key;
        for (int c = 0; c < alphabet; c++) {
            string s = "001";
            for (int t = 3; t >= 0; t--) {
                s += char('0' + ((c >> t) & 1));
                s += '1';
            }
            assert(s.size() == len);
            str[c] = s;
            for (int i = 0; i < len; i++) {
                word[c] = word[c] * 2 + s[i] - '0';
                if (i)
                    key[s.substr(i)] = 0;
            }
        }
        for (auto &[s, v] : key)
            v = groups++;
        for (int c = 0; c < alphabet; c++)
            for (int j = 1; j < len; j++)
                suffix[c][j] = key.at(str[c].substr(len - j));
        for (int c = 0; c < 4; c++)
            for (int r = 0; r < 32; r++)
                for (int j = 0; j < 5; j++)
                    block[c][r] |= U(word[3 * c + ((r >> j) & 1)]) << (j * len);
    }
};
inline const Code cd;
struct Bin {
    int p;
    Tape column;
    bool operator==(const Bin &) const = default;
};

struct Report {
    int raw = 0, sections = 0, first = 0, second = 0;
    V raw_column;
};

struct Plan {
    int q, k, H, N, u, M, m, depth, height, n;
    int primary = -1;
    struct Key {
        string name;
        int d, r, b, l, level, base, size;
    };
    vector<Key> info;
    // rank of each lambda at the beginning of the suffix "1" section
    V place;
    static int rev(int x, int w) {
        unsigned v = __builtin_bswap32(x);
        v = ((v & 0x55555555u) << 1) | ((v >> 1) & 0x55555555u);
        v = ((v & 0x33333333u) << 2) | ((v >> 2) & 0x33333333u);
        v = ((v & 0x0f0f0f0fu) << 4) | ((v >> 4) & 0x0f0f0f0fu);
        return w ? int(v >> (32 - w)) : 0;
    }
    int lane(int i, int b, int d) const { return (i << (u + 1)) + (b ? 2 * k - 1 - d : d); }
    int channel(int x) const {
        int j = x % (2 * k);
        return min(j, 2 * k - 1 - j);
    }
    int mate(int x) const { return x ^ (2 * k << channel(x)); }
    int at(int i, int b, int d) const { return (b * k + d) * N + i; }
    explicit Plan(int q, int k, int H)
        : q(q), k(k), H(H), N(1 << q), u(countr_zero(unsigned(k))), M(q + u + 1), m(1 << M),
          depth(2 * H + 2 * u + 2 * k + 2), height(depth + 2 * M + 1 + 4), n(0), place(m, -1) {
        assert(1 <= k && has_single_bit(unsigned(k)) && k <= q && 1 <= H && H < 31 && q <= 18);
        assert(Wide(m) * height * len + 63 < INT_MAX);
        n = m * height * len;
        map<string, Key> keys;
        // Small sparse A trie. All leaf weights are independent of the switches.
        for (int d = 0; d < k; d++)
            for (int r = 0; r < (1 << d); r++)
                for (int b : {0, 1})
                    for (int l : {0, 1}) {
                        string path;
                        auto add = [&](int w, int z) {
                            for (int i = 0; i < w; i++)
                                path += char('0' + ((z >> i) & 1));
                        };
                        add(H, 0);
                        add(u, rev(d, u));
                        add(k, rev(r, k));
                        add(H, 0);
                        add(k, r);
                        add(u, d);
                        add(1, b);
                        add(1, l);
                        assert(int(path.size()) == depth);
                        string name = "2";
                        for (int i = 0; i <= depth; i++) {
                            auto &v = keys.try_emplace(name, Key{name, d, r, b, l, i, 0, 0})
                                          .first->second;
                            v.size += N >> (d + 1);
                            if (i < depth)
                                name.insert(name.begin(), path[i]);
                        }
                    }
        int cur = 0;
        for (auto &[s, v] : keys) {
            v.base = cur;
            if (v.level == 0)
                primary = cur;
            if (v.level == depth - 1) {
                int t = 0;
                for (int i = v.r; i < N; i += 1 << v.d) {
                    int x = lane(i, v.b, v.d);
                    assert(place[x] < 0);
                    place[x] = cur + t++;
                }
                assert(t == v.size);
            }
            cur += v.size;
            info.push_back(move(v));
        }
        assert(cur == (depth + 1) * m && primary >= 0);
        for (int a : place)
            assert(a >= 0);
    }

    bool valid(const V &sw) const {
        if (int(sw.size()) != m)
            return false;
        for (int x = 0; x < m; x++)
            if (sw[x] != (1 ^ sw[mate(x)]) || unsigned(sw[x]) > 1)
                return false;
        return true;
    }

    // Direct generation of compressed lists. Optional audit receives the old column.
    template <class F> void build(const V &sw, F send) const {
        assert(valid(sw));
        int cur = 0;
        auto write = [&](int c, int w) {
            assert(w >= 0);
            if (w) {
                send(c, w);
                cur += w;
            }
        };
        for (auto &a : info) {
            assert(a.base == cur);
            int t = a.level, d = a.d;
            int r0 = H + u, protect = r0 + k, dup = protect + H;
            if (t == depth)
                write(5, a.size);
            else if (t < H)
                write(0, a.size);
            else if (t < r0) {
                int w = k >> (t - H + 1);
                for (int i = 0; i < N; i++) {
                    write(0, w);
                    write(1, 2 * w);
                    write(0, w);
                }
            } else if (t < protect) {
                int z = protect - t;
                if (z > d)
                    write(0, a.size);
                else
                    for (int i = 0; i < N; i += 1 << d) {
                        write(0, 1 << z);
                        write(1, 1 << z);
                    }
            } else if (t < dup)
                write(0, a.size);
            else if (t < dup + k)
                write((a.r >> (t - dup)) & 1, a.size);
            else if (t < dup + k + u)
                write((d >> (t - dup - k)) & 1, a.size);
            else if (t == depth - 2)
                for (int i = 0; i < a.size / 2; i++) {
                    write(0, 1);
                    write(1, 1);
                }
            else {
                assert(t == depth - 1);
                for (int i = a.r; i < N; i += 1 << d)
                    write(sw[lane(i, a.b, d)], 1);
            }
            assert(cur == a.base + a.size);
        }
        V bycell(m + 1), bylane(m + 1);
        for (int x = 0; x < m; x++) {
            bylane[x + 1] = sw[x];
            int i = x / (2 * k);
            bycell[at(i, (x & k) != 0, channel(x)) + 1] = sw[x];
        }
        partial_sum(bycell.begin(), bycell.end(), bycell.begin());
        partial_sum(bylane.begin(), bylane.end(), bylane.begin());
        // Child counts on a dyadic block [lo,lo+2^width).
        auto portion = [](const V &v, int lo, int size, int l) {
            int ones = v[lo + size] - v[lo];
            return l ? ones : size - ones;
        };

        // Incoming order (lambda, b, d, r, t). B sorts by reversed x, then C undoes it.
        for (int section : {1, 2}) {
            int base = cur;
            auto rec = [&](auto &&self, int level, int pre) -> void {
                int size = m >> level;
                if (size == 1) {
                    write((section + 1) * 3 + 2, 1);
                    return;
                }
                self(self, level + 1, pre);
                self(self, level + 1, pre | (1 << level));
                int start = cur;
                if (section == 2) {
                    write(6, size / 2);
                    write(7, size / 2);
                } else if (level < q) {
                    int z = q - level, first = pre << z;
                    for (int l : {0, 1})
                        for (int b : {0, 1})
                            for (int d = 0; d < k; d++) {
                                if (z > d + 1) {
                                    int count = 1 << (z - d - 2);
                                    for (int r = 0; r < (1 << d); r++) {
                                        write(3, count);
                                        write(4, count);
                                    }
                                } else if (z == d + 1) {
                                    for (int r = 0; r < (1 << d); r++)
                                        write(3 + (sw[lane(first + r, b, d)] ^ l), 1);
                                } else {
                                    int middle = 1 << (z - 1);
                                    write(3, portion(bycell, at(first, b, d), middle, l));
                                    write(4,
                                          portion(bycell, at(first + middle, b, d), middle, l));
                                }
                            }
                } else {
                    int first = pre * size;
                    for (int l : {0, 1})
                        for (int b : {0, 1})
                            for (int y : {0, 1}) {
                                int bit = b ^ y, lo = first + bit * (size / 2);
                                if (int(bool(lo & k)) != b)
                                    continue;
                                write(3 + bit, portion(bylane, lo, size / 2, l));
                            }
                }
                assert(cur - start == size);
            };
            rec(rec, 0, 0);
            assert(cur - base == (M + 1) * m);
        }
        // J leaves spell A's separator. Its root rotates the last lane to the front.
        write(2, m);
        write(10, m - 1);
        write(9, 1);
        assert(cur == m * height);
    }

    Bin column(const V &sw, Report *rep = nullptr) const {
        int total = 0, last = -1;
        vector<Tape> parts(cd.groups);
        build(sw, [&](int c, int w) {
            if (rep) {
                rep->raw += c != last;
                rep->sections++;
                rep->first += total < (depth + 1) * m;
                rep->second += total >= (depth + 1) * m && total < (depth + M + 2) * m;
                rep->raw_column.insert(rep->raw_column.end(), w, c);
                last = c;
            }
            total += w;
            for (int j = 1; j < len; j++)
                parts[cd.suffix[c][j]].run((cd.word[c] >> j) & 1, w);
        });
        Bin ans{primary, {}};
        ans.column.run(1, total);
        for (auto &t : parts)
            ans.column.append(t);
        assert(ans.column.n == n);
        return ans;
    }

    V recognize(const Bin &z) const {
        if (z.column.n != n || z.p != primary)
            return {};
        int low = n - z.column.count();
        if (low + m * height > n)
            return {};
        V sw(m);
        for (int x = 0; x < m; x++)
            sw[x] = z.column.bit(low + place[x]);
        if (!valid(sw) || !(column(sw) == z))
            return {};
        return sw;
    }

    Tape emit(const V &sw) const {
        assert(valid(sw));
        Tape y;
        for (int x = 0; x < m; x++) {
            int i = x / (2 * k), b = (x & k) != 0, d = channel(x), r = i % (1 << d);
            auto add = [&](int sec, int number, int count) {
                for (int p = 0; p < count; p += 5)
                    y.send(cd.block[sec][(number >> p) & 31], len * min(count - p, 5));
            };
            auto sep = [&](int sec) { y.send(cd.word[3 * sec + 2], len); };
            add(0, 0, H);
            add(0, rev(d, u), u);
            add(0, rev(r, k), k);
            add(0, 0, H);
            add(0, r, k);
            add(0, d, u);
            add(0, b + 2 * sw[x], 2);
            sep(1);
            add(1, rev(x, M), M);
            sep(2);
            add(2, x, M);
            sep(3);
            add(3, x != m - 1, 1);
            sep(0);
        }
        assert(y.n == n);
        return y;
    }
};
} // namespace coissue

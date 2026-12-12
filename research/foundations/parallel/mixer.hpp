#pragma once
// Repeated ordered ports. Mathematical input, no bzip2 claims.
#include "coissue.hpp"
namespace mixer {
using namespace std;
using coissue::alphabet;
using coissue::Bin;
using coissue::cd;
using coissue::len;
using coissue::Tape;
using coissue::U;
using coissue::V;
using Y = vector<uint8_t>;
using Big = __uint128_t;
using Long = int64_t;

int fan(int gen, int bits, int key, bool inv) {
    int n = 1 << bits, x = key >> bits, y = key & (n - 1);
    int u = gen / 2, step = ((gen & 1) ^ inv) ? -1 : 1;
    if (u == 0)
        x += step;
    if (u == 1)
        y += step;
    if (u == 2)
        x += step * 4 * y;
    if (u == 3)
        y += step * 4 * x;
    return ((x & (n - 1)) << bits) | (y & (n - 1));
}
int unswapped_first(int gen, int bits, int key) {
    if (gen / 2 != 0 && gen / 2 != 2)
        return key;
    return ((key & ((1 << bits) - 1)) << bits) | (key >> bits);
}
int log_exact(int a) {
    assert(a >= 1 && has_single_bit(unsigned(a)));
    return countr_zero(unsigned(a));
}
struct Graph {
    int k, g, h, layers, N, Q, X, idbits, stage;
    Graph(int k, int g)
        : k(k), g(g), h(log_exact(k)), layers(log_exact(g)), N(1 << (2 * k)),
          Q(5 + 2 * k + layers + h), X(1 << Q), idbits(Q + 1), stage(2 * k + idbits + 2 * Q) {
        assert(h % 2 == 0 && g >= 2 && Q <= 24 && stage <= 120);
    }
    int port(int cell, int layer, int d, int out, int gen) const {
        return (((cell * g + layer) * k + d) * 2 + out) * 16 + gen;
    }
    // All directed edges, given their tail and head positions in the row.
    template <class F> void edges(F use) const {
        for (int i = 0; i < N; i++)
            for (int d = 0; d < k; d++)
                for (int gen = 0; gen < 16; gen++) {
                    for (int j = 0; j < g - 1; j++) {
                        int to = fan(gen, h / 2, d, false);
                        use(port(i, j, d, 1, gen), port(i, j + 1, to, 0, gen), true);
                    }
                    if (!((i >> (2 * d)) & 1)) {
                        int width = 1 << (2 * d);
                        int to = (i & -width) + width + fan(gen, d, i & (width - 1), false);
                        use(port(i, g - 1, d, 1, gen), port(to, 0, d, 0, gen), false);
                    }
                }
    }
    // In contrast, this is computed locally on a single endpoint.
    int edge_id(int x) const {
        int gen = x % 16, o = x / 16 % 2, d = x / 32 % k, j = x / (32 * k) % g,
            i = x / (32 * k * g);
        int tag, key;
        if ((o && j == g - 1) || (!o && j == 0)) {
            bool actual = ((i >> (2 * d)) & 1) != o;
            if (actual) {
                tag = g - 1;
                int u = i & ((1 << (2 * d)) - 1);
                if (!o)
                    u = fan(gen, d, u, true);
                u = unswapped_first(gen, d, u);
                key = d * N + ((i >> (2 * d + 1)) << (2 * d)) + u;
            } else {
                tag = g;
                key = d * N + i;
            }
        } else {
            tag = j - (!o);
            int u = o ? d : fan(gen, h / 2, d, true);
            key = i * k + unswapped_first(gen, h / 2, u);
        }
        return (tag * 16 + gen) * (k * N) + key;
    }
    int bit(int x, int t) const {
        assert(0 <= t && t < stage);
        if (t < k)
            return 0;
        t -= k;
        if (t < idbits)
            return (edge_id(x) >> (idbits - 1 - t)) & 1;
        t -= idbits;
        if (t < k)
            return 0;
        t -= k;
        return (x >> (t < Q ? Q - 1 - t : t - Q)) & 1;
    }
    int census() const {
        V mark(X, -1), who(1 << idbits, -1);
        int total = 0;
        edges([&](int x, int y, bool) {
            assert(x < y && mark[x] == -1 && mark[y] == -1 && edge_id(x) == edge_id(y));
            mark[x] = y;
            mark[y] = x;
            total++;
        });
        for (int x = 0; x < X; x++) {
            int tag = edge_id(x);
            assert(0 <= tag && tag < int(who.size()));
            if (who[tag] < 0) {
                assert(mark[x] < 0 || mark[x] > x);
                who[tag] = x;
            } else
                assert(who[tag] == mark[x]);
        }
        return total;
    }
};

struct Dimensions : Graph {
    int s, G, l, L, m, M, ha, height, n, prim;
    Dimensions(int k, int g, int s, int copies)
        : Graph(k, g), s(s), G(copies), l(log_exact(G)), L(s * Q), m(1 << (l + L)), M(1 << L),
          ha(s * stage + 1 + l), height(ha + 2 * L + l + 5), n(0), prim(ha * m) {
        assert(s >= 1 && L + l <= 22 && Long(height) * m * len + 64 < INT_MAX);
        n = height * m * len;
    }
    // The f spelling in the original small alphabet.
    Y raw(const V &lam) const {
        Y a;
        a.reserve(n / len);
        auto emit = [&](int tag, int v, int width, bool hi) {
            for (int j = 0; j < width; j++)
                a.push_back(tag + ((v >> (hi ? width - 1 - j : j)) & 1));
        };
        for (int x = 0; x < m; x++) {
            int z = x / G, c = x % G;
            for (int j = 0; j < s; j++) {
                int d = (z >> (Q * j)) & (X - 1);
                emit(0, 0, k, true);
                emit(0, edge_id(d), idbits, true);
                emit(0, 0, k, true);
                emit(0, d, Q, true);
                emit(0, d, Q, false);
            }
            a.push_back(lam[x]);
            emit(0, c, l, true);
            a.push_back(5);
            emit(3, z, L, true);
            a.push_back(8);
            emit(6, x, L + l, false);
            a.push_back(11);
            a.push_back(9 + (x != m - 1));
            a.push_back(2);
        }
        assert(int(a.size()) == n / len);
        return a;
    }
    // Shared prefix in each G-copy group is assembled only once.
    Tape spell(const V &lam) const {
        Tape out;
        auto emit = [&](Tape &a, int sect, int v, int width, bool hi = false) {
            if (hi)
                v = coissue::Plan::rev(v, width);
            for (int j = 0; j < width; j += 5)
                a.send(cd.block[sect][(v >> j) & 31], len * min(5, width - j));
        };
        for (int z = 0; z < M; z++) {
            Tape t;
            for (int j = 0; j < s; j++) {
                int d = (z >> (Q * j)) & (X - 1);
                emit(t, 0, 0, k);
                emit(t, 0, edge_id(d), idbits, true);
                emit(t, 0, 0, k);
                emit(t, 0, d, Q, true);
                emit(t, 0, d, Q);
            }
            for (int x = z * G; x < (z + 1) * G; x++) {
                out.append(t);
                emit(out, 0, lam[x], 1);
                emit(out, 0, x % G, l, true);
                out.send(cd.word[5], len);
                emit(out, 1, z, L, true);
                out.send(cd.word[8], len);
                emit(out, 2, x, L + l);
                out.send(cd.word[11], len);
                emit(out, 3, x != m - 1, 1);
                out.send(cd.word[2], len);
            }
        }
        assert(out.n == n);
        return out;
    }
};

// Independent circular sorter. Rotation at i reads a[i-1],a[i-2],... . Thus the
// preceding column in this order reads a[i] and f takes i to i+1.
Y circular(const Y &a, int &primary) {
    int n = a.size();
    V order(n), temp(n), mark(n), buffer(n);
    V freq(max(n, alphabet) + 2);
    for (int c : a)
        freq[c + 1]++;
    partial_sum(freq.begin(), freq.begin() + alphabet + 1, freq.begin());
    for (int i = 0; i < n; i++) {
        mark[i] = a[i ? i - 1 : n - 1];
        order[freq[mark[i]]++] = i;
    }
    int kinds = alphabet;
    for (int d = 1; d < n && kinds < n; d *= 2) {
        fill(freq.begin(), freq.begin() + kinds + 1, 0);
        for (int j = 0; j < n; j++) {
            int x = order[j] + d;
            if (x >= n)
                x -= n;
            temp[j] = x;
            freq[mark[x] + 1]++;
        }
        partial_sum(freq.begin(), freq.begin() + kinds + 1, freq.begin());
        for (int x : temp)
            order[freq[mark[x]]++] = x;
        int c = -1, p = -1, q = -1;
        for (int x : order) {
            int i = mark[x], j = mark[x >= d ? x - d : n + x - d];
            c += p != i || q != j;
            buffer[x] = c;
            p = i;
            q = j;
        }
        mark.swap(buffer);
        kinds = c + 1;
    }
    assert(kinds == n);
    Y result(n);
    for (int i = 0; i < n; i++) {
        result[i] = a[order[i]];
        if (!order[i])
            primary = i;
    }
    return result;
}

Tape encode(const Y &v) {
    vector<Tape> by(cd.groups);
    // Process whole equal-letter runs.
    for (int i = 0, n = v.size(), j; i < n; i = j) {
        j = i + 1;
        while (j < n && v[i] == v[j])
            j++;
        int c = v[i];
        for (int k = 1; k < len; k++)
            by[cd.suffix[c][k]].run((cd.word[c] >> k) & 1, j - i);
    }
    Tape ans;
    ans.run(1, v.size());
    for (auto &part : by)
        ans.append(part);
    return ans;
}
Y recover(const Tape &t) {
    int n = t.n / len;
    if (n * len != t.n)
        return {};
    // A packed pullback of the next bit through the binary rank permutation.
    measure::Level g(t.bits, t.n);
    auto a = t.bits;
    vector<uint16_t> codes(n);
    for (int d = 0; d < len; d++) {
        for (int x = 0; x < n; x++)
            codes[x] |= int(measure::bit(a, x)) << d;
        if (d + 1 < len)
            a = g.send(a, false);
    }
    int decode[1 << len];
    fill(begin(decode), end(decode), -1);
    for (int j = 0; j < alphabet; j++)
        decode[cd.word[j]] = j;
    Y orig(n);
    for (int x = 0; x < n; x++) {
        int v = decode[codes[x]];
        if (v < 0)
            return {};
        orig[x] = v;
    }
    if (!(encode(orig) == t))
        return {};
    return orig;
}

struct Reject {};
void check(bool ok) {
    if (!ok)
        throw Reject{};
}
struct Cost {
    Long nodes = 0, lits = 0, choice_runs = 0, patterns = 0, probes = 0, visits = 0;
};
struct Range {
    int at, n;
};
struct Verifier {
    const Dimensions &d;
    const Y &col;
    Cost &cost;
    V lam, perm, count;
    vector<measure::Bits> bits;
    vector<measure::Directory> pre;
    int start[alphabet + 1]{};
    Verifier(const Dimensions &g, const Y &input, Cost &stats)
        : d(g), col(input), cost(stats), lam(d.m, -1), perm(d.X), count(d.G * (d.M + 1)),
          bits(alphabet, measure::blank(input.size())) {
        iota(perm.begin(), perm.end(), 0);
        for (int i = 0; i < int(input.size()); i++) {
            measure::mark(bits[input[i]], i);
            start[input[i] + 1]++;
        }
        for (auto &m : bits)
            pre.emplace_back(m);
        partial_sum(begin(start), end(start), begin(start));
    }
    int before(int c, int pos) {
        assert(c < alphabet && pos >= 0 && pos <= int(col.size()));
        cost.probes++;
        return start[c] + pre[c].ones(bits[c], pos);
    }
    Range child(Range p, int c) {
        int at = before(c, p.at);
        return {at, before(c, p.at + p.n) - at};
    }
    void node(Range p, int expected) {
        check(p.n == expected && expected > 0);
        cost.nodes++;
        cost.visits += p.n;
    }
    void run(int &x, int c, int n) {
        if (!n)
            return;
        check(n > 0 && before(c, x + n) - before(c, x) == n);
        x += n;
        cost.choice_runs++;
    }
    void uniform(Range p, int c) {
        int x = p.at;
        run(x, c, p.n);
    }
    Range root(int c) {
        int x = 3 * c + 2;
        check(start[x + 1] - start[x] == d.m);
        return {start[x], d.m};
    }
    void copies(int z, Range p) {
        node(p, d.G);

        for (int c = 0; c < d.G; c++) {
            int v = col[p.at + c];
            check(v < 2);
            lam[z * d.G + c] = v;
            count[c * (d.M + 1) + z + 1] = v;
        }
        cost.lits += d.G;
        // Increasing subsequence of copy numbers on each side of lambda.
        V prefix(d.G + 1);
        for (int c = 0; c < d.G; c++)
            prefix[c + 1] = prefix[c] + lam[z * d.G + c];
        for (int b : {0, 1}) {
            auto verify = [&](auto &&self, Range q, int lo, int width) -> void {
                int v = prefix[lo + width] - prefix[lo];
                int num = b ? v : width - v;
                if (!num) {
                    check(q.n == 0);
                    return;
                }
                node(q, num);
                if (width == 1) {
                    uniform(q, 5);
                    return;
                }
                int half = width / 2, first = prefix[lo + half] - prefix[lo];
                int left = b ? first : half - first;
                int at = q.at;
                run(at, 0, left);
                run(at, 1, num - left);
                self(self, child(q, 0), lo, half);
                self(self, child(q, 1), lo + half, half);
            };
            verify(verify, child(p, b), 0, d.G);
        }
    }
    void step(Range p, const V &digit, int level, int prior, int power) {
        // Rebuild the one-frame template per prefix. In total O(k*M).
        if (level == d.stage) {
            assert(digit.size() == 1);
            int next = prior + power * digit[0];
            power *= d.X;
            if (power == d.M)
                copies(next, p);
            else
                step(p, perm, 0, next, power);
            return;
        }
        int frames = d.M / (power * d.X);
        node(p, int(digit.size()) * frames * d.G);
        V take[2], symbols, lens;
        for (int x : digit) {
            int b = d.bit(x, level);
            take[b].push_back(x);
            if (symbols.empty() || symbols.back() != b) {
                symbols.push_back(b);
                lens.push_back(0);
            }
            lens.back() += d.G;
            cost.patterns++;
        }
        if (lens.size() == 1)
            uniform(p, symbols.front());
        else {
            int z = p.at;
            for (int f = 0; f < frames; f++)
                for (int i = 0; i < int(lens.size()); i++)
                    run(z, symbols[i], lens[i]);
            assert(z == p.at + p.n);
        }
        for (int b : {0, 1})
            if (!take[b].empty())
                step(child(p, b), take[b], level + 1, prior, power);
    }

    void e_section(Range p, int lo, int width) {
        node(p, d.G * width);
        if (width == 1) {
            uniform(p, 8);
            return;
        }
        int at = p.at;
        for (int key = 0; key < d.G; key++) {
            int c = coissue::Plan::rev(key, d.l);
            for (int b : {0, 1})
                for (int y : {0, 1}) {
                    int base = c * (d.M + 1) + lo + y * (width / 2);
                    int n = count[base + width / 2] - count[base];
                    run(at, 3 + y, b ? n : width / 2 - n);
                }
        }
        assert(at == p.at + p.n);
        e_section(child(p, 3), lo, width / 2);
        e_section(child(p, 4), lo + width / 2, width / 2);
    }
    void f_section(Range p, int w) {
        node(p, w);
        if (w == 1) {
            uniform(p, 11);
            return;
        }
        int reps = w > d.M ? d.M : 1;
        int at = p.at;
        for (int k = 0; k < reps; k++) {
            run(at, 6, w / 2 / reps);
            run(at, 7, w / 2 / reps);
        }
        f_section(child(p, 6), w / 2);
        f_section(child(p, 7), w / 2);
    }
    void j_section(Range p) {
        node(p, d.m);
        int at = p.at;
        run(at, 10, p.n - 1);
        run(at, 9, 1);
        for (int b : {0, 1}) {
            Range f = child(p, 9 + b);
            node(f, b ? d.m - 1 : 1);
            uniform(f, 2);
        }
    }
    void test(int prim) {
        auto a = root(0);
        check(a.at == prim);
        step(a, perm, 0, 0, 1);
        for (int c = 0; c < d.G; c++) {
            int x = c * (d.M + 1);
            partial_sum(count.begin() + x, count.begin() + x + d.M + 1, count.begin() + x);
        }
        e_section(root(1), 0, d.M);
        f_section(root(2), d.m);
        j_section(root(3));
        check(cost.visits == int(col.size()));
    }
};

V invert(const Bin &z, const Dimensions &d, Cost &cost) {
    if (z.column.n != d.n || z.p != d.prim)
        return {};
    auto v = recover(z.column);
    if (v.empty())
        return {};
    try {
        Verifier r(d, v, cost);
        r.test(z.p);
        return move(r.lam);
    } catch (Reject &) {
        return {};
    }
}

} // namespace mixer

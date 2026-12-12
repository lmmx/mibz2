#pragma once
#include "data.hpp"
namespace dualread {
using V = vector<int>;
using U = uint32_t;
using Y = vector<Byte>;
using Three = array<int, 3>;

struct Cases {
    vector<V> row;
    explicit Cases(const string &file) : row(431) {
        ifstream f(file);
        string s;
        assert(getline(f, s) && s == "block\tselections");
        int n = 0;
        while (getline(f, s)) {
            replace(s.begin(), s.end(), ',', ' ');
            istringstream line(s);
            int b;
            line >> b;
            assert(b >= 0 && b < int(row.size()) && row[b].empty());
            for (int x; line >> x;)
                row[b].push_back(x);
            assert(!row[b].empty());
            n++;
        }
        assert(n == 233);
    }
};

int jumps(const V &plan, const V &order) {
    int p = plan.size();
    V at(p, -1);
    int a = 0;
    for (int i = 0; i < p; i++) {
        assert(at[plan[i]] < 0);
        at[plan[i]] = i;
    }
    for (int j = 1; j < p; j++)
        a += at[order[j - 1]] + 1 != at[order[j]];
    return a;
}
V identity(int n) {
    V a(n);
    iota(a.begin(), a.end(), 0);
    return a;
}

struct Pair {
    int p, t;
    V by, alt;
    V base, second;
    U good = 0;
    uint64_t tested = 0;
    vector<Three> triples;
    explicit Pair(vector<Three> tr)
        : p(3 * tr.size() + 1), t(tr.size()), by(p, -1), alt(p), base(identity(p)),
          triples(move(tr)) {
        assert(0 <= t && t <= 30);
        int id = 0;
        for (auto h : triples) {
            for (int j = 0; j < 3; j++) {
                int x = h[j];
                assert(x > 0 && x < p && by[x] < 0);
                by[x] = id;
                alt[x] = h[(j + 1) % 3];
            }
            id++;
        }
        assert(path((U(1) << t) - 1, second));
        assert(jumps(base, second) == 3 * t);
    }
    bool path(U mask, V &v) const {
        v.clear();
        int x = 0;
        while (int(v.size()) < p) {
            v.push_back(x);
            if (x == p - 1)
                return int(v.size()) == p;
            x++;
            if ((mask >> by[x]) & 1)
                x = alt[x];
        }
        return false;
    }

    bool search(int s, V &v) {
        assert(0 <= s && s <= t);
        U mask = (U(1) << s) - 1;
        do {
            tested++;
            if (path(mask, v)) {
                good = mask;
                assert(jumps(v, base) == 3 * s && jumps(v, second) == 3 * (t - s));
                return true;
            }
            assert(mask);
            U small = mask & -mask, above = mask + small;
            mask = above | (((above ^ mask) / small) >> 2);
        } while (mask < (U(1) << t));
        return false;
    }
    V adjust(V v) const {
        V loc(p);
        for (int j = 0; j < p; j++)
            loc[v[j]] = j;
        for (int x = 1; x < p; x++) {
            if ((good >> by[x]) & 1)
                continue;
            int a = loc[x], b = loc[alt[x]];
            if (a >= b)
                continue;
            assert(a > 0);
            rotate(v.begin(), v.begin() + a, v.begin() + b);
            int s = popcount(good);
            assert(jumps(v, base) == 3 * s + 2 && jumps(v, second) == 3 * (t - s) - 1);
            return v;
        }
        assert(false);
        return {};
    }
};

struct Instance {
    // The triple indices refer to the input maximal runs of L, in zero-based order.
    vector<Three> tr;
    V byrow, raw, rank, start;
    Y spelling;
    Instance(const Block &b, const V &indices) {
        Y l = b.last();
        V f = standard(l), psi(b.n), time(b.n, -1);
        for (int i = 0; i < b.n; i++)
            psi[f[i]] = i;
        spelling.resize(b.n);
        int x = b.p;
        for (int i = 0; i < b.n; i++) {
            assert(time[x] < 0);
            time[x] = i;
            x = psi[x];
            spelling[i] = l[x];
        }
        assert(x == b.p);
        V head;
        for (int i = 0; i < b.n; i++)
            if (!i || l[i] != l[i - 1])
                head.push_back(i);
        head.push_back(b.n);
        rank.push_back(b.p);
        for (int j : indices) {
            assert(j + 3 < int(head.size()) && head[j] + 3 == head[j + 3]);
            for (int i = 0; i < 3; i++)
                rank.push_back(head[j] + i);
        }
        int p = rank.size();
        sort(rank.begin(), rank.end(), [&](int a, int b) { return time[a] < time[b]; });
        assert(unique(rank.begin(), rank.end()) == rank.end());
        byrow = identity(p);
        sort(byrow.begin(), byrow.end(), [&](int a, int b) { return rank[a] < rank[b]; });
        for (int a : rank)
            start.push_back(time[a]);
        start.push_back(b.n);
        for (int i : indices) {
            Three h;
            for (int j = 0; j < 3; j++)
                h[j] =
                    lower_bound(start.begin(), start.end(), time[head[i] + j]) - start.begin();
            sort(h.begin(), h.end());
            tr.push_back(h);
        }
        for (int i = 0; i < p; i++)
            raw.push_back(start[i + 1] - start[i]);
    }
};

struct Digest {
    static array<U, 256> table() {
        array<U, 256> t;
        for (int i = 0; i < 256; i++) {
            U h = U(i) << 24;
            for (int j = 0; j < 8; j++)
                h = (h << 1) ^ ((h >> 31) * 0x04c11db7u);
            t[i] = h;
        }
        return t;
    }
    U crc = ~U(0);
    uint64_t fold = 0, word = 0;
    int bytes = 0;
    void add(Byte a) {
        static const auto lut = table();
        crc = (crc << 8) ^ lut[(crc >> 24) ^ a];
        word |= uint64_t(a) << ((bytes & 7) * 8);
        if ((++bytes & 7) == 0) {
            fold += word;
            word = 0;
        }
    }
    uint64_t value() const {
        uint64_t f = fold;
        for (uint64_t w = word; w; w >>= 8)
            f += w & 255;
        return f;
    }
};
// Render once with no copy at any seam. RLE1 is parsed inside the pieces.
struct Loan {
    V from, to;
    Y data;
    int short_raw = INT_MAX, short_final = INT_MAX;
    Loan(const Instance &z, const V &order) : from(order.size()), to(order.size()) {
        data.reserve(z.spelling.size() + 1024);
        for (int i : order) {
            from[i] = data.size();
            int k = 0, c = -1;
            for (int j = z.start[i]; j < z.start[i + 1]; j++) {
                int a = z.spelling[j];
                if (k == 4) {
                    data.insert(data.end(), a, c);
                    k = 0;
                    c = -1;
                } else {
                    data.push_back(a);
                    k = a == c ? k + 1 : 1;
                    c = a;
                }
            }
            assert(k != 4);
            to[i] = data.size();
            assert(to[i] > from[i]);
            short_raw = min(short_raw, z.raw[i]);
            short_final = min(short_final, to[i] - from[i]);
        }
    }
    struct Obs {
        int ranges = 0, mod8 = 0;
        uint64_t value = 0;
    };
    Obs read(const V &order, ofstream &out, U crc) const {
        Obs o;
        Digest d;
        int a = -1, b = -1;
        auto consume = [&]() {
            if (a < 0)
                return;
            o.ranges++;
            o.mod8 += (d.bytes % 8) != 0;
            out.write(reinterpret_cast<const char *>(&data[a]), b - a);
            for (int i = a; i < b; i++)
                d.add(data[i]);
        };
        for (int i : order) {
            if (b != from[i]) {
                consume();
                a = from[i];
            }
            b = to[i];
        }
        consume();
        assert(~d.crc == crc && d.bytes == int(data.size()));
        o.value = d.value();
        return o;
    }
};
} // namespace dualread

#pragma once
#include "history.hpp"
namespace crossing {
using namespace history;
using V = vector<int>;
inline V seq(int n) {
    V v(n);
    iota(v.begin(), v.end(), 0);
    return v;
}
// One materialized matrix of (destination, data) records.
// Tests simulate transposition of cells, without assuming a RAM speedup.
struct Link {
    int dest = -1, value = -1;
};
struct Matrix {
    int R, maxload;
    vector<Link> grid;
    V howmany;
    Matrix(int R, int maxload)
        : R(R), maxload(maxload), grid(R * R * maxload), howmany(R * R) {}
    void send(int i, int j, Link x) {
        int a = i * R + j;
        assert(howmany.at(a) < maxload);
        grid[a * maxload + howmany[a]++] = x;
    }
    void transpose() {
        for (int i = 0; i < R; i++)
            for (int j = 0; j < i; j++) {
                int u = i * R + j, v = j * R + i;
                swap(howmany[u], howmany[v]);
                for (int a = 0; a < maxload; a++)
                    swap(grid[u * maxload + a], grid[v * maxload + a]);
            }
    }
    template <class Put> void read(Put put) {
        for (int i = 0; i < R; i++)
            for (int j = 0; j < R; j++) {
                int a = i * R + j;
                for (int k = 0; k < howmany[a]; k++)
                    put(i, grid[a * maxload + k]);
            }
    }
};
struct Router {
    int R = 4;
    long long packets = 0, active = 0, loads = 0, total = 0, forward = 0, back = 0, leaves = 0,
              maxdepth = 0;
    V route(const V &data, const V &dest, int n) {
        assert(data.size() == dest.size());
        int m = data.size(), H = (max(n, m) + R - 1) / R;
        int cap = (H + R - 1) / R + R;
        Matrix a(R, cap), b(R, cap);
        V cnt(R * R);
        packets++;
        for (int i = 0; i < m; i++)
            if (dest[i] >= 0) {
                assert(dest[i] < n);
                int u = i / H, v = dest[i] / H;
                int t = cnt[u * R + v]++ % R;
                a.send(u, t, {dest[i], data[i]});
                active++;
            }
        a.transpose();
        a.read([&](int t, Link x) { b.send(t, x.dest / H, x); });
        b.transpose();
        V out(n, -1), seen(n);
        b.read([&](int v, Link x) {
            assert(v == x.dest / H && !seen[x.dest]++);
            out[x.dest] = x.value;
        });
        for (int j = 0; j < m; j++)
            if (dest[j] >= 0)
                assert(out[dest[j]] == data[j]);
        return out;
    }
    V get(const V &data, const V &requests) {
        auto d = route(seq(requests.size()), requests, data.size());
        return route(data, d, requests.size());
    }
    // Block of indices encoded by the Hadamard code of short chunks and
    // exhaustive parity scores in these finite tests (one distinct bitmask per test).
    V choose(const V &p) {
        int n = p.size(), root = count_if(p.begin(), p.end(), [](int i) { return i < 0; });
        V cut(n);
        if (4 * root >= n) {
            for (int i = 0; i < n; i++)
                cut[i] = p[i] < 0;
            forward++;
        } else {
            int most = 0, best = 0;
            for (int m = 1; m < int(bit_ceil(unsigned(n))); m++) {
                int z[2]{};
                for (int i = 0; i < n; i++)
                    if (p[i] >= 0 && (popcount(unsigned(m & (i ^ p[i]))) & 1))
                        z[popcount(unsigned(m & i)) & 1]++;
                for (int t : {0, 1})
                    if (z[t] > most)
                        most = z[t], best = m * 2 + t;
            }
            for (int i = 0; i < n; i++) {
                if (p[i] < 0)
                    continue;
                auto bit = [&](int x) { return popcount(unsigned((best / 2) & x)) & 1; };
                cut[i] = bit(i) == (best & 1) && bit(p[i]) != (best & 1);
            }
            assert(most >= 1 && 8 * most >= n - root);
            back++;
        }
        for (int i = 0; i < n; i++)
            if (cut[i] && p[i] >= 0)
                assert(!cut[p[i]]);
        return cut;
    }
    // Negative parents denote complemented external root IDs.
    V rank(const V &p, int k = 4, int depth = 0) {
        int n = p.size();
        total += n;
        maxdepth = max(maxdepth, (long long)depth);
        if (n <= k) {
            V v(n);
            for (int i = 0; i < n; i++)
                v[i] = p[i] < 0 ? ~p[i] : v.at(p[i]);
            leaves++;
            return v;
        }
        V cut = choose(p), idx(n, -1), q(n, -1);
        int d = 0;
        for (int i = 0; i < n; i++) {
            assert(p[i] < i);
            if (!cut[i]) {
                idx[i] = d++;
                if (p[i] >= 0 && cut[p[i]])
                    q[i] = p[i];
            }
        }
        auto jump = get(p, q);
        V u(d);
        for (int i = 0; i < n; i++)
            if (!cut[i]) {
                int y = q[i] < 0 ? p[i] : jump[i];
                assert(y < 0 || idx[y] >= 0);
                u[idx[i]] = y < 0 ? y : idx[y];
            }
        loads += n;
        auto a = rank(u, k, depth + 1);
        fill(q.begin(), q.end(), -1);
        for (int i = 0; i < n; i++)
            if (cut[i] && p[i] >= 0)
                q[i] = idx[p[i]];
        auto z = get(a, q);
        for (int i = 0; i < n; i++) {
            if (!cut[i])
                z[i] = a[idx[i]];
            else if (p[i] < 0)
                z[i] = ~p[i];
            assert(z[i] >= 0);
        }
        return z;
    }
    V solve(const V &p, const V &head) {
        V ask(p.size(), -1);
        for (int i = 0; i < int(p.size()); i++)
            if (p[i] < 0)
                ask[i] = ~p[i];
        auto t = get(head, ask), h = p;
        for (int i = 0; i < int(p.size()); i++)
            if (p[i] < 0)
                h[i] = ~t[i];
        return rank(h);
    }
};
struct Frame {
    V parent, ending;
    Frame(span<const Action> a, int S, int K) {
        int W = a.size() + S;
        Window m(W);
        for (int i = 0; i < S; i++)
            m.a[i / 64] |= bit(i % 64);
        for (int j = 0; j < int(a.size()); j += K) {
            int k = min(K, int(a.size()) - j);
            Program p(a.subspan(j, k), S);
            V ord(S, INT_MIN);
            int h = 0;
            U carry = p.live;
            for (int i = 0; i < int(m.a.size()); i++) {
                U x = m.a[i], u = p.usedAt(h), old = place(u, x);
                U v = old;
                for (; v; v &= v - 1) {
                    assert(u);
                    ord.at(h + countr_zero(u)) = j - 1 - 64 * i - countr_zero(v);
                    u &= u - 1;
                }
                h += popcount(x);
                x ^= old;
                m.a[i] = rise(x, k) | carry;
                carry = drop(x, 64 - k);
            }
            assert(h == S && m.rank(W) == S);
            for (int i : p.at) {
                int f = i < 0 ? ord.at(~i) : j + i;
                assert(f >= -S && f < int(parent.size()));
                parent.push_back(f);
            }
        }
        for (int i = 0; i < S; i++)
            ending.push_back(int(a.size()) - 1 - m.select(i));
    }
    V net(Router &r) const {
        V v = r.rank(parent), t;
        for (int i : ending)
            t.push_back(i < 0 ? ~i : v.at(i));
        V test = t;
        sort(test.begin(), test.end());
        assert(test == seq(t.size()));
        return t;
    }
};
// Balanced up-scan and down-scan in permutation order.
inline V compose(Router &r, const V &l, const V &h) {
    return r.get(l, h);
}
inline vector<V> scan(Router &r, const vector<V> &p, int S) {
    int n = p.size();
    if (n == 1)
        return {seq(S)};
    vector<V> q;
    for (int i = 0; i < n; i += 2)
        q.push_back(i + 1 < n ? compose(r, p[i], p[i + 1]) : p[i]);
    auto t = scan(r, q, S);
    vector<V> z;
    for (int i = 0; i < n; i++)
        z.push_back(i % 2 ? compose(r, t[i / 2], p[i - 1]) : t[i / 2]);
    return z;
}
inline V decode(Router &r, span<const Action> a, int S, int W, int K) {
    vector<Frame> frames;
    vector<V> net;
    for (int j = 0; j < int(a.size()); j += W) {
        auto &f = frames.emplace_back(a.subspan(j, min(W, int(a.size()) - j)), S, K);
        net.push_back(f.net(r));
    }
    if (a.empty())
        return {};
    auto t = scan(r, net, S);
    V out;
    for (int j = 0; j < int(frames.size()); j++) {
        V x = r.solve(frames[j].parent, t[j]);
        out.insert(out.end(), x.begin(), x.end());
    }
    return out;
}
} // namespace crossing

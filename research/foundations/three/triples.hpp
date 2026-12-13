#pragma once
#include "colour_table.hpp"
#include <deque>
namespace triples {
using namespace colour;
constexpr u hole = ~0u, full = (1u << 21);
struct Log {
    u v = 0, a = hole, b = hole;
};
struct Selector {
    const V<u> &P;
    const V<u> &D; // known displacements on triples, in consecutive 7-bit digits
    u m;
    V<u> prev, p2, controls, X, occupied;
    std::deque<u> queue;
    V<u> first, drawn;
    V<Log> log;
    V<u> transcript;
    bool prove;
    u count = 0, start = 0, steps = 0, fails = 0, joins = 0, closures = 0, offers = 0, peak = 0,
      restart = 0;
    wide state;
    Selector(const V<u> &P, const V<u> &D, wide seed, bool prove)
        : P(P), D(D), m(P.size()), prev(m, hole), p2(m), controls(m, hole), X(m, hole),
          occupied(full, hole), prove(prove), state(seed) {
        assert(D.size() == m && m);
        for (u i = 0; i < m; i++) {
            assert(P[i] < m && prev[P[i]] == hole && D[i] < full);
            prev[P[i]] = i;
            p2[i] = P[P[i]];
        }
    }
    u draw() {
        auto x = u(mix(state++)) & 127;
        if (prove)
            drawn.push_back(x);
        return x;
    }
    u triple(u a) const {
        auto b = P[a], c = P[b];
        if (controls[a] == hole || controls[b] == hole || controls[c] == hole)
            return hole;
        return D[a] ^ controls[a] ^ (controls[b] << 7) ^ (controls[c] << 14);
    }
    bool active(u x) const {
        return controls[x] == hole && (controls[prev[x]] != hole || controls[P[x]] != hole);
    }
    void offer(u x) {
        if (active(x)) {
            queue.push_back(x);
            offers++;
            peak = std::max(peak, u(queue.size()));
        }
    }
    void init() {
        assert(count == 0 && steps == 0);
        for (u i = 0; i < m; i++) {
            if (i < prev[i] && i < P[i]) {
                controls[i] = draw();
                if (prove)
                    first.push_back(i);
                count++;
            }
        }
        start = count;
        for (u i = 0; i < m; i++)
            offer(i);
    }
    void erase(u a) {
        auto x = prev[prev[a]];
        for (u j = 0; j < 5; j++, x = P[x]) {
            if (X[x] == hole)
                continue;
            assert(occupied[X[x]] == x);
            occupied[X[x]] = hole;
            X[x] = hole;
        }
        for (u y : {a, P[a], p2[a]}) {
            assert(controls[y] != hole);
            controls[y] = hole;
            count--;
        }
    }
    // Execution needs no log. When prove=true, retain it for
    // a separate mechanical decoding of every random choice.
    void walk() {
        while (count < m) {
            u x = hole;
            if (!count) {
                x = 0;
                restart++;
            } else {
                while (!queue.empty() && !active(queue.front()))
                    queue.pop_front();
                assert(!queue.empty());
                x = queue.front();
                queue.pop_front();
            }
            assert(controls[x] == hole);
            steps++;
            assert(steps < 500 * m);
            u v = prev[x], w = P[x];
            bool join = controls[v] != hole && controls[w] != hole;
            joins += join;
            u n = 0;
            for (u y : {x, v, prev[v]}) {
                u r = (y == x || controls[y] != hole) &&
                      (P[y] == x || controls[P[y]] != hole) &&
                      (p2[y] == x || controls[p2[y]] != hole);
                n += r;
            }
            assert(n <= 1 || join);
            controls[x] = draw();
            count++;
            Log l{x};
            u digit = 0, rank = 0;
            for (u y : {x, v, prev[v]}) {
                u z = triple(y);
                if (z == hole)
                    continue;
                assert(X[y] == hole);
                if (occupied[z] != hole) {
                    l.a = y;
                    l.b = occupied[z];
                    digit = 1 + rank * m + l.b;
                    assert(y != l.b);
                    fails++;
                    closures += join;
                    erase(y);
                    offer(y);
                    offer(p2[y]);
                    break;
                }
                X[y] = z;
                occupied[z] = y;
                rank++;
            }
            if (l.a == hole) {
                offer(v);
                offer(w);
            }
            if (prove) {
                log.push_back(l);
                transcript.push_back(digit);
            }
        }
        assert(m + 3 * fails == start + steps);
    }
    void small() {
        // Separate base case for cycles shorter than six.
        do {
            for (u i = 0; i < m; i++)
                controls[i] = draw();
            for (u i = 0; i < m; i++)
                X[i] = triple(i);
            bool ok = true;
            for (u i = 0; i < m; i++)
                for (u j = 0; j < i; j++)
                    if (X[i] == X[j])
                        ok = false;
            if (ok)
                break;
        } while (true);
    }
    void audit() const {
        Bytes seen(full);
        for (u i = 0; i < m; i++)
            assert(controls[i] < 128 && X[i] == triple(i) && !seen[X[i]]++);
    }
    void recover(u a, u b, V<u> &given) const {
        for (u x : {a, P[a], p2[a]})
            assert(given[x] == hole);
        for (u rep = 0; rep < 3; rep++) {
            for (u x = a, y = b, j = 0; j < 3; j++, x = P[x], y = P[y]) {
                if (given[y] == hole)
                    continue;
                u t = given[y] ^ (((D[a] ^ D[b]) >> (j * 7)) & 127);
                assert(given[x] == hole || given[x] == t);
                given[x] = t;
            }
        }
        for (u x : {a, P[a], p2[a]})
            assert(given[x] < 128);
    }
    void invert() const {
        assert(prove && m >= 6);
        // Reconstruct the erased positions with only sets, graph and
        // success or (new-window ordinal, competitor). No control values.
        Bytes S(m, 0);
        std::deque<u> Q;
        V<u> minima;
        V<Log> path;
        u weight = 0;
        auto front = [&](u x) { return !S[x] && (S[P[x]] || S[prev[x]]); };
        auto add = [&](u i) {
            if (front(i))
                Q.push_back(i);
        };
        for (u i = 0; i < m; i++) {
            if (std::min(P[i], prev[i]) > i) {
                minima.push_back(i);
                weight++;
                S[i] = 1;
            }
        }
        for (u i = 0; i < m; i++)
            add(i);
        for (u token : transcript) {
            u x = 0;
            if (weight) {
                while (!Q.empty() && !front(Q.front()))
                    Q.pop_front();
                assert(!Q.empty());
                x = Q.front();
                Q.pop_front();
            }
            assert(!S[x]);
            S[x] = 1;
            weight++;
            Log l{x};
            if (token) {
                u rank = (token - 1) / m;
                l.b = (token - 1) % m;
                u n = 0;
                for (u a : {x, prev[x], prev[prev[x]]}) {
                    if (S[a] && S[P[a]] && S[p2[a]] && rank == n++)
                        l.a = a;
                }
                assert(n <= 1 || (S[prev[x]] && S[P[x]]));
                assert(rank < n && l.a != hole && l.a != l.b);
                assert(S[l.b] && S[P[l.b]] && S[p2[l.b]]);
                for (u i : {l.a, P[l.a], p2[l.a]})
                    S[i] = 0;
                weight -= 3;
                add(l.a);
                add(p2[l.a]);
            } else {
                add(prev[x]);
                add(P[x]);
            }
            path.push_back(l);
        }
        assert(weight == m && path.size() == log.size() && first == minima);
        for (u j = 0; j < path.size(); j++)
            assert(path[j].v == log[j].v && path[j].a == log[j].a && path[j].b == log[j].b);
        V<u> given = controls, got;
        for (auto iter = path.rbegin(); iter != path.rend(); ++iter) {
            auto [v, a, b] = *iter;
            if (a != hole)
                recover(a, b, given);
            assert(given[v] < 128);
            got.push_back(given[v]);
            given[v] = hole;
        }
        for (auto it = minima.rbegin(); it != minima.rend(); it++) {
            assert(given[*it] < 128);
            got.push_back(given[*it]);
            given[*it] = hole;
        }
        for (auto c : given)
            assert(c == hole);
        std::reverse(got.begin(), got.end());
        assert(got == drawn);
    }
    void run() {
        if (m < 6)
            small();
        else {
            init();
            walk();
            if (prove)
                invert();
        }
        audit();
    }
};
inline V<u> displacements(const colour::Source &g) {
    V<u> z(g.P.size());
    for (u i = 0; i < z.size(); i++) {
        u a = g.code[i] >> 11, b = g.code[g.P[i]] >> 11;
        z[i] = (a << 7) ^ ((b << 14) & (full - 1));
    }
    return z;
}
inline u unpack(u x, u y, u answer) {
    return (answer >> 21) | ((((x >> 7) ^ y) & 16383) << 11);
}
template <u K>
[[gnu::noipa]] u send(const u *__restrict memory, u n, Starts<K> &seed, b *__restrict begin) {
    auto x = seed;
    ReleaseWriter<Overlap> w{begin};
    for (u i = 0; i < n / K; i++) {
        auto prev = x;
        for (u j = 0; j < K; j++)
            x[j] = memory[prev[j] & (full - 1)];
        for (u j = 0; j < K; j++) {
            u y = j + 1 < K ? prev[j + 1] : x[0];
            w.emit(colour::decode(unpack(prev[j], y, x[j])));
        }
    }
    for (u j = 0; j < n % K; j++) {
        u q = x[j];
        x[j] = memory[q & (full - 1)];
        w.emit(colour::decode(unpack(q, x[j + 1], x[j])));
    }
    for (auto &v : x)
        v &= full - 1;
    seed = x;
    return u(w.end() - begin);
}
} // namespace triples

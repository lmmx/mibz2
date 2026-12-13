#pragma once
// Bit zero is the earliest input. Audit-oriented implementation with explicit
// pair cycles and simultaneous shifted masks, no table indexed by the word.
#include <bits/stdc++.h>
namespace onefork {
using namespace std;
using U = uint64_t;
using V = vector<int>;
using M = vector<U>;
constexpr int MAXS = 40;
inline U low(unsigned n) {
    assert(n <= 64);
    return n == 64 ? ~U(0) : (U(1) << n) - 1;
}
struct Mark {
    U a = 0, b = 0;              // final input bits of the complete words
    int accepted = 0, state = 0; // state at first mismatch, or after the slice
    bool operator==(const Mark &) const = default;
};
struct Stats {
    long long calls = 0, amb = 0, carries = 0, live = 0, tries = 0, window = 0;
};
struct Cycle {
    V seq;
    M residue;
    explicit Cycle(V w) : seq(move(w)), residue(seq.size()) {
        for (int i = 0; i < 64; i++)
            residue[i % seq.size()] |= U(1) << i;
    }
};
struct Decoder {
    using Edge = array<int, 2>;
    vector<Edge> next{{-1, -1}};
    int n = 0, depth = 0, prefix = 0;
    V step;
    vector<Cycle> cycles;
    // -1 mismatch, -2 first leaf, -3 second. States are proper prefixes.
    void insert(int x, int m, int v) {
        int q = 0;
        assert(m > 0 && m <= 20 && x >= 0 && x < (1 << m));
        for (int i = m - 1; i >= 0; i--) {
            int b = (x >> i) & 1;
            int z = next[q][b];
            assert(z >= -1);
            if (!i) {
                assert(z == -1);
                next[q][b] = v;
                return;
            }
            if (z == -1) {
                z = next.size();
                next[q][b] = z;
                next.push_back({-1, -1});
            }
            q = z;
        }
    }
    static int dest(int z) { return z >= -1 ? z : 0; }
    Decoder(int a, int m, int b, int k) {
        insert(a, m, -2);
        insert(b, k, -3);
        n = next.size();
        assert(n <= MAXS);
        step.assign(n * n, -1);
        for (int i = 0; i < n; i++)
            for (int j = 0; j < n; j++)
                if (i != j)
                    for (int bit : {0, 1}) {
                        int x = dest(next[i][bit]), y = dest(next[j][bit]);
                        if (x != -1 && y != -1 && x != y) {
                            assert(step[i * n + j] == -1);
                            step[i * n + j] = x * n + y;
                        }
                    }
        // Shorten P in the proof to the number of steps until death or a cycle.
        V first(n * n, -1), seen(n * n, 0), walk;
        for (int i = 0; i < n * n; i++)
            if (i / n != i % n) {
                int j = i;
                while (j != -1 && first[j] == -1) {
                    first[j] = walk.size();
                    walk.push_back(j);
                    j = step[j];
                }
                int t = j == -1 ? int(walk.size()) : first[j];
                depth = max(depth, t);
                if (j != -1 && !seen[j]) {
                    cycles.emplace_back(V(walk.begin() + t, walk.end()));
                    for (int u : cycles.back().seq)
                        seen[u] = 1;
                }
                for (int v : walk)
                    first[v] = -1;
                walk.clear();
            }
        prefix = 1 + depth;
    }
    Mark scalar(U x, int w = 64, int start = 0) const {
        Mark y;
        y.state = start;
        for (int i = 0; i < w; i++) {
            int z = next[y.state][(x >> i) & 1];
            if (z == -1)
                return y;
            if (z == -2)
                y.a |= U(1) << i;
            if (z == -3)
                y.b |= U(1) << i;
            y.accepted++;
            y.state = dest(z);
        }
        return y;
    }
    Mark packed(U x, int w = 64, int start = 0, Stats *stats = nullptr) const {
        assert(w >= 1 && w <= 64 && start >= 0 && start < n);
        array<U, MAXS> current, temp, known;
        fill_n(current.begin(), n, ~U(0));
        U select[2] = {~x, x};
        for (int k = 0; k < min(w, prefix); k++) {
            fill_n(temp.begin(), n, 0);
            temp[start] = 1;
            for (int s = 0; s < n; s++)
                for (int b = 0; b < 2; b++) {
                    int u = dest(next[s][b]);
                    if (u >= 0)
                        temp[u] |= (current[s] & select[b]) << 1;
                }
            copy_n(temp.begin(), n, current.begin());
        }
        U h = 0, any = 0;
        for (int i = 0; i < n; i++) {
            h |= any & current[i];
            any |= current[i];
            known[i] = current[i];
        }
        U starts = h & ~(h << 1);
        if (stats) {
            stats->calls++;
            stats->amb += popcount(h & low(w));
            stats->carries += popcount(starts & low(w));
            stats->window += min(w, prefix);
        }
        if (h) {
            // Known singleton gives the entering state for a high interval.
            fill_n(temp.begin(), n, 0);
            for (int i = 0; i < n; i++) {
                known[i] &= ~h;
                for (int b = 0; b < 2; b++) {
                    int u = dest(next[i][b]);
                    if (u >= 0)
                        temp[u] |= ((known[i] & select[b]) << 1) & starts;
                }
            }
            U unassigned = starts;
            // One companion per entering state. If the real prefix is already
            // dead, the answer for this interval does not matter.
            for (auto &c : cycles) {
                int l = c.seq.size();
                for (int d = 0; d < l; d++) {
                    U s = 0;
                    for (int z = 0; z < l; z++) {
                        int v = c.seq[(d + z) % l];
                        s |= temp[v / n] & current[v % n] & current[v / n] & c.residue[z];
                    }
                    s &= unassigned;
                    unassigned ^= s;
                    U run = ((h + s) ^ h) & h;
                    for (int z = 0; z < l; z++) {
                        int v = c.seq[(d + z) % l];
                        known[v / n] |= run & c.residue[z];
                    }
                    if (stats)
                        stats->tries++;
                }
            }
        }
        U failure = 0;
        Mark out;
        for (int i = 0; i < n; i++)
            for (int b = 0; b < 2; b++) {
                U u = known[i] & select[b] & low(w);
                int z = next[i][b];
                if (z == -1)
                    failure |= u;
                if (z == -2)
                    out.a |= u;
                if (z == -3)
                    out.b |= u;
            }
        int m = out.accepted = failure ? countr_zero(failure) : w;
        out.a &= low(m);
        out.b &= low(m);
        if (stats)
            stats->live += popcount(h & low(m));
        // One final transition from the last pre-state, including partial words.
        out.state = start;
        if (m) {
            int bit = (x >> (m - 1)) & 1;
            out.state = -1;
            for (int i = 0; i < n; i++)
                if ((known[i] >> (m - 1)) & 1) {
                    assert(out.state == -1);
                    out.state = dest(next[i][bit]);
                }
            assert(out.state >= 0);
        }
        return out;
    }
};
// The two direct special cases here report completed words only.
inline pair<U, U> second_short(U x, int w = 64, bool swap = false) {
    U m = low(min(w, countr_zero(x & (x >> 1))));
    U ends = m & ~x;
    U b = ends & (x << 1);
    return swap ? pair{b, ends ^ b} : pair{ends ^ b, b};
}
inline pair<U, U> both_two(U x, int w = 64) {
    U fail = x & 0x5555555555555555ULL;
    U ends = low(min(w, countr_zero(fail))) & 0xaaaaaaaaaaaaaaaaULL;
    return {ends & ~x, ends & x};
}
inline U gather(U x, U mask) {
#ifdef __BMI2__
    return __builtin_ia32_pext_di(x, mask);
#else
    U answer = 0, b = 1;
    for (; mask; mask &= mask - 1, b <<= 1)
        answer |= x & (mask & -mask) ? b : 0;
    return answer;
#endif
}
} // namespace onefork

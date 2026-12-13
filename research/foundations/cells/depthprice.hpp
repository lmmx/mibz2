#pragma once
#include "fragments.hpp"
using namespace cocycle;
constexpr int B = 7;
struct Score {
    int col = 0, depth = 0, anti = 0, any = 0, lane = 0, full = 0, uniq = 0, free = 0,
        dslots = 0;
    bool operator==(const Score &) const = default;
};
struct Survey {
    Coded a;
    int maxlen = 0, minlen = 20;
    using List = vector<vector<int>>;
    List at;
    Survey(const V &l, int cut) : a(l, Output::inert, cut), at(a.root + 1) {
        if (a.root <= 0)
            return;
        for (int i : a.letters) {
            int d = a.depth[i], w = a.code[i], q = a.root, x = 1;
            maxlen = max(maxlen, d);
            minlen = min(minlen, d);
            for (int k = d - 1; k >= 0; k--) {
                at[q].push_back(x);
                int b = w >> k & 1;
                x = 2 * x + b;
                q = a.edge[q][b].to;
            }
            assert(!q);
        }
        for (auto &ps : at)
            ps.erase(unique(ps.begin(), ps.end()), ps.end());
    }
    static int depth(int p) { return 31 - __builtin_clz(p); }
    // Exact count set via possible consumed ordinary lengths.
    int nmask(int d, int b) const {
        if (d >= b)
            return 0;
        int need = b - d;
        int ok = 0, tot = 0, one = 0;
        for (int j : a.letters)
            one |= 1 << a.depth[j];
        for (int k = 1; k <= maxlen; k++)
            tot |= 1 << k;
        for (int n = 1; n <= b; n++) {
            if ((tot >> need) & 1)
                ok |= 1 << n;
            unsigned next = 0;
            for (int x = one; x; x &= x - 1)
                next |= unsigned(tot) << __builtin_ctz(x);
            tot = next & ((1 << (b + 1)) - 1);
        }
        return ok;
    }
    Score run(int b, int ctx) {
        int m[8] = {};
        for (int d = 0; d < b; d++)
            m[d] = nmask(d, b);
        Score best{};
        for (int u = 0; u < (1 << ctx); u++) {
            Score r;
            for (int q = 1; q <= a.root; q++) {
                int c = 0, any = 0, uniq = 0, all = 0;
                unordered_set<int> seen[8];
                int h[8] = {}, d[8] = {}, f[8] = {}, s[8] = {};
                for (int p : at[q]) {
                    int k = depth(p), x = min(ctx, k), mask = (1 << x) - 1;
                    if (((p ^ u) & mask) != 0)
                        continue;
                    c++;
                    if (k >= b) {
                        any = 1;
                        uniq++;
                        continue;
                    }
                    for (int z = m[k]; z; z &= z - 1) {
                        int n = __builtin_ctz(z);
                        seen[n].insert(p);
                        d[n] |= 1 << k;
                        all |= 1 << k;
                        s[n]++;
                    }
                }
                if (!c)
                    continue;
                r.col++;
                int esc = 1, dep = 1, exact = 1, span = any, slots = any, full = uniq;
                for (int n = 1; n <= b; n++) {
                    for (int p : seen[n]) {
                        int t = 0;
                        for (int k = 0; k <= depth(p); k++)
                            t += seen[n].count((1 << k) | (p & ((1 << k) - 1)));
                        h[n] = max(h[n], t);
                    }
                    f[n] = __builtin_popcount(d[n]);
                    slots += f[n];
                    full += s[n];
                    esc = max(esc, h[n]);
                    dep = max(dep, f[n]);
                    exact = max(exact, s[n]);
                    span += h[n];
                }
                r.depth += dep;
                r.anti += esc;
                r.uniq += exact;
                r.any += max(1, __builtin_popcount((unsigned)all));
                r.lane += max(1, (span + 7) / 8);
                r.free += max(1, (slots + 7) / 8);
                r.full += max(1, (full + 7) / 8);
                r.dslots += slots;
            }
#define HIGH(t) best.t = max(best.t, r.t)
            HIGH(col);
            HIGH(depth);
            HIGH(anti);
            HIGH(uniq);
            HIGH(any);
            HIGH(lane);
            HIGH(free);
            HIGH(full);
            HIGH(dslots);
#undef HIGH
        }
        return best;
    }
};

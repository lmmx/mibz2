#pragma once
#include "history.hpp"
namespace frontier {
using namespace history;
using Word = uint32_t;
using List = vector<Word>;
// A channel has a name in the low byte and a modular count above it.
// Output each channel's name and counter before applying the next charge.
struct Node {
    int S, start, n, l = -1, r = -1, d = 0;
    Window old;
    Node(int S, int start, int n) : S(S), start(start), n(n), old(S) {}
    void leaf(span<const Action> a) {
        Program p(a, S);
        old.a = p.used;
        d = p.ext;
    }
    void join(int x, int y, const Node &left, const Node &right) {
        l = x;
        r = y;
        int pos = left.d;
        for (int i = 0; i < int(old.a.size()); i++) {
            U mask = left.old.a[i], space = ~mask & low(min(64, S - i * 64));
            old.a[i] = mask | (pos < S ? place(right.old.slice(pos), space) : U(0));
            pos += popcount(space);
            d += popcount(old.a[i]);
        }
        assert(pos == S);
    }
    bool active(int i) const { return old.a[i / 64] >> (i % 64) & 1; }
};
struct Tree {
    int S, K;
    span<const Action> a;
    span<const Word> weight;
    List out;
    vector<Node> tr;
    long long fields = 0, full = 0, visits = 0, leaves = 0, keys = 0;
    int build(int start, int n) {
        if (n <= K) {
            tr.emplace_back(S, start, n).leaf(a.subspan(start, n));
        } else {
            int len = (n + K - 1) / K / 2 * K;
            int l = build(start, len), r = build(start + len, n - len);
            tr.emplace_back(S, start, n).join(l, r, tr[l], tr[r]);
        }
        return int(tr.size()) - 1;
    }
    List apply(int idx, const List &input) {
        auto &v = tr[idx];
        assert(v.d == int(input.size()));
        visits++;
        fields += v.d;
        full += S;
        List result;
        if (v.l < 0) {
            leaves++;
            keys += v.d;
            Program p(a.subspan(v.start, v.n), S);
            Word next[64];
            for (int j = 0; j < v.n; j++) {
                int t = p.at[j];
                Word u = t < 0 ? input.at(v.old.rank(~t)) : next[t];
                out[v.start + j] = u;
                next[j] = u + (weight[v.start + j] << 8);
            }
            for (U z = p.live; z; z &= z - 1)
                result.push_back(next[v.n - 1 - countr_zero(z)]);
        } else {
            auto &l = tr[v.l], &r = tr[v.r];
            List a1, extra;
            int j = 0;
            for (int i = 0; i < S; i++)
                if (v.active(i))
                    (l.active(i) ? a1 : extra).push_back(input[j++]);
            List b1 = apply(v.l, a1), a2, kept;
            for (int i = 0; i < l.d; i++)
                (r.active(i) ? a2 : kept).push_back(b1[i]);
            a2.insert(a2.end(), extra.begin(), extra.end());
            result = apply(v.r, a2);
            result.insert(result.end(), kept.begin(), kept.end());
        }
        assert(int(result.size()) == v.d);
        return result;
    }
    Tree(int S, int W, int K, span<const Action> a, span<const Word> weight, List &state)
        : S(S), K(K), a(a), weight(weight), out(a.size()) {
        assert(weight.size() == a.size() && K > 0 && K <= 64 && W >= K);
        for (int j = 0; j < int(a.size()); j += W) {
            tr.clear();
            int root = build(j, min(W, int(a.size()) - j));
            List used, other;
            for (int i = 0; i < S; i++)
                (tr[root].active(i) ? used : other).push_back(state[i]);
            state = apply(root, used);
            state.insert(state.end(), other.begin(), other.end());
            assert(int(state.size()) == S);
        }
    }
};
} // namespace frontier

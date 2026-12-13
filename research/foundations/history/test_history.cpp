#include "history_index.hpp"
using namespace history;
long long checks = 0, matches = 0, pairs = 0, ties = 0, miss = 0, same = 0, strings = 0;
long long C(int a, int b) {
    long long n = 1;
    for (int j = 0; j < b; j++)
        n = n * (a - j) / (j + 1);
    return n;
}
void laws(int S, int len) {
    set<pair<U, U>> distinct;
    vector<int> a(len);
    int total = 1;
    for (int i = 0; i < len; i++)
        total *= S - 1;
    for (int v = 0; v < total; v++) {
        vector<int> loc(S);
        iota(loc.begin(), loc.end(), 0);
        Summary m;
        int z = v;
        U occ = low(S);
        for (int j = 0; j < len; j++) {
            int r = a[j] = 1 + z % (S - 1);
            z /= S - 1;
            auto t = Summary::unit(r);
            m = m * t;
            occ = t.advance(occ);
            loc.erase(loc.begin() + r);
            loc.insert(loc.begin(), ~j);
        }
        distinct.emplace(m.D, m.I);
        assert(m.advance(low(S)) == occ);
        for (int i = 0; i < S; i++)
            assert(m.in(i) == loc[i]);
        Summary p;
        for (int j = len; j-- > 0;)
            p = Summary::unit(a[j]) * p;
        assert(m.D == p.D && m.I == p.I);
        strings++;
    }
    assert(int(distinct.size()) == C(S + len - 2, len));
    same += distinct.size();
}
void test(const vector<Action> &a, int S, int W, int K, int limit = 100, int small = 0) {
    int n = a.size();
    Index idx(S, W, K, a, limit, small);
    Marks m(n);
    for (int j = 0; j < n; j++)
        m.add(a[j], j);
    Plain ref(n);
    ref.run(a, m);
    for (int j = 0; j < n; j++) {
        int i = idx.from(j);
        assert(i == ref.from[j] && idx.to(j) == ref.to[j]);
        if (i >= 0) {
            assert(idx.up[j] == idx.down[i]);
            assert(idx.to(i) == j);
            matches++;
        }
        checks++;
    }
    for (auto &r : idx.levels) {
        ties += r.joint;
        miss += r.escapes;
    }
    pairs++;
}
void small(int S, int left, int lives, vector<Action> &a) {
    if (!left) {
        for (auto [w, k] : vector<pair<int, int>>{{1, 1}, {2, 2}, {3, 1}, {4, 2}, {8, 8}})
            test(a, S, w, k);
        return;
    }
    if (lives < S) {
        a.push_back({-1, true});
        small(S, left - 1, lives + 1, a);
        a.pop_back();
    }
    for (int r = 0; r < lives; r++)
        for (bool add : {false, true}) {
            a.push_back({r, add});
            small(S, left - 1, lives - !add, a);
            a.pop_back();
        }
}
int main() {
    for (int S = 2; S <= 6; S++)
        for (int j = 1; j <= 9; j++)
            laws(S, j);
    vector<Action> v;
    small(3, 7, 0, v);
    mt19937_64 rng(202611);
    for (int S : {1, 2, 3, 7, 12, 31, 64, 65, 129, 256}) {
        for (int z = 0; z < 24; z++) {
            vector<Action> a;
            for (int i = 0; i < S; i++)
                a.push_back({-1, true});
            for (int i = 0; i < 3101; i++) {
                int r = z < 2 ? S - 1 : z < 4 ? i % S : rng() % S;
                a.push_back({r, true});
            }
            for (int i = 0; i < S; i++)
                a.push_back({int(rng() % (S - i)), false});
            int k = 1 + rng() % 64;
            for (auto [W, K] : vector<pair<int, int>>{
                     {k, k}, {k * 3, k}, {k * 5, k}, {64, 16}, {128, 64}, {2048, 32}})
                test(a, S, W, K, z % 4 + 1, z % 9);
            test(a, S, 8 * S, 1);
        }
    }
    cout << "words " << strings << " signatures over lengths " << same << " samples " << pairs
         << " ticks " << checks << " matched " << matches << " tail " << miss << " combined "
         << ties << endl;
}

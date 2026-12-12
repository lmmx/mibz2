// Given the paired routes, minimize the maximum number of assembled eight-byte
// words, conditional on *also* attaining the minimax number of physical reads.
#include "reader.hpp"
using namespace dualread;
using Bits = __uint128_t;
using Big = uint64_t;
int card(Bits x) {
    return popcount(Big(x)) + popcount(Big(x >> 64));
}
struct Trial {
    int p, t, best = INT_MAX, goal;
    vector<Three> tr;
    V nexty, base, second;
    vector<Bits> sideA, sideB, old, newer;
    vector<array<Bits, 3>> pa, pb;
    V chosen;
    int aa = 0, bb = 0;
    Big visits = 0, checks = 0;
    Trial(const V &w, const V &alt, int bound)
        : p(w.size()), t((p - 1) / 3), goal(bound), nexty(p, -1), base(dualread::identity(p)),
          second(alt), sideA(p), sideB(p), old(t), newer(t), pa(t), pb(t) {
        assert(3 * t + 1 == p && p <= 120 && alt.front() == 0 && alt.back() == p - 1);
        for (int x = 0; x + 1 < p; x++) {
            int a = alt[x], b = alt[x + 1];
            nexty[a + 1] = b;
        }
        for (int j = 1; j < p; j++) {
            int x = nexty[j], y = nexty[x];
            assert(nexty[y] == j && x != j);
            if (x > j && y > j)
                tr.push_back({j, x, y});
        }
        assert(int(tr.size()) == t);
        int full = accumulate(w.begin(), w.end(), 0) & ~7;
        auto mark_words = [&](const V &order, vector<Bits> &s) {
            int z = 0, id = 0;
            for (int j = 0; j + 1 < p; j++) {
                z += w[order[j]];
                if ((z & 7) && z < full)
                    s[order[j] + 1] = Bits(1) << id;
                if ((z + w[order[j + 1]]) / 8 != z / 8)
                    id++;
            }
        };
        mark_words(base, sideA);
        mark_words(alt, sideB);
        for (int j = 0; j < t; j++) {
            auto a = tr[j];
            for (int x : a) {
                old[j] |= sideA[x];
                newer[j] |= sideB[x];
            }
            for (int i = 0; i < 3; i++) {
                pa[j][i] = sideA[a[(i + 1) % 3]] | sideA[a[(i + 2) % 3]];
                pb[j][i] = sideB[a[i]] | sideB[a[(i + 2) % 3]];
            }
        }
    }

    void score(U bits, int off, int pivot, int a, int b) {
        ++visits;
        if (max(a, b) >= best)
            return;
        ++checks;
        V succ(p, -1), v;
        for (int j = 0; j < t; j++)
            for (int i = 0; i < 3; i++) {
                int y = tr[j][i];
                int x = (bits >> j) & 1;
                if (off == j) {
                    if (i == (pivot + 2) % 3)
                        continue;
                    x = i != pivot;
                }
                succ[y - 1] = x ? nexty[y] : y;
            }
        for (int z : {0, 1}) {
            if (z && !(t & 1))
                break;
            int x = z ? tr[off][(pivot + 1) % 3] : 0;
            for (; x >= 0; x = succ[x])
                v.push_back(x);
        }
        if (int(v.size()) < p)
            return;
        assert(jumps(v, base) == p / 2 && jumps(v, second) == p / 2);
        V rank(p);
        for (int j = 0; j < p; j++)
            rank[v[j]] = j;
        auto actual = [&](const V &order, vector<Bits> &s) {
            Bits r = 0;
            for (int j = 1; j < p; j++)
                if (rank[order[j - 1]] + 1 != rank[order[j]])
                    r |= s[order[j - 1] + 1];
            return card(r);
        };
        assert(a == actual(base, sideA) && b == actual(second, sideB));
        chosen = v;
        aa = a;
        bb = b;
        best = max(a, b);
        assert(best >= goal);
    }

    void go(int j, int need, int partial, int pivot, U bits, Bits a, Bits b) {
        if (best <= goal || need < 0 || j < need + int(partial == -1))
            return;
        if (card(a) >= best || card(b) >= best)
            return;
        if (j == 0) {
            score(bits, partial, pivot, card(a), card(b));
            return;
        }
        --j;
        go(j, need, partial, pivot, bits, a, b | newer[j]);
        go(j, need - 1, partial, pivot, bits | (U(1) << j), a | old[j], b);
        if (partial == -1)
            for (int r = 0; r < 3; r++)
                go(j, need, j, r, bits, a | pa[j][r], b | pb[j][r]);
    }
};
V ints(string s) {
    replace(s.begin(), s.end(), ',', ' ');
    istringstream l(s);
    V v;
    for (int x; l >> x;)
        v.push_back(x);
    return v;
}
int main(int argc, char **argv) {
    assert(argc == 3);
    ifstream data(argv[1]), cert(argv[2]);
    assert(data && cert);
    string row, other;
    getline(data, row);
    getline(cert, other);
    cout << "id,bound,joint,A,B,trials,checks,plan" << endl;
    while (getline(data, row)) {
        assert(getline(cert, other));
        istringstream r(row);
        int id;
        string w, alt;
        r >> id >> w >> alt;
        V claim = ints(other);
        assert(claim.size() >= 5 && claim.front() == id);
        Trial t(ints(w), ints(alt), claim[4]);
        t.go(t.t, t.t / 2, t.t % 2 ? -1 : -2, 0, 0, 0, 0);
        assert(t.best < INT_MAX);
        cout << id << ',' << t.goal << ',' << t.best << ',' << t.aa << ',' << t.bb << ','
             << t.visits << ',' << t.checks << ',';
        for (int x = 0; x < t.p; x++)
            cout << (x ? " " : "") << t.chosen[x];
        cout << endl;
    }
}

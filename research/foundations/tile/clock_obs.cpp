// Minimal information at a cut between raw-bit windows. Complete canonical codes.
#include "clock_small.hpp"
using A = array<int, 4>;
struct PairMachine {
    const Small &m;
    int d;
    using P = array<int, 2>;
    V step[2], out[2];
    PairMachine(const Small &m, bool stop) : m(m), d(m.start + 1 + stop) {
        for (int x : {0, 1}) {
            for (int s = 0; s <= m.start; s++) {
                int w = m.edge[s][x];
                step[x].push_back(w == -3 ? d - 1 : w < 0 ? m.start : w);
                out[x].push_back(w < 0);
            }
            if (stop) {
                step[x].push_back(d - 1);
                out[x].push_back(0);
            }
        }
    }
    // Exact cumulative count at every tile end, EOB is a permanent stop.
    V quotient(int b) const {
        V a(d);
        for (;;) {
            V ids = a, v(d);
            for (int j = 0; j < b; j++) {
                V vid(d), vv(d);
                map<A, int> mm;
                for (int s = 0; s < d; s++) {
                    int u = step[0][s], w = step[1][s], i = v[u] + out[0][s],
                        k = v[w] + out[1][s];
                    // Preserve total at final step. Normalize common prefix at intermediate
                    // nodes.
                    vv[s] = j + 1 == b ? 0 : i;
                    vid[s] = mm.emplace(A{ids[u], i - vv[s], ids[w], k - vv[s]}, mm.size())
                                 .first->second;
                }
                swap(vid, ids);
                swap(vv, v);
            }
            if (ids == a)
                return ids;
            a = ids;
        }
    }
    // Unlimited lookahead. Two states are equivalent if count difference is
    // a constant after all words of a sufficiently large common length, with equal
    // tile equivalence classes at all endpoints. Potential allowed on that first count.
    V delay(V a, int b) const {
        V v(d);
        int stable = 0;
        for (int j = 0; j < d * d * b * 2; j++) {
            V vid(d), vv(d);
            map<A, int> mm;
            for (int s = 0; s < d; s++) {
                int u = step[0][s], w = step[1][s], i = v[u] + out[0][s], k = v[w] + out[1][s];
                vv[s] = i;
                vid[s] = mm.emplace(A{a[u], 0, a[w], k - i}, mm.size()).first->second;
            }
            if (vid == a)
                stable++;
            else
                stable = 0;
            swap(vid, a);
            swap(vv, v);
            if (stable > b && (j + 1) % b == 0)
                return a;
        }
        abort();
    }
    A pre(int b, V ids) const {
        int n = 1 << b;
        A ans = {};
        // compute past and future cut widths for all placements of b shared bits
        for (int k = 0; k < n; k++) {
            vector<int> S(d);
            iota(S.begin(), S.end(), 0);
            int narrow = 1e9;
            for (int z = 0; z <= b; z++) {
                set<P> seen;
                for (int s : S) {
                    int y = s, mask = 0;
                    for (int i = b - z - 1; i >= 0; i--) {
                        int x = k >> i & 1;
                        mask = mask * 2 + out[x][y];
                        y = step[x][y];
                    }
                    seen.insert(P{mask, y});
                }
                ans[1] = max(ans[1], (int)seen.size());
                if (z == 0)
                    ans[2] = max(ans[2], (int)seen.size());
                narrow = min(narrow, (int)seen.size());
                if (z < b)
                    for (int &s : S)
                        s = step[(k >> (b - z - 1)) & 1][s];
            }
            set<int> L(S.begin(), S.end());
            assert((int)L.size() == narrow);
            ans[0] = max(ans[0], narrow);
            set<int> R;
            for (int x : L)
                R.insert(ids[x]);
            ans[3] = max(ans[3], (int)R.size());
        }
        return ans;
    }
};
int main(int argc, char **argv) {
    assert(argc == 2);
    cout << "block,table,used,width,end,b,states,exact,delay,p1,p2,p3,p4,f1,f2,f3,f4,r1,r2,r3,"
            "r4\n";
    visit(argv[1], cin, [&](const Header &h) {
        V a(h.t.size());
        for (int i = 0; i < h.size(); i++)
            a[h.sel[i / 50]]++;
        for (int j = 0; j < (int)a.size(); j++)
            if (a[j])
                for (int end : {0, 1}) {
                    const auto &t = h.t[j];
                    Small base(t, end);
                    PairMachine m(base, end);
                    for (int b : {7, 8}) {
                        auto ids = m.quotient(b);
                        auto g = m.delay(ids, b);
                        auto classes = [](const V &v) {
                            return *max_element(v.begin(), v.end()) + 1;
                        };
                        cout << h.index << ',' << j << ',' << a[j] << ',' << base.bits << ','
                             << end << ',' << b << ',' << m.d << ',' << classes(ids) << ','
                             << classes(g);
                        array<A, 4> z;
                        for (int k = 0; k < 4; k++)
                            z[k] = m.pre(k + 1, g);
                        for (int col : {0, 2, 3})
                            for (auto x : z)
                                cout << ',' << x[col];
                        cout << '\n';
                    }
                }
    });
}

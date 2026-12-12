#include "retime.hpp"
using namespace retime;
long long cases = 0, edges = 0, rangeSites = 0, checks = 0, assign = 0, legal = 0;
vector<int> naive(const Graph &g, int side, int start, int cap, bool &infinite) {
    vector<vector<pair<int, int>>> adj(g.r);
    for (auto e : g.e)
        adj[side ? e.u : e.v].emplace_back(side ? e.v : e.u, g.label[e.u]);
    vector<int> w, cur{start};
    infinite = false;
    for (int t = 0; t < cap; t++) {
        int c = -1;
        vector<int> next;
        for (int u : cur)
            for (auto [v, a] : adj[u]) {
                if (c > 0 && c != a)
                    return w;
                c = a;
                next.push_back(v);
            }
        w.push_back(c);
        sort(next.begin(), next.end());
        next.erase(unique(next.begin(), next.end()), next.end());
        cur.swap(next);
    }
    infinite = true;
    return w;
}
vector<int> inverse(const vector<int> &a) {
    vector<int> x;
    for (auto j = a.rbegin(); j != a.rend(); j++)
        x.push_back(-*j);
    return x;
}
vector<int> mul(vector<int> x, const vector<int> &y) {
    for (int a : y)
        if (!x.empty() && a == -x.back())
            x.pop_back();
        else
            x.push_back(a);
    return x;
}
void group_test(const Graph &g) {
    int r = g.r;
    vector<vector<int>> H(r);
    vector<int> time(r);
    vector<map<int, vector<int>>> allowed(r);
    for (int i = 0; i < r; i++) {
        allowed[i][0] = {};
        for (int j : {0, 1}) {
            bool inf = false;
            auto w = naive(g, j, i, 2, inf);
            for (int l = 1; l <= int(w.size()); l++) {
                vector<int> z(w.begin(), w.begin() + l);
                reverse(z.begin(), z.end());
                if (j)
                    for (int &a : z)
                        a = -a;
                allowed[i][j ? l : -l] = z;
            }
        }
    }
    vector<vector<int>> vs{{}};
    for (int a : {-2, -1, 1, 2}) {
        vs.push_back({a});
        for (int b : {-2, -1, 1, 2})
            if (b != -a)
                vs.push_back({a, b});
    }
    function<void(int, bool)> rec = [&](int i, bool ok) {
        if (i < r) {
            for (auto &h : vs) {
                H[i] = h;
                time[i] = 0;
                for (int a : h)
                    time[i] -= (a > 0 ? 1 : -1);
                bool y = allowed[i].count(time[i]) && allowed[i][time[i]] == h;
                rec(i + 1, ok && y);
            }
            return;
        }
        bool pos = true;
        for (auto [u, v, w] : g.e) {
            if (time[u] > 1 + time[v])
                ok = false;
            auto a = mul(mul(H[u], {g.label[u]}), inverse(H[v]));
            for (int b : a)
                if (b < 0)
                    pos = false;
            if (!pos && !ok)
                break;
        }
        if (ok != pos)
            abort();
        assign++;
        legal += ok;
    };
    rec(0, true);
}
void check(vector<Byte> l, bool refine, bool signed_check) {
    vector<Run> x;
    for (int a : l)
        if (!refine && !x.empty() && x.back().a == a)
            x.back().w++;
        else
            x.push_back({a, 1});
    auto o = Order::initial(x);
    Graph g(o);
    edges += g.e.size();
    cases++;
    for (int a = 0; a < 2; a++) {
        auto v = g.limits(a), u = g.limits<3>(a);
        assert(v == u);
        for (int j = 0; j < g.r; j++) {
            bool inf = false;
            auto w = naive(g, a, j, 2 * g.r + 2, inf);
            if (v[j] != (inf ? INF : int(w.size()))) {
                for (auto i : l)
                    cerr << int(i);
                cerr << " " << a << " " << j << " " << v[j] << " " << w.size() << endl;
                abort();
            }
            checks++;
        }
    }
    if (signed_check && g.r <= 4) {
        auto f = standard(l);
        int t = 0, m = 0;
        do {
            t = f[t];
            m++;
        } while (t);
        if (m == int(l.size()))
            group_test(g);
    }
}
int main() {
    mt19937 rng(712);
    for (int k = 0; k < 7000; k++) {
        int n = 1 + rng() % 300;
        vector<Range> b(n);
        for (int i = 0; i < n; i++)
            if (rng() % 11) {
                int x = rng() % n, y = rng() % n;
                b[i] = {min(x, y), max(x, y) + 1};
            }
        vector<int> d(n, INF);
        bool change = true;
        while (change) {
            change = false;
            for (int i = 0; i < n; i++) {
                int w = 0;
                if (b[i].l >= 0) {
                    w = *min_element(d.begin() + b[i].l, d.begin() + b[i].h);
                    if (w < INF)
                        w++;
                }
                if (w < d[i])
                    d[i] = w, change = true;
            }
        }
        if (d != Dist<64>(b).d || d != Dist<5>(b).d || d != Dist<1>(b).d)
            abort();
        rangeSites += n;
    }
    for (int a : {2, 3}) {
        vector<Byte> v;
        function<void()> rec = [&]() {
            if (v.size())
                for (bool fine : {true, false})
                    check(v, fine, a == 2 && v.size() <= 7);
            if (v.size() < (a == 2 ? 12 : 8))
                for (int c = 0; c < a; c++) {
                    v.push_back(c);
                    rec();
                    v.pop_back();
                }
        };
        rec();
    }
    for (int k = 0; k < 320; k++) {
        int n = 1 + rng() % 100, a = 2 + rng() % 15;
        vector<Byte> v(n);
        for (auto &c : v)
            c = rng() % a;
        check(v, k % 10 == 0, false);
    }
    cout << "range sites " << rangeSites << " cases " << cases << " edges " << edges << " checks "
         << checks << " arbitrary assignments " << assign << " legal " << legal << endl;
}

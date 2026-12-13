#include "direct.hpp"

using namespace large;
long long cases = 0, multi = 0, checked = 0, periods = 0, cycles = 0, crosses = 0, mixed = 0;
vector<Byte> evaluate(const Graph &g) {
    g.verify();
    vector<int> send, off(g.a.size(), -1);
    for (int i : g.X)
        send.insert(send.end(), g.a[i].w, i);
    int n = 0, x = -1;
    for (int i : g.Y) {
        off[i] = n;
        n += g.a[i].w;
    }
    vector<int> start(g.a.size(), -1);
    n = 0;
    for (int i : g.X) {
        start[i] = n;
        n += g.a[i].w;
    }
    for (int i = 0; i < int(g.a.size()); i++)
        if (g.a[i].u < 0)
            x = i;
    vector<Byte> ans;
    int d = 0;
    for (int j = 0; j <= n; j++) {
        int c = g.a[x].label;
        if (c > 0)
            ans.push_back(c - 1);
        if (g.a[x].v < 0) {
            assert(j == n);
            break;
        }
        int w = off[x] + d;
        x = send[w];
        d = w - start[x];
    }
    reverse(ans.begin(), ans.end());
    return ans;
}
template <int T> void check(const Graph &g, const vector<Byte> &truth) {
    Builder<T> b(g, truth.size());
    auto p = b.h.resolve();
    p.audit();
    assert(p.emit() == truth);
    tiles::Make<T> z(g, truth.size());
    auto q = z.h.compile();
    auto f = tiles::audit(q);
    assert(f.emit() == truth);
    auto &s = b.h.stats;
    periods += s.periods;
    cycles += s.cycles;
    crosses += s.crosses;
    mixed += s.mixed;
    checked++;
}

long long wm = 0, wcross = 0, wc = 0;
template <int T> void expanded(Graph g, const vector<Byte> &truth) {
    using B = tiles::Make<T>;
    using U = typename B::U;
    array<U, 256> text;
    array<int, 256> len;
    static mt19937_64 gen(81 + T);
    for (int j = 0; j < 256; j++) {
        text[j] = gen();
        if constexpr (T > 8)
            text[j] = (text[j] << 64) | gen();
        len[j] = 1 + gen() % (T - 1);
    }
    vector<Byte> w;
    for (int x : truth)
        for (int j = len[x] - 1; j >= 0; j--)
            w.push_back(Byte(text[x] >> (8 * j)));
    tiles::Tape<T> h(w.size());
    Stats s;
    vector<typename B::Token> v(g.a.size());
    for (int i = 0; i < int(v.size()); i++) {
        int x = g.a[i].label;
        if (x > 0) {
            g.a[i].label = len[x - 1];
            v[i].v = text[x - 1] & B::mask(len[x - 1]);
        }
    }
    while (g.V) {
        Layer u(g.a.size());
        auto next = u.route(g, s);
        typename B::Work step(h, u, v);
        v = step.apply(!next.V);
        g = std::move(next);
    }
    h.master = v.at(0).id;
    wm += h.stats.mixed;
    wc++;
    wcross += h.stats.crosses;
    auto p = h.compile();
    assert(tiles::audit(p).emit() == w);
}

void verify(Graph g) {
    auto z = evaluate(g);
    check<1>(g, z);
    check<2>(g, z);
    check<4>(g, z);
    check<8>(g, z);
    check<16>(g, z);
    expanded<4>(g, z);
    expanded<8>(g, z);
    expanded<16>(g, z);
    cases++;
    multi += g.V > 1;
}

struct Strip {
    int width, label;
};
struct Belt {
    vector<Strip> s;
    vector<int> y;
};
void try_case(const vector<Belt> &belts, bool every) {
    int h = belts.size(), n = 0;
    for (auto s : belts.front().s)
        n += s.width;
    vector<int> p(n);
    iota(p.begin(), p.end(), 0);
    for (auto &b : belts) {
        vector<int> pos(b.s.size()), f;
        int x = 0;
        for (int j : b.y) {
            pos[j] = x;
            x += b.s[j].width;
        }
        for (int j = 0; j < int(b.s.size()); j++)
            for (int k = 0; k < b.s[j].width; k++)
                f.push_back(pos[j] + k);
        assert(int(f.size()) == n);
        for (auto &v : p)
            v = f[v];
    }
    int n0 = 0, j = 0;
    do {
        j = p[j];
        n0++;
    } while (j);
    if (n0 != n)
        return;
    for (int mark = 0; mark < (every ? n : 1); mark++) {
        Graph g;
        g.V = h;
        vector<int> tail;
        for (int v = 0; v < h; v++) {
            int u = (v + 1) % h;
            auto &b = belts[v];
            vector<vector<int>> ids;
            int x = 0;
            for (auto s : b.s) {
                ids.emplace_back();
                auto add = [&](int m) {
                    if (m) {
                        int j = g.add(v, u, m, s.label);
                        g.X.push_back(j);
                        ids.back().push_back(j);
                    }
                };
                if (!v && mark >= x && mark < x + s.width) {
                    add(mark - x);
                    g.X.push_back(g.add(v, -1, 1, 0));
                    ids.back().push_back(g.add(-1, u, 1, s.label));
                    add(x + s.width - mark - 1);
                } else
                    add(s.width);
                x += s.width;
            }
            for (int j : b.y)
                for (int i : ids[j])
                    (u == 0 ? tail : g.Y).push_back(i);
        }
        g.Y.insert(g.Y.begin(), tail.begin(), tail.end());
        verify(move(g));
    }
}
void cases_on_belts() {
    for (int d : {2, 3}) {
        vector<int> v;
        function<void()> rec = [&] {
            if (!v.empty()) {
                Belt b;
                for (int a : v) {
                    if (b.s.empty() || b.s.back().label != a + 1)
                        b.s.push_back({1, a + 1});
                    else
                        b.s.back().width++;
                }
                for (int a = 1; a <= d; a++)
                    for (int j = 0; j < int(b.s.size()); j++)
                        if (b.s[j].label == a)
                            b.y.push_back(j);
                try_case({b}, true);
            }
            if (v.size() < size_t(d == 2 ? 11 : 7))
                for (int a = 0; a < d; a++) {
                    v.push_back(a);
                    rec();
                    v.pop_back();
                }
        };
        rec();
    }
    mt19937 g(853);
    for (int k = 0; k < 9000; k++) {
        int n = 1 + g() % 38, h = 1 + g() % 5;
        vector<Belt> b(h);
        for (auto &a : b) {
            int q = n;
            while (q) {
                int w = min(q, 1 + int(g() % 7));
                a.y.push_back(a.s.size());
                a.s.push_back({w, 1 + int(g() % 256)});
                q -= w;
            }
            shuffle(a.y.begin(), a.y.end(), g);
        }
        try_case(b, k < 800);
    }
    for (int n : {2, 3, 23, 65, 135, 4096, 12753})
        for (int j = 1; j < n && j < 23; j++) {
            Belt a{{{n - j, 1}, {j, 2}}, {1, 0}};
            try_case({a}, n < 100);
        }
}

int main() {
    cases_on_belts();
    cout << "weighted " << wc << " crossing " << wcross << " mixed " << wm << endl;
    cout << "cases " << cases << " multi " << multi << " checked " << checked << " cycles "
         << cycles << " repeats " << periods << " crosses " << crosses << " mixed " << mixed
         << endl;
}

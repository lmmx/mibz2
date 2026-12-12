#include "sweeps.hpp"
#include "frontier.hpp"
using namespace crossing;
using frontier::List;
long long cases = 0, nmoves = 0, ncells = 0, matrices = 0, fields = 0, names = 0, keys = 0;
Router r;
void check(const V &code, int S, int W, int K, const vector<U> *cells = nullptr,
           const sweeps::Geometry *g = nullptr) {
    vector<Action> a;
    List cost, ref, state(S);
    iota(state.begin(), state.end(), 0);
    List used = state;
    V t;
    for (int q : code) {
        a.push_back({q, true});
        cost.push_back(unsigned(q + 1103) * 0x1234567u + unsigned(a.size()));
        t.push_back(used.at(q) & 255u);
        ref.push_back(used.at(q));
        used[q] += cost.back() << 8;
        rotate(used.begin(), used.begin() + q, used.begin() + q + 1);
    }
    auto decoded = decode(r, a, S, W, K);
    assert(decoded == t);
    if (S <= 256) {
        frontier::Tree f(S, W, K, a, cost, state);
        assert(f.out == ref && state == used);
        fields += f.fields;
        names += f.full;
        keys += f.keys;
    }
    if (cells) {
        int b = g->B;
        for (int i = 0; i < S; i++)
            assert((used[i] & 255u) == unsigned(i));
        auto out = g->read(decoded);
        for (int j = 0; j < b; j++)
            for (int i = 0; i < b; i++)
                assert(out[j * b + i] == (*cells)[i * b + j]);
        matrices++;
        ncells += b * b;
    }
    cases++;
    nmoves += code.size();
}
int main() {
    mt19937_64 rng(120284);
    for (int s = 1; s <= 5; s++) {
        for (int n = 1, m = s; n <= 10 && m < 14000; n++, m *= s) {
            V code(n);
            for (int x = 0; x < m; x++) {
                int v = x;
                for (int &t : code)
                    t = v % s, v /= s;
                check(code, s, 7, 2);
            }
        }
    }
    for (int S : {1, 2, 3, 7, 23, 63, 64, 65, 127, 128, 253, 256}) {
        for (int i = 0; i < 22; i++) {
            V code(1207);
            for (int &q : code)
                q = i == 0 ? 0 : i == 1 ? S - 1 : i == 2 ? 1 % S : rng() % S;
            int K = 1 + rng() % 64, W = K + rng() % 213;
            r.R = 1 + rng() % 7;
            check(code, S, W, K);
        }
    }
    int t = 0;
    for (int b : {2, 3, 4, 5, 6, 7, 8}) {
        for (int z = 2; z * b * b + 1 <= 256 && z <= 20; z++) {
            sweeps::Geometry g(b, z);
            int reps = b == 2 && z == 2 ? 16 : b == 2 && z == 3 ? 1296 : 6;
            for (int i = 0; i < reps; i++) {
                vector<U> v(b * b);
                int u = i;
                for (auto &x : v) {
                    if (reps > 10) {
                        x = u % g.variants;
                        u /= int(g.variants);
                    } else
                        x = rng() % g.variants;
                }
                auto code = g.compile(v);
                for (int x : code)
                    assert(x > 0 && x < g.n);
                r.R = 2 + rng() % 7;
                check(code, g.n, 113, 11, &v, &g);
                t++;
            }
        }
    }
    long long routes = 0;
    for (int d = 1; d <= 9; d++)
        for (int j = 0; j < 91; j++) {
            int size = 1 + rng() % 940;
            V p = seq(size), x = seq(size);
            if (j % 4 == 1)
                reverse(p.begin(), p.end());
            if (j % 4 == 2)
                shuffle(p.begin(), p.end(), rng);
            if (j % 4 == 3)
                for (int &k : p)
                    if (rng() % 2)
                        k = -1;
            r.R = d;
            auto y = r.route(x, p, size);
            for (int i = 0; i < size; i++)
                if (p[i] >= 0)
                    assert(y[p[i]] == i);
            routes += size;
        }
    cout << "streams " << cases << " moves " << nmoves << " fields " << fields << " all_states "
         << names << " leaf " << keys << '\n';
    cout << "matrices " << matrices << " cells " << ncells << " single_step " << routes << '\n';
    cout << "packets " << r.packets << " active " << r.active << " path_rows " << r.total
         << " cut_roots " << r.forward << " cut_edges " << r.back << " max_depth " << r.maxdepth
         << endl;
}

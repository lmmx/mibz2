#include "mixer.hpp"
using namespace mixer;

void test_binary(const Bin &z, const Tape &out) {
    measure::Directory rank(z.column.bits);
    int at = z.p, n = out.n, base = n - rank.c.back();
    for (int j = 0; j < n; j++) {
        if (j)
            assert(at != z.p);
        int b = z.column.bit(at);
        assert(b == out.bit(j));
        int before = rank.ones(z.column.bits, at);
        at = b ? base + before : at - before;
    }
    assert(at == z.p);
}

// Recover actual rank order inside the twelve-letter column and check that
// each representative comparison is between members of one consecutive row.
void protected_positions(const Dimensions &d, const Y &column) {
    int cum[alphabet + 1]{};
    for (auto x : column)
        cum[x + 1]++;
    partial_sum(begin(cum), end(cum), begin(cum));
    V step;
    for (auto x : column)
        step.push_back(cum[x]++);
    V at(d.m);
    iota(at.begin(), at.end(), d.prim);
    for (int j = 0; j < d.s; j++) {
        int prev = 1 << (d.Q * j);
        for (int level = 0; level < d.stage; level++) {
            if (level < d.k || (level >= d.k + d.idbits && level < 2 * d.k + d.idbits)) {
                bool first = level < d.k;
                for (int p = 0; p < prev; p++)
                    for (int cell = 0; cell < d.M / (prev * d.X); cell++) {
                        auto left = [&](int x) {
                            return (cell * prev * d.X + x * prev + p) * d.G;
                        };
                        for (int x = 0; x < d.X; x++) {
                            int k = left(x);
                            for (int c = 0; c < d.G; c++)
                                assert(column[at[k + c]] == 0 && at[k + c] == at[k] + c);
                            if (first && x)
                                assert(at[k] == at[left(x - 1)] + d.G);
                        }
                        if (!first)
                            d.edges([&](int x, int y, bool) {
                                assert(at[left(y)] == at[left(x)] + d.G);
                            });
                    }
            }
            for (int &r : at)
                r = step[r];
        }
    }
    for (int j = d.s * d.stage; j < d.height; j++)
        for (int &r : at)
            r = step[r];
    for (int x = 0; x < d.m; x++)
        assert(at[x] == d.prim + (x + 1) % d.m);
}
void go(const Dimensions &d, int trials, mt19937_64 &g) {
    int edges = d.census(), rejects = 0;
    for (int it = 0; it < trials; it++) {
        V given(d.m);
        for (int &x : given)
            x = it == 1 ? 0 : it == 2 ? 1 : int(g() & 1);
        Y original = d.raw(given);
        int prim = -1;
        Y v = circular(original, prim);
        assert(prim == d.prim);
        Bin z{prim, encode(v)};
        Cost counts;
        auto bits = invert(z, d, counts);
        assert(bits == given);
        Tape response = d.spell(bits);
        for (int i = 0; i < int(original.size()); i++)
            assert(int(measure::take(response.bits, len * i, len)) == cd.word[original[i]]);
        test_binary(z, response);
        protected_positions(d, v);
        int nwrong = d.m > 20000 ? 1 : 12;
        for (int w = 0; w < nwrong; w++) {
            int i = g() % z.column.n;
            z.column.bits[i >> 6] ^= U(1) << (i & 63);
            Cost r;
            assert(invert(z, d, r).empty());
            z.column.bits[i >> 6] ^= U(1) << (i & 63);
            rejects++;
        }
        // Changes within a legal small alphabet exercise the list recognizer.
        for (int h = 0; h < nwrong; h++) {
            int i = g() % v.size();
            auto u = v;
            u[i] = (u[i] + 1) % alphabet;
            Cost r;
            bool bad = false;
            try {
                Verifier b(d, u, r);
                b.test(prim);
            } catch (Reject &) {
                bad = true;
            }
            assert(bad);
            rejects++;
        }
        cout << d.k << ',' << d.g << ',' << d.s << ',' << d.G << ',' << it << ',' << d.X << ','
             << edges << ',' << d.m << ',' << d.height << ',' << d.n << ',' << z.column.runs()
             << ',' << counts.nodes << ',' << counts.lits << ',' << counts.choice_runs << ','
             << counts.patterns << ',' << counts.probes << ',' << rejects << endl;
    }
}
int main() {
    mt19937_64 g(72518271);
    cout << "k,g,stages,G,trial,X,edges,m,height,n,runs,nodes,literals,generated,visits,probes,"
            "rejected"
         << endl;
    go(Dimensions(1, 2, 1, 1), 4, g);
    go(Dimensions(1, 2, 1, 8), 5, g);
    go(Dimensions(1, 8, 1, 4), 4, g);
    go(Dimensions(1, 2, 2, 2), 1, g);
    go(Dimensions(4, 2, 1, 2), 1, g);
}

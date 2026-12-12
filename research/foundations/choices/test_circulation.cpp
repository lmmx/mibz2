#include "circulation.hpp"
using namespace circulation;
Cost tot;
long long tests = 0, queries = 0;
void verify(const vector<Phase> &v, int p = -1) {
    Census z(v, p);
    auto w = z.work;
    assert(w.rounds <= w.faults);
    assert(w.open_words <= w.rows / 32 + 2 * w.phases);
    assert(w.closed_words <= v[0].n / 32 + w.rounds);
    assert(w.labels <= 2 * w.faults);
    tot.rows += w.rows;
    tot.faults += w.faults;
    tot.phases += w.phases;
    tot.open_words += w.open_words;
    tot.closed_words += w.closed_words;
    tot.skipped += w.skipped;
    tot.rounds += w.rounds;
    tot.compact += w.compact;
    tot.labels += w.labels;
    tot.cycles += w.cycles;
    vector<V> link(v.size()), indeg(v.size()), seen(v.size());
    for (int i = 0; i < int(v.size()); i++) {
        link[i].assign(v[i].n, -1);
        indeg[i].resize(v[i].n);
        seen[i].resize(v[i].n);
    }
    for (int i = 0; i < int(v.size()); i++) {
        int j = (i + 1) % int(v.size()), h = v[j].left;
        for (int x = 0; x < v[i].n; x++)
            if (!v[i].death.at(x)) {
                link[i][x] = h;
                indeg[j].at(h)++;
                h++;
            }
    }
    auto follow = [&](Slot t, bool mark) {
        auto x = t;
        int n = 0;
        do {
            if (mark)
                assert(!seen[x.phase][x.pos]++);
            n++;
            int j = link[x.phase][x.pos];
            if (j < 0)
                return make_pair(x, n);
            x = {int((x.phase + 1) % v.size()), j};
            assert(n <= w.rows);
        } while (x != t);
        return make_pair(Slot{-1, -1}, n);
    };
    for (auto h : z.paths) {
        assert(!indeg.at(h.from.phase).at(h.from.pos));
        auto c = follow(h.from, true);
        assert(c.first == h.to && c.second == h.steps);
    }
    long long silent = 0;
    for (int i = 0; i < int(v.size()); i++)
        for (int j = 0; j < v[i].n; j++)
            if (!seen[i][j])
                silent++;
    assert(silent == w.cycles * int(v.size()));
    if (p >= 0) {
        auto c = follow({0, p}, false);
        assert(c.first == z.target && c.second == z.remaining);
        queries++;
    }
    tests++;
}
void all(vector<Phase> &z, int i) {
    int q = z.size();
    if (i == q) {
        for (int j = -1; j < z[0].n; j++)
            verify(z, j);
        return;
    }
    int k = (i + 1) % q;
    for (int x = 0; x < (1 << z[i].n); x++) {
        z[i].death.w[0] = x;
        int survive = z[i].n - popcount(unsigned(x));
        for (int u = 0; u <= z[k].n - survive; u++) {
            z[k].left = u;
            all(z, i + 1);
        }
    }
}
int main() {
    for (int q : {1, 2, 3})
        for (int a = 0; a <= (q == 1 ? 12 : q == 2 ? 5 : 2); a++) {
            vector<Phase> v;
            for (int i = 0; i < q; i++)
                v.emplace_back(a);
            all(v, 0);
        }
    mt19937 rng(12308);
    for (int i = 0; i < 1600; i++) {
        int q = 1 + rng() % 19, cap = i < 30 ? 12881 : 900;
        vector<Phase> v;
        for (int j = 0; j < q; j++)
            v.emplace_back(rng() % (cap + 1));
        for (int j = 0; j < q; j++) {
            int k = (j + 1) % q;
            int n = v[j].n, d = min(n, v[k].n);
            d = i % 5 == 0 ? d : rng() % (d + 1);
            V order(n);
            iota(order.begin(), order.end(), 0);
            shuffle(order.begin(), order.end(), rng);
            for (int l = d; l < n; l++)
                v[j].death.set(order[l]);
            v[k].left = rng() % (v[k].n - d + 1);
        }
        verify(v, v[0].n ? int(rng() % v[0].n) : -1);
    }
    for (int q : {1, 2, 5, 96}) {
        int n = 900000 / q;
        vector<Phase> v(q, Phase(n));
        v[0].left = 1;
        v[q - 1].death.set(n - 1);
        verify(v, n / 2);
        v[0].left = 0;
        v[q - 1].death = Bits(n);
        v[q - 1].death.set(0);
        verify(v, n / 3);
        v[0].left = 1;
        v[q - 1].death.set(n - 1);
        verify(v, n / 4);
    }
    cout << "cycles " << tests << " queries " << queries << " rows " << tot.rows << " phases "
         << tot.phases << " deaths " << tot.faults << " open " << tot.open_words << " closed "
         << tot.closed_words << " labels " << tot.labels << " compactions " << tot.compact
         << " passes " << tot.rounds << " skipped " << tot.skipped << " fixed " << tot.cycles
         << endl;
}

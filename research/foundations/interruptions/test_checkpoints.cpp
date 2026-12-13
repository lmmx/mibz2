#include "checkpoints.hpp"
using namespace checkpoints;
mt19937 bits(938072);
long long tests = 0, hits = 0, whole = 0, steps = 0, deaths = 0, closed = 0, observed = 0,
          rounds = 0, skips = 0;
void verify(const vector<Phase> &v, int rate) {
    int q = v.size();
    vector<V> link(q), s(q), d(q);
    vector<Bits> watch;
    for (auto &h : v) {
        watch.emplace_back(h.n);
        for (int j = 0; j < h.n; j++)
            if (int(bits() % 10000) < rate)
                watch.back().set(j);
    }
    for (int j = 0; j < q; j++) {
        int h = (j + 1) % q, u = v[h].left;
        for (int i = 0; i < v[j].n; i++)
            link[j].push_back(v[j].death.at(i) ? -1 : u++);
        s[j].resize(v[j].n, INT_MAX);
        d[j].resize(v[j].n, INT_MAX);
    }
    Batch b(v, watch);
    Census old(v);
    assert(b.paths.size() == old.paths.size());
    assert(b.work.cycles == old.work.cycles);
    assert(b.work.rounds <= b.entries && b.entries <= int64_t(b.hits.size() + b.paths.size()));
    assert(b.work.closed_words <= v[0].n / 32 + b.work.rounds);
    assert(b.observed == b.work.open_words);
    auto follow = [&](Slot z, int id, int count) {
        auto x = z;
        for (int i = 0; i < count; i++) {
            int j = x.phase, k = x.pos;
            assert(k >= 0 && k < v[j].n && s[j][k] == INT_MAX);
            s[j][k] = id;
            d[j][k] = i;
            x = {(j + 1) % q, link[j][k]};
        }
        if (id < 0)
            assert(x == z);
        else
            assert(x.pos == -1);
    };
    for (int i = 0; i < int(b.paths.size()); i++) {
        auto p = b.paths[i], z = old.paths[i];
        assert(p.from == z.from && p.to == z.to && p.steps == z.steps);
        follow(p.from, i, p.steps);
    }
    for (int i = b.first; i < b.last; i++)
        follow({0, i}, ~i, q);
    int h = 0;
    for (int j = 0; j < q; j++)
        for (int i = 0; i < v[j].n; i++) {
            assert(s[j][i] != INT_MAX);
            if (watch[j].at(i)) {
                auto p = b.hits.at(h++);
                assert(p.row.phase == j && p.row.pos == i && p.path == s[j][i] &&
                       p.offset == d[j][i]);
                closed += p.path < 0;
            }
        }
    assert(h == int(b.hits.size()));
    hits += h;
    tests++;
    steps += b.work.rows;
    deaths += b.work.faults;
    observed += b.observed;
    whole += rate == 10000;
    rounds += b.work.rounds;
    skips += b.work.skipped;
}
void verify(const vector<Phase> &v) {
    verify(v, 10000);
    verify(v, bits() % 10000);
}

void all(vector<Phase> &z, int i) {
    int q = z.size();
    if (i == q) {
        verify(z);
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
        verify(v, i % 100 == 0 ? 0 : bits() % 10001);
    }
    for (int q : {1, 2, 5, 96}) {
        int n = 900000 / q;
        vector<Phase> v(q, Phase(n));
        v[0].left = 1;
        v[q - 1].death.set(n - 1);
        verify(v, 10000);
        v[0].left = 0;
        v[q - 1].death = Bits(n);
        v[q - 1].death.set(0);
        verify(v, 30);
        v[0].left = 1;
        v[q - 1].death.set(n - 1);
        verify(v, 0);
    }
    cout << "tests " << tests << " all " << whole << " rows " << steps << " queries " << hits
         << " closed " << closed << " deaths " << deaths << " observe " << observed << " turns "
         << rounds << " skipped " << skips << endl;
}

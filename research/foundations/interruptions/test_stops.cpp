#include "stops.hpp"
using namespace stops;
int main() {
    Counts w;
    R gen(6019253);
    long long tests = 0, words = 0, whole = 0;
    auto one = [&](V a, int h, int span, int mode) {
        auto t = Tree::encode(h, a);
        V seen(2 << h), expected;
        vector<pair<int, int>> q;
        for (int i = 0; i < int(a.size()); i++) {
            for (int j = 0; j <= h; j++) {
                int u = (1 << j) + (a[i] >> (h - j));
                int k = seen[u]++;
                if ((mode >= 0 && int(gen() % 100) < mode) ||
                    (mode < 0 && ((~mode >> (i * (h + 1) + j)) & 1))) {
                    q.emplace_back(u, k);
                    expected.push_back(i);
                }
            }
        }
        for (int j = 0; j < int(q.size()); j++) {
            int k = j + gen() % (int(q.size()) - j);
            swap(q[j], q[k]);
            swap(expected[j], expected[k]);
        }
        auto y = recover(t, q, span, w);
        assert(y.word == a && y.root == expected);
        whole += mode == 100;
        tests++;
        words += a.size();
    };
    for (int h = 0; h <= 3; h++) {
        for (int n = 1; n * (2 * h + 1) <= 12; n++) {
            for (int v = 0; v < (1 << (n * h)); v++) {
                V a(n);
                for (int j = 0; j < n; j++)
                    a[j] = (v >> (j * h)) & ((1 << h) - 1);
                for (int mask = 0; mask < (1 << (n * (h + 1))); mask++)
                    one(a, h, max(1, h), ~mask);
            }
        }
    }
    for (int j = 0; j < 400; j++) {
        int h = 1 + gen() % 12, n = 2 + gen() % 350;
        V a(n);
        for (int &v : a)
            v = (j % 5 == 0 ? 0 : gen() % (1 << h));
        one(a, h, 1 + gen() % min(h, 6), gen() % 101);
    }
    for (int h = 6; h <= 16; h += 2) {
        V a(1 << h);
        for (int &v : a)
            v = gen() % (1 << h);
        one(a, h, 4, 1);
        one(a, h, 5, 100);
        fill(a.begin(), a.end(), 0);
        one(a, h, 6, 8);
    }
    cout << "tests " << tests << " words " << words << " all " << whole << " requests "
         << w.asks << " copies " << w.copies << " bands " << w.bands << " bits " << w.base
         << " expanded " << w.expanded << " steps " << w.lookups << " leaf " << w.words << endl;
}

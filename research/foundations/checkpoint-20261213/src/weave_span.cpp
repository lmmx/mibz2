// Exact support in transmitted bit order of every action change.
#include "phase.hpp"
using namespace phase;
int main(int argc, char **argv) {
    assert(argc == 3);
    ifstream t(argv[2]);
    string s;
    getline(t, s);
    cout << "block\tmagic\tend\tfirst\tlast\n";
    visit(argv[1], cin, [&](const Header &h) {
        if (h.n <= 500000)
            return;
        getline(t, s);
        istringstream row(s);
        int k, n;
        string a, b, c, r;
        row >> k >> n >> a >> b >> c >> r;
        assert(row && k == h.index && int(c.size()) == n);
        replace(r.begin(), r.end(), ',', ' ');
        istringstream in(r);
        V first, last;
        int i;
        while (in >> i) {
            int x = h.symbol[i], y = h.symbol[i + 1], z = h.symbol[i + 3];
            int l = h.position[i + 4], u = 0;
            auto add = [&](int j, int alt) {
                const auto &t = h.t[h.sel[j / 50]];
                int old = h.symbol[j], w = t.lengths[old];
                assert(t.lengths[alt] == w);
                for (int p = 0; p < w; p++)
                    if ((t.codes[alt] ^ t.codes[old]) & (1 << (w - 1 - p))) {
                        l = min(l, h.position[j] + p);
                        u = max(u, h.position[j] + p);
                    }
            };
            add(i, y - (x >= y));
            add(i + 1, x + (x < y));
            add(i + 3, 5 - z);
            assert(l <= u && (last.empty() || l > last.back()));
            first.push_back(l);
            last.push_back(u);
        }
        assert(int(first.size()) == n);
        cout << k << '\t' << h.magic << '\t' << h.end;
        auto put = [](const V &v) {
            char d = '\t';
            for (int x : v) {
                cout << d << x;
                d = ',';
            }
        };
        put(first);
        put(last);
        cout << '\n';
    });
}

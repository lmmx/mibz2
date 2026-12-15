#include "weave_replay.hpp"
int main(int argc, char **argv) {
    assert(argc == 5 || argc == 7);
    int low = argc == 7 ? stoi(argv[5]) : 0, high = argc == 7 ? stoi(argv[6]) : 431;
    ios::sync_with_stdio(false);
    ifstream answer(argv[2], ios::binary), shapes(argv[3]), orders(argv[4]);
    assert(answer && shapes && orders);
    string line;
    getline(shapes, line);
    vector<Case> z(431);
    Case c;
    while (c.read(shapes))
        z.at(c.id) = c;
    int k, r;
    while (orders >> k >> r >> line) {
        auto &s = z.at(k).sel;
        assert(r == int(s.size() + 1));
        s.push_back(line);
    }
    assert(orders.eof());
    cout << "block,choices,alternatives,length,bytes,ms\n";
    phase::visit(argv[1], cin, [&](const Header &h, const Block &b) {
        if (b.n <= 500000) {
            answer.seekg(finish(oracle(b.last(), b.p)).size(), ios::cur);
            return;
        }
        auto &a = z.at(b.id);
        assert(!a.p.empty() && a.id == b.id);
        V pos(a.p.size(), -1), go(a.p.size());
        int n = 0;
        for (int i = 0; i < int(a.p.size()); i++) {
            int u = a.p[i];
            assert(pos.at(u) == -1);
            pos[u] = n;
            n += a.w[u];
            go[u] = a.p[(i + 1) % go.size()];
        }
        assert(n > 0 && n < 2000000);
        Y ref(n);
        answer.read((char *)ref.data(), n);
        assert(answer);
        if (b.id < low || b.id >= high)
            return;
        auto t = clock();
        Stream y(h, a);
        y.test(a, go, pos, ref, string((a.actions.size() + 3) / 4, '0'));
        for (auto &v : a.sel)
            y.test(a, go, pos, ref, v);
        cout << b.id << ',' << a.actions.size() << ',' << a.sel.size() << ',' << n << ','
             << n * a.sel.size() << ',' << 1000. * (clock() - t) / CLOCKS_PER_SEC << endl;
    });
    assert(answer.peek() == EOF);
}

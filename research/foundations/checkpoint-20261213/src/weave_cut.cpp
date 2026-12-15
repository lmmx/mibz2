// Independent re-extraction of the 0e554bcd anonymous four-action choices,
// directly on the entropy tape and true column. Trusted blocks only.
#include "phase.hpp"
using namespace phase;
bool opens(const Header &h, int i) {
    int x = h.symbol[i], y = h.symbol[i + 1], z = h.symbol[i + 2], u = h.symbol[i + 3];
    if (x < 2 || y < 3 || z < 3 || u < 2 || u > 3)
        return false;
    auto changed = [&](int k, int val) {
        auto &t = h.t[h.sel[k / 50]];
        return val >= h.eob || t.lengths[val] != t.lengths[h.symbol[k]];
    };
    bool low = x < y;
    return !(changed(i, y - !low) || changed(i + 1, x + low) || changed(i + 3, 5 - u));
}
bool safe(const Y &f, const Y &l, const V &lf, int p, int x) {
    if ((p >= x && p <= x + 2) || f[x] != f[x + 2])
        return false;
    for (int a = x; a <= x + 2; a++) {
        if (l[a] == f[x])
            return false;
        int k = 1;
        for (int b = lf[a]; k < 4 && l[b] == l[a]; b = lf[b])
            ++k;
        if (k == 4)
            return false;
    }
    return true;
}
int main(int argc, char **argv) {
    assert(argc >= 3 && argc <= 5);
    int take = argc >= 4 ? stoi(argv[3]) : 96;
    ofstream sums;
    if (argc == 5)
        sums.open(argv[4]);
    ifstream raw(argv[2], ios::binary);
    cout << "block\ttotal\twidths\torder\tcontrol\tsites\n";
    int large = 0, cuts = 0;
    phase::visit(argv[1], cin, [&](const Header &h, const Block &b) {
        auto l = b.last();
        auto lf = standard(l);
        Y f(b.n);
        V g(b.n);
        for (int j = 0; j < b.n; j++) {
            f[lf[j]] = l[j];
            g[lf[j]] = j;
        }
        V opening;
        for (int i = 0; i + 4 < h.size(); i += 4)
            if (opens(h, i) && safe(f, l, lf, b.p, h.work[i]))
                opening.push_back(i);
        if (b.n <= 500000) {
            assert(opening.size() < 96);
            raw.seekg(finish(oracle(l, b.p)).size(), ios::cur);
            return;
        }
        ++large;
        cuts += opening.size();
        cout << b.id << '\t' << opening.size();
        if (take) {
            assert(int(opening.size()) >= take);
            opening.erase(opening.begin(), opening.end() - take);
        }
        V slots(b.n, -1);
        slots[b.p] = 0;
        int m = 1;
        string control;
        for (int i : opening) {
            int x = h.work[i];
            slots[x] = m++;
            slots[x + 1] = m++;
            control += h.symbol[i] >= h.symbol[i + 1] ? '1' : '0';
        }
        V w(m), ord;
        Y piece, out;
        int x = b.p;
        for (int j = 0; j < b.n; j++) {
            piece.push_back(f[x]);
            x = g[x];
            if (slots[x] == -1)
                continue;
            auto y = finish(piece);
            int s = ord.empty() ? 0 : slots[ord.back()];
            assert(!w[s] && y.size());
            w[s] = y.size();
            out.insert(out.end(), y.begin(), y.end());
            piece.clear();
            ord.push_back(x);
        }
        assert(x == b.p && int(ord.size()) == m && piece.empty());
        Y buf(out.size());
        raw.read((char *)buf.data(), buf.size());
        assert(raw && buf == out);
        rotate(ord.begin(), ord.end() - 1, ord.end());
        for (int &v : ord)
            v = slots[v];
        auto print = [](const V &v) {
            char sep = '\t';
            for (int x : v) {
                cout << sep << x;
                sep = ',';
            }
        };
        print(w);
        print(ord);
        cout << '\t' << control;
        print(opening);
        cout << '\n';
        if (argc == 5) {
            sums << b.id << ' ' << b.crc << ' ' << opening.size() << '\n';
            int j = 0;
            for (int slot : ord) {
                uint32_t s = 0;
                for (int i = 0; i < w[slot]; i++) {
                    s ^= uint32_t(out[j++]) << 24;
                    for (int h = 0; h < 8; h++)
                        s = (s << 1) ^ (s >> 31 ? 0x04c11db7u : 0);
                }
                sums << slot << ' ' << w[slot] << ' ' << s << '\n';
            }
            assert(j == int(out.size()) && sums);
        }
    });
    assert(raw.peek() == EOF && large == 233);
    cerr << large << " blocks " << cuts << " local choices\n";
}

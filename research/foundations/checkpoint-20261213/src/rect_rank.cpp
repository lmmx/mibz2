// Check every row and column against the pinned bytes, recover origin and leading terms.
#include "weave_replay.hpp"
using W = uint32_t;
struct Check {
    W t[8][256];
    Check() {
        for (W j = 0; j < 256; j++) {
            W x = j << 24;
            for (int k = 0; k < 8; k++) {
                for (int i = 0; i < 8; i++)
                    x = (x << 1) ^ (x >> 31 ? 0x04c11db7u : 0);
                t[k][j] = x;
            }
        }
    }
    W operator()(const Byte *p, int n) const {
        W x = ~W(0);
        while (n >= 8) {
            W y;
            memcpy(&y, p, 4);
            y = __builtin_bswap32(y) ^ x;
            x = t[7][y >> 24] ^ t[6][(y >> 16) & 255] ^ t[5][(y >> 8) & 255] ^ t[4][y & 255] ^
                t[3][p[4]] ^ t[2][p[5]] ^ t[1][p[6]] ^ t[0][p[7]];
            p += 8;
            n -= 8;
        }
        while (n-- > 0)
            x = (x << 8) ^ t[0][(x >> 24) ^ *p++];
        return ~x;
    }
};
using Buf = vector<U>;
struct Prefix {
    vector<Buf> v;
    int n, r = 0;
    I seen = 0;
    explicit Prefix(int m) : v(8 * m), n(m / 8) { assert(m % 8 == 0); }
    void add(const Byte *p, const Byte *q) {
        Buf x(n);
        for (int j = 0; j < n; j++) {
            U h, l;
            memcpy(&h, p + 8 * j, 8);
            memcpy(&l, q + 8 * j, 8);
            x[j] = h ^ l;
        }
        for (int i = 0; i < n; i++)
            while (x[i]) {
                auto &g = v[i * 64 + countr_zero(x[i])];
                if (g.empty()) {
                    g = move(x);
                    r++;
                    return;
                }
                ++seen;
                for (int j = i; j < n; j++)
                    x[j] ^= g[j];
            }
    }
};
int main(int argc, char **argv) {
    assert(argc == 9 || argc == 10);
    ifstream truth(argv[1], ios::binary), shapes(argv[2]), choices(argv[3]), info(argv[4]);
    int offset = stoi(argv[5]), bytes = stoi(argv[6]);
    ofstream piv(argv[7]), start(argv[8]);
    int k, lo, hi, nx, ny, nt;
    W inside, goal;
    info >> k >> lo >> hi >> inside >> goal >> nx >> ny >> nt;
    assert(truth && shapes && choices && info && piv && start);
    string line;
    getline(shapes, line);
    Case a;
    while (a.read(shapes) && a.id != k) {
    }
    assert(a.id == k);
    V pos(a.w.size(), -1), go(a.w.size());
    int n = 0, entry = -1;
    for (int i = 0; i < int(pos.size()); i++) {
        int x = a.p[i];
        go[x] = a.p[(i + 1) % pos.size()];
        assert(pos.at(x) == -1 && a.w[x] > 0);
        pos[x] = n;
        if (n == lo)
            entry = x;
        n += a.w[x];
    }
    assert(0 < lo && lo < hi && hi < n && entry != -1 && bytes <= hi - lo && bytes > 0);
    Check crc;
    Y orig(n), word(n);
    truth.seekg(offset);
    truth.read((char *)orig.data(), n);
    assert(truth && crc(orig.data(), n) == goal && crc(orig.data() + lo, hi - lo) == inside);
    Prefix basis(bytes);
    set<int> origins = {lo};
    for (int j = 0; j < nx + ny + nt; j++) {
        int b, r;
        choices >> b >> r >> line;
        assert(choices && b == k && r == j + 1 && line.size() == (a.control.size() + 3) / 4);
        V nib;
        for (char c : line) {
            int v = c <= '9' ? c - '0' : c - 'a' + 10;
            assert(0 <= v && v < 16);
            nib.push_back(v);
        }
        int x = 0, len = 0, y = -1;
        for (int i = 0; i < int(pos.size()); i++) {
            assert((x == 0) == (i == 0));
            if (x == entry)
                y = len;
            assert(len + a.w[x] <= n);
            memcpy(word.data() + len, orig.data() + pos[x], a.w[x]);
            len += a.w[x];
            x = go[x];
            if (x && ((nib[(x - 1) / 8] >> (((x - 1) / 2) & 3)) & 1))
                x = 1 + ((x - 1) ^ 1);
        }
        assert(!x && len == n && y >= 0 && y + hi - lo <= n);
        assert(word != orig && crc(word.data(), n) == goal);
        if (j < nx) {
            assert(y == lo && !memcmp(word.data(), orig.data(), lo) &&
                   !memcmp(word.data() + hi, orig.data() + hi, n - hi));
            assert(crc(word.data() + lo, hi - lo) == inside);
            basis.add(word.data() + lo, orig.data() + lo);
        } else if (j < nx + ny) {
            assert(!memcmp(word.data() + y, orig.data() + lo, hi - lo));
            origins.insert(y);
            start << y << '\n';
        } else {
            assert(origins.contains(y) && crc(word.data() + y, hi - lo) == inside);
        }
        if ((j & 1023) == 1023)
            cout << j + 1 << " rows rank " << basis.r << " operations " << basis.seen
                 << " origins " << origins.size() << endl;
    }
    assert(!(choices >> line));
    for (int i = 0; i < int(basis.v.size()); i++)
        if (!basis.v[i].empty())
            piv << i << '\n';
    if (argc == 10) {
        ofstream lead(argv[9]);
        assert(lead);
        for (int i = 0; i < int(basis.v.size()); i++)
            if (!basis.v[i].empty()) {
                const Byte *x = (const Byte *)basis.v[i].data();
                lead << i << ' ';
                for (int j = i / 8; j < min(i / 8 + 128, bytes); j++) {
                    lead << "0123456789abcdef"[x[j] >> 4] << "0123456789abcdef"[x[j] & 15];
                }
                lead << '\n';
            }
        assert(lead);
    }
    cout << n << " bytes " << basis.r << " pivots " << origins.size()
         << " distinct origins, minimum " << *origins.begin() << " maximum "
         << *origins.rbegin() << endl;
}

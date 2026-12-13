// Sum of local ranks in a block triangular family of mixed differences.
// Equal scores do not imply equal global ranks. No floating point operations.
#include <bits/stdc++.h>
using namespace std;
using B = uint8_t;
using U = uint64_t;
using Q = uint32_t;
using V = vector<int>;
struct Item {
    int x, len;
    array<B, 128> data{};
};
struct Stats {
    vector<Item> p;
    V t, offset, cell;
    Q seed = 1273971;
    Q next() {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        return seed;
    }
    Stats(const char *lead, const char *shifts) {
        ifstream l(lead), s(shifts);
        assert(l && s);
        int i;
        string h;
        while (l >> i >> h) {
            Item a{};
            a.x = i / 8;
            a.len = h.size() / 2;
            assert(i >= 0 && i < 8 * 270323 && a.len > 0 && a.len <= 128);
            for (int j = 0; j < a.len; j++)
                a.data[j] = stoi(h.substr(2 * j, 2), 0, 16);
            assert(countr_zero((unsigned)a.data[0]) == i % 8);
            p.push_back(a);
        }
        t.push_back(440010);
        while (s >> i) {
            assert(i >= 0 && i <= 899981 - 270323);
            t.push_back(i);
        }
        sort(t.begin(), t.end());
        t.erase(unique(t.begin(), t.end()), t.end());
        assert(t.size() < 65536 && p.size() < 65536 && l.eof() && s.eof());
    }
    template <int W> void build() {
        static_assert(W == 1 || W % 8 == 0);
        offset.assign((899981 + W - 1) / W + 1, 0);
        // Work with ordered pairs (p,t), ordered within a tile independently of rank.
        // The maximal shift is reserved as overall reference.
        auto each = [&](auto f) {
            for (int j = 0; j + 1 < int(t.size()); j++)
                for (int i = 0; i < int(p.size()); i++) {
                    int x = p[i].x + t[j];
                    if (p[i].len + x % W >= W)
                        f(x / W, i, j);
                }
        };
        each([&](int h, int, int) { ++offset[h + 1]; });
        partial_sum(offset.begin(), offset.end(), offset.begin());
        cell.resize(offset.back());
        auto a = offset;
        each([&](int h, int i, int j) { cell[a[h]++] = i + (j << 16); });
        for (int h = 0; h + 1 < int(offset.size()); h++) {
            assert(a[h] == offset[h + 1]);
            for (int i = offset[h]; i + 1 < offset[h + 1]; i++)
                swap(cell[i], cell[i + next() % (offset[h + 1] - i)]);
        }
    }
    template <int W> void price(string dest) {
        build<W>();
        constexpr int d = (W + 7) / 8;
        using A = array<U, d>;
        V basis(t.size()), hist(8 * W + 1);
        int full = 0, count = 0;
        for (int h = 0; h + 1 < int(offset.size()); h++) {
            if (offset[h] == offset[h + 1])
                continue;
            array<A, 8 * W> z{};
            int rank = 0;
            for (int k = offset[h]; k < offset[h + 1]; k++) {
                int v = cell[k], i = v & 65535, j = v >> 16;
                const auto &b = p[i];
                int q = (b.x + t[j]) % W, gap = t.back() - t[j];
                assert(q >= 0 && q < W && gap >= 1);
                A a{};
                auto *data = (B *)a.data();
                memcpy(data + q, b.data.data(), W - q);
                if (gap + q < W) {
                    for (int g = q + gap; g < W; g++)
                        data[g] ^= b.data[g - q - gap];
                }
                bool added = false;
                for (int q = 0; q < d && !added; q++) {
                    while (a[q]) {
                        auto &row = z[64 * q + countr_zero(a[q])];
                        if (row[q]) {
                            for (int l = q; l < d; l++)
                                a[l] ^= row[l];
                        } else {
                            row = a;
                            added = true;
                            break;
                        }
                    }
                }
                if (added) {
                    ++rank;
                    ++basis[j];
                }
                if (rank == 8 * W)
                    break;
            }
            hist[rank]++;
            full += rank;
            count++;
        }
        cout << "width " << W << " rows " << cell.size() << " tiles " << count << " rank "
             << full << " average " << double(full) / count << " words " << (full + 63) / 64
             << '\n';
        assert(accumulate(basis.begin(), basis.end(), 0) == full);
        ofstream f(dest + "." + to_string(W) + ".csv");
        assert(f);
        f << "start,charged,near\n";
        V weights(t.size());
        int left = 0, y = 0;
        for (int j = 0; j < int(t.size()); j++) {
            while (t[left] + W <= t[j])
                y -= basis[left++];
            y += basis[j];
            weights[j] = y;
            f << t[j] << ',' << basis[j] << ',' << y << '\n';
        }
        // On one advice class the mixed row has a potentially different
        // second term. It is out of the tile unless that class's maximum
        // shift is less than W above the shift under consideration.
        sort(weights.rbegin(), weights.rend());
        for (int b = 0; b <= int(bit_width(t.size() - 1)); b++) {
            int n = min<int>(1 << b, t.size());
            int keep = full - accumulate(weights.begin(), weights.begin() + n, 0);
            // The sum-set bound from just the leading bits still applies.
            int m = t.size() - n;
            cout << b << ' ' << m << ' ' << (b ? max(0, keep) : full) << ' '
                 << max(b ? keep : full, m ? int(p.size()) + m - 1 : 0) << '\n';
        }
        cout.flush();
    }
};
int main(int argc, char **argv) {
    assert(argc == 5);
    Stats s(argv[1], argv[2]);
    int width = stoi(argv[4]);
    if (!width || width == 1)
        s.price<1>(argv[3]);
    if (!width || width == 8)
        s.price<8>(argv[3]);
    if (!width || width == 16)
        s.price<16>(argv[3]);
    if (!width || width == 32)
        s.price<32>(argv[3]);
    if (width == 64)
        s.price<64>(argv[3]);
    if (width == 128)
        s.price<128>(argv[3]);
}

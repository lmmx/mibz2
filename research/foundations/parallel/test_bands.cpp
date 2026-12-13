#include "bands.hpp"
using namespace bands;
mt19937_64 rnd(3211219322);
long long tests = 0, cases = 0, input = 0, output = 0, exhaustive = 0, total = 0, returned = 0,
          runs = 0, records = 0;
Stats st;

struct Test {
    Tree t;
    vector<V> arrivals;
    V dst, pos;
    int h;
    Test(const V &x, int height, bool ragged) : dst(x.size()), pos(x.size()), h(height) {
        V root(x.size());
        iota(root.begin(), root.end(), 0);
        add(x, root, 0, ragged);
        assert(arrivals.size() == t.size());
        input += x.size();
        cases++;
        total += t.size();
    }
    int add(const V &x, const V &all, int level, bool ragged) {
        int id = t.size();
        arrivals.push_back(all);
        if (level == h || (ragged && level && rnd() % 7 == 0)) {
            t.emplace_back(level, all.size(), Bits{});
            int j = 0;
            for (int r : all) {
                dst[r] = id;
                pos[r] = j++;
            }
            return id;
        }
        V p[2];
        int j = 0;
        auto m = blank(all.size());
        for (int r : all) {
            int k = (x.at(r) >> (h - level - 1)) & 1;
            p[k].push_back(r);
            if (k)
                mark(m, j);
            j++;
        }
        t.emplace_back(level, all.size(), move(m));
        for (int k : {0, 1})
            if (!p[k].empty()) {
                int c = add(x, p[k], level + 1, ragged);
                t[id].child[k] = c;
            }
        return id;
    }
    void verify(const Maps &z, long long r, int f) {
        V to(dst.size()), at(dst.size());
        long long n = 0, pay = 0;
        for (int i = int(t.size()) - 1; i >= 0; --i) {
            if (!z.dst[i].empty()) {
                int e = 0;
                for (auto a : z.dst[i]) {
                    assert(a.to == i && a.t == e && a.len > 0);
                    e += a.len;
                }
                assert(e == t[i].n);
                for (int j = 0; j < e; j++) {
                    int x = arrivals[i][j];
                    to[x] = i;
                    at[x] = j;
                }
            }
        }
        // Independent per-drip reconstruction on the original split lists.
        // Avoid relying on in-place order of maps or on the packed rank directory.
        for (int i = 0; i < int(t.size()); i++) {
            if (!z.active(t[i])) {
                assert(z.src[i].empty());
                continue;
            }
            auto &v = arrivals[i];
            auto put_out = [&](int u, bool stop) {
                if (stop) {
                    int j = 0;
                    for (int x : arrivals[u]) {
                        to[x] = u;
                        at[x] = j++;
                    }
                }
            };
            Maps::walk(t, i, t[i].depth + z.b, put_out);
            int e = 0, last = -1;
            for (auto a : z.src[i]) {
                assert(a.from == i && a.s == e && a.len > 0 && a.to != last);
                last = a.to;
                auto &o = z.dst.at(a.to);
                auto it =
                    lower_bound(o.begin(), o.end(), a.t, [](auto x, int i) { return x.t < i; });
                assert(it != o.end() && *it == a);
                for (int j = 0; j < a.len; j++) {
                    int x = v.at(e++);
                    assert(a.to == to[x] && a.t + j == at[x] &&
                           arrivals.at(a.to).at(a.t + j) == x);
                    output++;
                }
                n++;
                pay += (f * a.len + 63) / 64;
            }
            assert(e == t[i].n);
        }
        assert(n == z.st.rec && n <= r);
        records += n;
        // Forward arbitrary independent payload and return a different payload.
        vector<Bits> msg(t.size());
        auto a = blank(f * t[0].n), b = blank(f * t[0].n);
        for (int i = 0; i < t[0].n; i++) {
            put(a, f * i, rnd() & low(f), f);
            put(b, f * i, rnd() & low(f), f);
        }
        msg[0] = a;
        assert(z.relay(t, msg, f, true) == pay);
        for (int i = 0; i < t[0].n; i++) {
            auto &u = msg.at(dst.at(i));
            assert(take(u, f * pos[i], f) == take(a, i * f, f));
            returned++;
        }
        for (int i = 0; i < int(t.size()); i++)
            msg[i] = t[i].leaf() ? blank(t[i].n * f) : Bits{};
        for (int i = 0; i < t[0].n; i++)
            put(msg[dst[i]], f * pos[i], take(b, i * f, f), f);
        assert(z.relay(t, msg, f, false) == pay && msg[0] == b);
        tests++;
    }
    void run(const V &heights, int f) {
        auto z = Maps::initial(t);
        long long r = z.st.rec;
        runs += r;
        verify(z, r, f);
        for (int d : heights) {
            z = z.fold(t, d);
            st.add(z.st);
            verify(z, r, f);
        }
    }
};
int main() {
    for (int h = 0; h <= 5; h++)
        for (int n = 1; n * max(h, 1) <= 13; n++)
            for (int u = 0; u < (1 << (h * n)); u++) {
                V x(n);
                for (int i = 0; i < n; i++)
                    x[i] = (u >> (i * h)) & low(h);
                Test(x, h, false).run({2, 4, 8}, 1 + rnd() % 64);
                exhaustive++;
            }
    for (int i = 0; i < 380; i++) {
        int h = 1 + rnd() % 30, n = 1 + rnd() % 700;
        V x(n);
        for (int j = 0; j < n; j++)
            x[j] = j && rnd() % 3 == 0 ? x[j - 1] : int(rnd() & low(h));
        Test(x, h, i % 2)
            .run(i % 3 == 0   ? V{3, 6, 30}
                 : i % 3 == 1 ? V{2, 10, 30}
                              : V{5, 15, 30},
                 1 + rnd() % 64);
    }
    for (int i = 0; i < 12; i++) {
        int h = 18, n = (1 << 16) + 197;
        V x(n);
        for (int j = 0; j < n; j++) {
            int k = rnd() & low(h);
            switch (i) {
            case 0:
                k = j & 1;
                break;
            case 1:
                k = (j & 1) ? low(h) : 0;
                break;
            case 2:
                k = j % 8;
                break;
            case 3:
                k = 0;
                break;
            case 4:
                k = (j / 65) & low(h);
                break;
            case 5:
                k = j && rnd() % 73 ? x[j - 1] : k;
                break;
            case 6:
                k = j;
                break;
            case 7:
                k = (j / 127) % 3;
                break;
            case 8:
                k = j % 79 ? 0 : k;
                break;
            case 9:
                k = j % 67 ? j % 11 : k;
                break;
            }
            x[j] = k;
        }
        Test(x, h, i == 11).run({2, 6, 18}, i % 2 ? 64 : 13);
    }
    assert(st.jobs > 0 && st.wraps > 0);
    cout << "trees " << cases << " exhaustive " << exhaustive << " maps " << tests
         << " vertices " << total << " visits " << input << " runs " << runs << " records "
         << records << " scalar " << output << " returned " << returned << "\n";
    cout << "new " << st.rec << " checkpoints " << st.jobs << " prefix_nodes " << st.calls
         << " bound " << st.bound << " wrapped " << st.wraps << " exits " << st.head << "\n";
    cout << "mask_chunks_up " << st.pulled << " down " << st.pushed << " live_segments "
         << st.translated << " fields " << st.asked << " field_chunks " << st.fields << "\n";
}

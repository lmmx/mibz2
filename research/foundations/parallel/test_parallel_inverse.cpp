#include "parallel_inverse.hpp"
#include "data.hpp"
using namespace integrated;
Info st;
mt19937_64 g(27121029233ULL);
using Y = vector<Byte>;

int verify(const Y &l, int k, const Bits &watch, int cap, int primary = -1) {
    int n = l.size(), b = max(1, int(bit_width(*max_element(l.begin(), l.end()))));
    auto a = solve(l, k, watch, cap, st);
    auto f = standard(l);
    V lap(n);
    for (int i = 0; i < n; i++)
        if (!lap[i]) {
            int v = i, t = 0;
            do {
                v = f[v];
                t++;
            } while (v != i);
            do {
                lap[v] = t;
                v = f[v];
            } while (v != i);
        }
    each(watch, [&](int j) {
        auto &got = a.at(j);
        int v = j, t = 0;
        do {
            assert(l[v] == got.letter(t, b));
            v = f[v];
            t++;
        } while (!bit(watch, v));
        assert(got.to == v && got.n == t && got.lap == lap[j]);
    });
    if (primary < 0)
        return 0;
    auto &p = a.at(primary);
    assert(p.to == primary && p.lap == n);
    Y text(n);
    for (int i = 0; i < n; i++)
        text[n - 1 - i] = p.letter(i, b);
    auto out = finish(text);
    assert(out == finish(oracle(l, primary)));
    if (!cout.write(reinterpret_cast<const char *>(out.data()), out.size()))
        throw runtime_error("write");
    return out.size();
}
void synthetic() {
    for (int d : {2, 3}) {
        int count = 1;
        for (int n = 1; n <= (d == 2 ? 6 : 4); n++) {
            count *= d;
            for (int j = 0; j < count; j++) {
                Y l(n);
                for (int i = 0, y = j; i < n; i++, y /= d)
                    l[i] = y % d;
                for (int z = 0; z < (1 << n); z++)
                    for (int k = 1; k <= 3; k++)
                        verify(l, k, Bits{U(z)}, (j + z + k) % 4);
            }
        }
    }
    auto random = [&](const Y &l, int k, int rate, int cap) {
        auto w = blank(l.size());
        for (int i = 0; i < int(l.size()); i++)
            if (int(g() % 1000) < rate)
                mark(w, i);
        verify(l, k, w, cap);
    };
    for (int j = 0; j < 1300; j++) {
        int b = 1 + g() % 8, n = j < 10 ? 6500 : 1 + g() % 400;
        Y l(n);
        for (auto &x : l)
            x = j % 3 && g() % 46 ? 0 : g() & low(b);
        random(l, 1 + g() % (32 / b), g() % 1001, j % 5);
    }
    for (int d : {1, 2, 3, 7, 11, 15, 29}) {
        int n = 24000 / d * d;
        Y l(n);
        fill(l.begin(), l.begin() + n / d, 1);
        random(l, 32, 1000, 0);
        for (int i = 0; i < 37; i++)
            l[g() % n] ^= 1;
        for (int k : {4, 13, 32})
            random(l, k, g() % 1001, 1);
    }
    for (int i : {1, 7, 1024}) {
        Y l(900000);
        fill(l.begin(), l.begin() + i, 1);
        random(l, 7, 261, 0);
        rotate(l.begin(), l.begin() + i, l.end());
        random(l, 7, 3, 4);
    }
}
int main(int argc, char **argv) {
    ostream &s = argc > 1 ? cerr : cout;
    long long bytes = 0;
    if (argc > 1) {
        int n = stoi(argv[1]);
        Block b;
        while (b.id + 1 < n && b.read(cin)) {
            auto w = blank(b.n);
            mark(w, b.p);
            bytes += verify(b.last(), 4, w, 0, b.p);
        }
    } else
        synthetic();
    assert(st.asked == st.stops + st.openq + st.closedq);
    assert(st.tape == st.start + st.stops && st.ordinary + st.periodic == st.rows);
    assert(st.joins <= st.words + st.pieces && st.listed <= 6 * st.pieces);
    s << "columns " << st.cases << " positions " << st.rows << " runs " << st.runs << " asks "
      << st.asked << " spelling " << st.delivered << " output " << bytes << "\n";
    s << "contexts " << st.ctx << " roots " << st.roots << " start " << st.start << " ordinary "
      << st.ordinary << " expanded " << st.tape << " vertices " << st.vertices
      << " binary_runs " << st.initial << " stops " << st.stops << " height " << st.maxdepth
      << "\n";
    s << "slices " << st.slices << " slice_words " << st.copywords << " maps " << st.fold.rec
      << " visits " << st.fold.asked << " field_chunks " << st.fold.fields << " paid "
      << st.fold.jobs << " propagated " << st.fold.calls << " wrapped " << st.fold.wraps
      << " endpoints " << st.switches << "\n";
    s << "rings " << st.loops << " periodic " << st.periodic << " silent " << st.silent
      << " deaths " << st.deaths << " closed_questions " << st.closedq << " open_questions "
      << st.openq << " tail " << st.tail.leaves << " tail_asks " << st.tail.seen << "\n";
    s << "pieces " << st.pieces << " listed " << st.listed << " rounds " << st.maxstage
      << " words " << st.words << " fragments " << st.joins << "\n";
}

#include "phase_islands.hpp"
#include "onefork.hpp"
using namespace phase;
struct Measure {
    I words = 0, digits = 0, marks = 0, single = 0, seen = 0, floor = 0, clipped = 0,
      ongoing = 0, heavy = 0, amount = 0, ordinary = 0, withmove = 0;
};
Measure total[4];
I blocks = 0, runs = 0, items = 0, nonend = 0, segments = 0, stops = 0;
onefork::Stats st;
struct Unit {
    int group;
    onefork::Decoder code;
    Unit(const Table &t)
        : group(islands::active(t) ? 1
                : (t.codes[0] == 0 && t.codes[1] == 1 && t.lengths[0] == 2 && t.lengths[1] == 2)
                    ? 2
                    : 3),
          code(t.codes[0], t.lengths[0], t.codes[1], t.lengths[1]) {}
    // Cheap classification of the first word. No Huffman lookup on the digit case.
    static bool hit(const Table &t, const Input &data, int p) {
        return data.peek(p, t.lengths[0]) == U(t.codes[0]) ||
               data.peek(p, t.lengths[1]) == U(t.codes[1]);
    }
    pair<U, U> digits(const Table &t, U x) {
        auto r = code.packed(x, 56, 0, &st);
        auto y = pair{r.a, r.b};
        if (group == 1) {
            auto z = onefork::second_short(x, 56, t.lengths[0] == 2);
            assert(z == y);
            return z;
        }
        if (group == 2) {
            auto z = onefork::both_two(x, 56);
            assert(z == y);
            return z;
        }
        return y;
    }
};
void parse(const Header &h, const Block &b) {
    vector<optional<Unit>> u(h.t.size());
    for (int t : h.sel)
        if (!u[t])
            u[t].emplace(h.t[t]);
    int i = 0, p = h.start, inc = 1, w = 0, output = 0, rows = 0;
    auto front = h.seq;
    auto emit = [&]() {
        if (!w)
            return;
        auto r = b.runs.at(output++);
        assert(r.a == front[0] && r.w == w);
        rows += w;
    };
    bool finished = false;
    int carry = 0;
    while (!finished) {
        int t = h.sel.at(i / 50), j = i / 50 + 1;
        while (j < int(h.sel.size()) && h.sel[j] == t)
            ++j;
        int stop = j * 50;
        auto &z = *u[t];
        auto &a = h.t[t];
        auto &s = total[z.group];
        segments++;
        bool after = false;
        while (i < stop) {
            assert(p == h.position.at(i));
            s.seen++;
            if (Unit::hit(a, h.data, p)) {
                auto [A, B] = z.digits(a, islands::slice(h.data, p));
                U v = A | B;
                assert(v);
                int k = min(stop - i, popcount(v));
                assert(k > 0 && k <= 19);
                U value = onefork::gather(B, v) & onefork::low(k);
                int amount = int(inc * ((1 << k) - 1 + value));
                s.ongoing += inc > 1;
                s.withmove += carry;
                s.clipped += k < popcount(v);
                s.heavy += amount;
                s.amount += amount;
                s.words += k;
                s.digits += k;
                s.marks++;
                s.single += k == 1;
                s.floor += k - 1;
                inc <<= k;
                w += amount;
                assert(w <= h.limit());
                if (k < popcount(v)) {
                    // select the kth terminator
                    for (int j = 1; j < k; j++)
                        v &= v - 1;
                    v &= -v;
                }
                p += bit_width(v);
                for (int j = 0; j < k; j++)
                    assert(((value >> j) & 1) == h.symbol.at(i + j));
                assert(h.work[i + k] - h.work[i] == amount);
                i += k;
                after = true;
                carry = 0;
            } else {
                int q = a.load(h.data, p);
                int x = code(q);
                assert(x >= 2 && x == h.symbol.at(i));
                emit();
                p += len(q);
                i++;
                s.words++;
                s.ordinary++;
                s.amount += x != h.eob;
                if (x == h.eob) {
                    finished = true;
                    break;
                }
                if (after)
                    stops++;
                after = false;
                carry = 1;
                rotate(front.begin(), front.begin() + x - 1, front.begin() + x);
                inc = w = 1;
            }
        }
        carry = 0;
    }
    assert(i == h.size() && p == h.end && output == int(b.runs.size()) && rows == b.n);
    blocks++;
    runs += output;
    items += i;
    nonend += rows;
}
int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    visit(argv[1], cin, parse);
    cout << "blocks " << blocks << " symbols " << items << " runs " << runs << " L " << nonend
         << " stretches " << segments << " ordinary_after " << stops << "\n";
    cout << "class symbols digits lookups marks single clipped carried with_move steps saved "
            "digit_rows rows\n";
    for (int j : {1, 2, 3}) {
        auto m = total[j];
        assert(m.ordinary + m.digits == m.words && m.ordinary + m.marks == m.seen &&
               m.floor == m.words - m.seen);
        cout << j << " " << m.words << " " << m.digits << " " << m.ordinary << " " << m.marks
             << " " << m.single << " " << m.clipped << " " << m.ongoing << " " << m.withmove
             << " " << m.seen << " " << m.floor << " " << m.heavy << " " << m.amount << "\n";
    }
    cout << "calls " << st.calls << " window_steps " << st.window << " potential " << st.amb
         << " active " << st.live << " carries " << st.carries << " cycle_phases " << st.tries
         << "\n";
}

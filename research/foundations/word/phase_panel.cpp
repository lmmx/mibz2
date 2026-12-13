#include "phase_islands.hpp"
using namespace islands;
// For each group of 50 or more equal table choices (truncated as required)
// the intervention receives the start bit and number of required ordinary
// or digit tokens. No guarantee on this information before the group.
constexpr int horizon = 5000;
constexpr array<int, 5> fuzz{0, 8, 25, 50, 100};
struct Sample {
    bool exact = false, witnessed = false, plain = false, old = false, strong = false,
         robust[fuzz.size()] = {};
    I starts = 0, active = 0, homogeneous = 0, calls = 0;
};
bool range_hit(const Guard &z, int l, int r) {
    if (r > z.z.x)
        return false;
    int hi = z.z.x - l, lo = z.z.x - r;
    if (z.open && hi > z.tested)
        return false;
    return !(z.exception & mask(min(64, hi)) & ~mask(clamp(lo - 1, 0, 64)));
}
// Exact maximum number of disjoint words with gaps allowed.
int packing(const Input &d, int l, int r, int width) {
    int k = 0, o = 0;
    for (; l < r; l++) {
        if (!d.peek(l, 1)) {
            k++;
            o = 0;
        } else if (++o == width) {
            k++;
            o = 0;
        }
    }
    return k;
}
struct Panel {
    int radius, samples;
    U seed = 20261204;
    int rnd(int n) {
        seed = seed * 6364136223846793005ULL + 1442695040888963407ULL;
        return int((seed >> 33) % n);
    }
    I starts = 0, wrong = 0, stopped = 0, low = 0, twenty = 0, heavy = 0, raw = 0, price0 = 0,
      packed = 0, complete = 0;
    I all_segments = 0, active_segments = 0, active_bad = 0, probes = 0,
      uniform[fuzz.size()] = {};
    Panel(int d, int n) : radius(d), samples(n) {}
    void probe(const Test &x, int t, int a, int b, int u, bool breach, Sample &s) {
        auto &h = x.h;
        int w = h.t[t].width;
        auto &v = x.index[t];
        auto it =
            lower_bound(v.begin(), v.end(), a, [](const Guard &g, int l) { return g.z.x < l; });
        for (; it != v.end() && it->z.x <= a + w * (u - 20) + 1; it++) {
            int p = it->z.x;
            s.calls++;
            if (!it->hit(a))
                continue;
            assert(range_hit(*it, a, a));
            // The actual ending bit is only used in this control and the assertions.
            if (it->z.y < b) {
                assert(breach);
                s.witnessed = true;
            }
            if (p - a + 20 <= u)
                s.plain = true;
            if (price(h.data, a, p, w) + 20 <= u)
                s.old = true;
            if (packing(h.data, a, p, w) + 20 > u)
                break; // monotone in p
            assert(it->z.y < b && breach);
            s.strong = true;
            for (int j = 0; j < int(fuzz.size()); j++)
                if (!s.robust[j]) {
                    int l = max(h.start, a - fuzz[j]), r = min(h.end - 1, a + fuzz[j]);
                    if (r > p)
                        break;
                    if (range_hit(*it, l, r) && packing(h.data, l, p, w) + 20 <= u)
                        s.robust[j] = true;
                }
            if (s.robust[size(fuzz) - 1])
                break;
        }
    }
    void trial(const Header &h, const Test &x, int base, int shift) {
        wrong++;
        int i = base + shift, a = h.position[base], last = i + horizon;
        int digits = 0, need = 0, most = 0;
        if (i < 0 || last > 50 * int(h.sel.size())) {
            stopped++;
            return;
        }
        Sample s;
        while (i < last) {
            int t = h.sel[i / 50];
            int j = min(last, (i / 50 + 1) * 50);
            while (j < last && h.sel[j / 50] == t)
                j = min(last, j + 50);
            int b = a, chain = 0;
            bool breach = false;
            for (int q = i; q < j; q++) {
                int u = h.t[t].load(h.data, b), v = code(u);
                b += len(u);
                if (b >= h.end || v == h.eob) {
                    stopped++;
                    return;
                }
                if (v >= 2) {
                    digits = chain = 0;
                    need++;
                } else {
                    need = min(2000000, need + ((1 + v) << min(20, digits)));
                    most = max(most, ++digits);
                    if (++chain == 20)
                        breach = true;
                }
            }
            s.starts++;
            if (active(h.t[t])) {
                s.active++;
                s.homogeneous += breach;
                s.exact |= breach;
                if (j - i >= 20)
                    probe(x, t, a, b, j - i, breach, s);
            }
            a = b;
            i = j;
        }
        assert(!s.exact || most >= 20);
        assert(!s.witnessed || s.exact);
        assert(!s.plain || s.old);
        assert(!s.old || s.strong);
        assert(!s.strong || s.witnessed);
        assert(s.robust[0] == s.strong);
        assert(most < 20 || need > h.limit());
        low += need > h.limit();
        twenty += most >= 20;
        heavy += s.exact;
        complete += s.witnessed;
        raw += s.plain;
        price0 += s.old;
        packed += s.strong;
        for (int j = 0; j < int(size(fuzz)); j++) {
            if (j)
                assert(s.robust[j] <= s.robust[j - 1]);
            uniform[j] += s.robust[j];
        }
        all_segments += s.starts;
        active_segments += s.active;
        active_bad += s.homogeneous;
        probes += s.calls;
    }
    void observe(const Header &h, const Test &x) {
        for (int j = 0; j < samples; j++) {
            int i = rnd(h.size() - 1);
            if (i + horizon >= h.size())
                continue;
            starts++;
            for (int d = -radius; d <= radius; d++)
                if (d)
                    trial(h, x, i, d);
        }
    }
    void output() const {
        cout << "radius " << radius << " starts " << starts << " wrong " << wrong << " stopped "
             << stopped << " excess " << low << " twenty " << twenty << '\n';
        cout << "heavy " << heavy << " witnessed " << complete << " plain " << raw
             << " weighted " << price0 << " packed " << packed << '\n';
        cout << "segments " << all_segments << " active " << active_segments << " active_bad "
             << active_bad << " probes " << probes << '\n';
        for (int i = 0; i < int(fuzz.size()); i++)
            cout << "tolerance " << fuzz[i] << " excluded " << uniform[i] << '\n';
    }
};
int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    Panel narrow(25, 32), wide(400, 8);
    Stats st;
    visit(argv[1], cin, [&](const Header &h) {
        if (h.index % 4 || h.size() <= 200)
            return;
        Test x(h, st);
        narrow.observe(h, x);
        wide.observe(h, x);
    });
    narrow.output();
    wide.output();
    assert(narrow.wrong == 67600 && narrow.stopped == 887 && narrow.low == 12496 &&
           narrow.twenty == 11592);
    assert(wide.wrong == 276000 && wide.stopped == 11361 && wide.low == 112689 &&
           wide.twenty == 104508);
}

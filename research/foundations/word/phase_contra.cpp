#include "phase.hpp"
using namespace phase;
struct Summary {
    I starts = 0, hyp = 0, stop = 0, eob = 0, end = 0, slots = 0, raw = 0, single = 0,
      twenty = 0, extra = 0, trueprefix = 0, same = 0, merge = 0, cross = 0, craw = 0, live = 0,
      min = 0, strict = 0, plus = 0, minus = 0, spared = 0;
};
constexpr array<int, 9> checkpoint{10, 25, 50, 100, 200, 500, 1000, 2000, 5000};
struct Panel {
    int limit, starts;
    array<Summary, checkpoint.size()> result;
    U seed = 20261204;
    I oldsteps = 0, oldaligned = 0, oldkilled = 0, sample = 0, rawbefore = 0;
    Panel(int d, int n) : limit(d), starts(n) {}
    int rnd(int n) {
        seed = seed * 6364136223846793005ULL + 1442695040888963407ULL;
        return int((seed >> 33) % n);
    }
    void examine(const Header &h) {
        int n = h.size();
        if (h.index % 4 || n <= 200)
            return;
        assert(h.limit() == 900000);
        int maxlen = 0;
        for (int x : h.sel)
            maxlen = max(maxlen, h.t[x].width);
        for (int j = 0; j < starts; j++) {
            sample++;
            int i = rnd(n - 1), duration = min(5000, n - i);
            array<int, checkpoint.size()> left{};
            for (int delta = -limit; delta <= limit; delta++) {
                int start = i + delta, p = h.position[i], cur = start;
                int low = 0, streak = 0, amount = 0, top = 0;
                bool same = true, reached = false, beyond = false, ended = false,
                     missing = start < 0;
                int stop = 0, fail = 0, ci = 0;
                for (int t = 1; t <= duration; t++, cur++) {
                    if (!missing && cur >= 50 * int(h.sel.size())) {
                        missing = true;
                        if (!stop)
                            stop = t;
                    }
                    if (!ended && !missing) {
                        int table = h.sel[cur / 50];
                        auto &tab = h.t[table];
                        int q = p < h.data.n ? tab.load(h.data, p) : tab.lut[0];
                        int x = code(q), prior = p;
                        assert(len(q) > 0);
                        p += len(q);
                        if (delta) {
                            oldsteps++;
                            oldaligned +=
                                prior == h.position[i + t - 1] && x == h.symbol[i + t - 1];
                            oldkilled += x == h.eob && t < duration;
                        }
                        if (p > h.end || (x != h.eob && p >= h.end)) {
                            beyond = true;
                            if (!stop)
                                stop = t;
                        }
                        if (x == h.eob) {
                            ended = true;
                            if (!stop)
                                stop = t;
                        } else if (!beyond) {
                            if (x < 2) {
                                int cost = (x + 1) << (min(20, streak++));
                                top = max(top, amount = min(2000000, amount + cost));
                                low = min(2000000, low + cost);
                            } else {
                                streak = amount = 0;
                                low++;
                            }
                            if (!fail && low > h.limit())
                                fail = t;
                            if (cur + 1 < n && h.position[cur + 1] == p)
                                reached = true;
                            same &= p == h.position[i + t] && x == h.symbol[i + t - 1];
                        }
                    }
                    if (t == checkpoint[ci]) {
                        auto &z = result[ci];
                        if (!delta) {
                            assert(p == h.position[i + t] && same && low + h.work[i] <= h.n &&
                                   !missing && !beyond && !fail);
                            if (t < n - i)
                                z.starts++;
                        } else if (t < n - i) {
                            z.hyp++;
                            if (start < 0 || missing || ended || beyond) {
                                z.stop++;
                                if (missing)
                                    z.slots++;
                                else if (beyond)
                                    z.end++;
                                else
                                    z.eob++;
                            } else {
                                z.raw += low > h.limit();
                                z.single += top > h.limit();
                                z.twenty += top >= 1048575; // 19 digits never exceed 2^20-2.
                                int lower =
                                    start + low + max(0, (h.end - p + maxlen - 1) / maxlen - 1);
                                z.extra += lower > h.limit();
                                z.trueprefix += low + h.work[i] > h.limit();
                                z.same += same;
                                z.merge += reached;
                                z.cross += p != h.position[i + t];
                                z.craw += (p != h.position[i + t]) && (low > h.limit());
                                if (low <= h.limit()) {
                                    z.live++;
                                    left[ci]++;
                                    z.plus += delta > 0;
                                    z.minus += delta < 0;
                                    z.spared += (lower <= h.limit());
                                }
                            }
                        }
                        ci++;
                    }
                }
                if (delta && fail && (!stop || fail < stop))
                    rawbefore++;
            }
            for (int j = 0; j < int(checkpoint.size()); j++)
                if (checkpoint[j] < n - i) {
                    auto &z = result[j];
                    z.strict += !left[j];
                    z.min = z.starts == 1 ? left[j] : min<I>(z.min, left[j]);
                }
        }
    }
    void print() {
        cerr << "radius " << limit << " sample " << sample << " steps " << oldsteps << " EOB "
             << oldkilled << " aligned " << oldaligned << " overflow_before_others "
             << rawbefore << "\n";
        for (int j = 0; j < int(checkpoint.size()); j++) {
            auto &z = result[j];
            assert(z.stop + z.raw + z.live == z.hyp && z.single <= z.raw &&
                   z.live == z.plus + z.minus && z.raw <= z.extra);
            cout << limit << ',' << checkpoint[j] << ',' << z.starts << ',' << z.hyp << ','
                 << z.slots << ',' << z.eob << ',' << z.end << ',' << z.raw << ',' << z.single
                 << ',' << z.twenty << ',' << z.extra << ',' << z.trueprefix << ',' << z.same
                 << ',' << z.merge << ',' << z.cross << ',' << z.craw << ',' << z.live << ','
                 << z.minus << ',' << z.plus << ',' << z.spared << ',' << z.min << ','
                 << z.strict << '\n';
        }
    }
};
int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    Panel narrow(25, 32), wide(400, 8);
    cout << "radius,horizon,starts,hyp,slot_stop,eob_stop,bits_stop,new_excess,one_word,twenty,"
            "with_minimum,with_true_prefix,identical,locked,different_end,excess_diff,live,"
            "negative,positive,still_possible,min,unique\n";
    visit(argv[1], cin, [&](const Header &h) {
        narrow.examine(h);
        wide.examine(h);
    });
    narrow.print();
    wide.print();
    assert(narrow.oldsteps == 342467013 && narrow.oldaligned == 26503265 &&
           narrow.oldkilled == 1948);
    assert(wide.oldsteps == 1364423502 && wide.oldaligned == 44473787 &&
           wide.oldkilled == 14837);
}

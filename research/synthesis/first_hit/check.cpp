#include "letter.hpp"
using namespace arrive;
static Book clockbook[6];
static Alphabet letter[6];
static U receipts[900500];
static Byte out[900500];
struct Metrics {
    I blocks{}, syms{}, groups{}, tiles{}, live{}, fronts{}, late{}, back{}, exits{}, longs{},
      nop{}, empty{}, overlap{}, joins{}, trailing{}, min_alpha=300, max_alpha=0;
    I count[8]{}, bits[8]{}, stretch[21]{}, from[21]{};
    void assess(const Header &h, const Seen &z) {
        blocks++;
        syms += z.words;
        int carry = 0;
        for (U *p = receipts; p != z.finish; ++p) {
            groups++;
            int top = *p >> 56;
            U m = *p & low56;
            int hi = !top ? 56 : m ? 64 - __builtin_clzll(m) : 0;
            tiles += (hi + 6) / 7;
            exits += top >> 6;
            longs += (top & 63) != 0;
            int off = 0;
            for (; off < hi; off += 7, m >>= 7) {
                P x = m & 127;
                int w = min(7, hi-off);
                int k = __builtin_popcount(x);
                count[k]++;
                if (!x) {empty++;carry += w;continue;}
                live++;
                int d = __builtin_ctz(x) + 1;
                bits[d]++;
                stretch[carry + d]++;
                from[carry]++;
                back += carry > 0;
                overlap += carry >= 7;
                fronts++;
                late += k - 1;
                trailing += w - d;
                carry = w - (32 - __builtin_clz(x));
            }
            if (top) carry = 0;
        }
        min_alpha = min<I>(min_alpha,h.eob+1);
        max_alpha = max<I>(max_alpha,h.eob+1);
    }
    void report() const {
        cout << "blocks " << blocks << " alpha " << min_alpha << " to " << max_alpha
             << " symbols " << syms << " groups " << groups << " tiles " << tiles
             << " occupied " << live << " empty " << empty << " incoming " << back
             << " from_older " << overlap << " first " << fronts << " later " << late
             << " residual_bits " << trailing << " changes " << exits << " exceptional " << longs << '\n';
        cout << "symbols_per_tile";
        for (auto x: count) cout << ' ' << x;
        cout << "\nfirst_end";
        for (auto x: bits) cout << ' ' << x;
        cout << "\nfirst_length";
        for (auto x: stretch) cout << ' ' << x;
        cout << "\npending_length";
        for (auto x: from) cout << ' ' << x;
        cout << '\n';
        assert(fronts+late+longs == syms);
    }
};
static Metrics metrics;
template<char what>
void check(const Header &h, const vector<Stretch> &runs, const Seen &z) {
    std::fill_n(out, z.words+12, 0xed);
    auto *finish = recover<what>(h.data.v.data(), h.start, letter, runs.data(), receipts, z.finish, out);
    if (finish != out+z.words) {
        cerr << what << " block " << h.index << " got " << finish-out << " want " << z.words << endl;
        abort();
    }
    for (int i = 0; i < z.words; i++) if (h.symbol[i] != out[i]) {
        cerr << what << " block " << h.index << " symbol " << i << " at " << h.position[i]
             << " book " << int(h.sel[i/50]) << " got " << int(out[i]) << " want " << h.symbol[i] << endl;
        abort();
    }
    for (int i = z.words+9; i < z.words+12; i++) assert(out[i] == 0xed);
}
int main(int argc, char **argv) {
    if (argc != 2) return 2;
    visit(argv[1], cin, [&](const Header &h){
        for (int i = 0; i < (int)h.t.size(); i++) if (!h.t[i].lut.empty()) {
            V l = h.t[i].lengths;
            clockbook[i].build(l);
            Y lens(l.begin(), l.end());
            letter[i].build(lens.data(), l.size(), true);
        }
        auto r = coalesce(h);
        auto z = read_tiles(h.data.v.data(), h.start, clockbook, r.data(), r.size(), receipts);
        assert(z.words == h.size() && z.at == h.end);
        check<'D'>(h, r, z);
        check<'H'>(h, r, z);
        check<'B'>(h, r, z);
        metrics.assess(h, z);
    });
    metrics.report();
}

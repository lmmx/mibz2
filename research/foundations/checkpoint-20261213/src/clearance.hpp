#pragma once
#include "model.hpp"
#include <limits>
#include <tuple>
namespace settlement {
// Section 189. One final cell = one half-line of eight 32-bit slots.
// Visits are in chronological order, all powered positions already bound.
struct DemandCell {
    u lineHalf, required, admit;
    u extra = 0;
    bool first = false, ordered = false;
};
struct Cost {
    u lead = 0, place = 0, steps = 0, updates = 0, passes = 0, bisections = 0;
    V<u> profile;
};
struct Reach {
    u offset = 0, length = 0;
    u threshold[16]{};
};
struct Instance {
    u m, F, halves;
    V<DemandCell> fields;
    V<Reach> reaches;
    const V<u> &available;
    Instance(u m, u F, u halves, const V<u> &a)
        : m(m), F(F), halves(halves), fields(m), available(a) {
        assert(a.size() == m);
    }
};
struct Solver {
    const Instance &a;
    bool respect;
    u m, F, h, low = 0, passes = 0, bisect = 0;
    V<u> last, prices, scalar;
    Solver(const Instance &z, bool proper)
        : a(z), respect(proper), m(a.m), F(a.F), h(m), last(a.halves), prices(m),
          scalar(a.reaches.empty() ? 0 : a.halves * 8) {}
    // Price W_i with all currently reachable fields in each written cell.
    template <bool minimal = false> inline void charge(const V<u> &r, u n) {
        // Required first writes always precede other references to this half.
        u w = 0;
        for (u i = 0; i < n; i++) {
            auto f = a.fields[i];
            u x = f.lineHalf;
            if (f.first) {
                w += 2;
                last[x] = last[x ^ 1] = minimal ? f.admit : r[i];
                if (respect && f.ordered && !a.reaches.empty())
                    std::fill_n(scalar.data() + 16 * (x / 2), 16, last[x]);
            } else if (respect && f.ordered) {
                if (a.reaches.empty())
                    w += f.extra;
                else {
                    auto &span = a.reaches[f.extra];
                    for (u j = 0; j < span.length; j++) {
                        auto &installed = scalar[span.offset + j];
                        if (installed < span.threshold[j]) {
                            w++;
                            installed = minimal ? f.admit : r[i];
                        }
                    }
                }
            } else if (last[x] < f.required) {
                w++;
                last[x] = minimal ? f.admit : r[i];
            }
            prices[i] = w;
        }
    }
    Cost base() {
        Cost z;
        charge<true>(z.profile, m);
        u distinct = 0;
        for (u i = 0; i < m; i++) {
            auto f = a.fields[i];
            distinct += f.first;
            u both = prices[i] + 2 * f.admit;
            if (both > a.available[i] + z.lead) {
                z.lead = both - a.available[i];
                z.place = i;
            }
            if (2 * (distinct + f.admit) > a.available[i] + low)
                low = 2 * (distinct + f.admit) - a.available[i];
        }
        assert(distinct == F && a.fields.back().admit == F);
        z.updates = prices.back() - 2 * F;
        // All later profile coordinates will equal F throughout descent.
        h = 0;
        for (u i = 0; i < m; i++)
            if (prices[i] + 2 * F > a.available[i] + low)
                h = i + 1;
        z.steps = h;
        return z;
    }
    bool test(u lead, V<u> &r) {
        bisect++;
        r.assign(h, F);
        for (;;) {
            passes++;
            charge(r, h);
            u cap = F;
            bool gone = false;
            for (u j = h; j--;) {
                u supply = lead + a.available[j];
                if (supply < prices[j] + 2 * a.fields[j].admit)
                    return false;
                cap = std::min(cap, (supply - prices[j]) / 2);
                // A higher requirement in the past cannot occur.
                assert(cap >= a.fields[j].admit && cap <= r[j]);
                gone |= r[j] != cap;
                r[j] = cap;
            }
            if (!gone)
                return true;
        }
    }
    Cost solve(u upper) {
        Cost z;
        V<u> r;
        u lo = low, hi = upper;
        while (lo < hi) {
            u mid = lo + (hi - lo) / 2;
            if (test(mid, r))
                hi = mid;
            else
                lo = mid + 1;
        }
        bool ok = test(lo, z.profile);
        assert(ok);
        if (lo > low)
            assert(!test(lo - 1, r));
        z.profile.resize(m, F);
        charge(z.profile, m);
        for (u i = 0; i < m; i++) {
            auto value = prices[i] + 2 * z.profile[i];
            if (value > a.available[i] + z.lead) {
                z.lead = value - a.available[i];
                z.place = i;
            }
        }
        assert(z.lead == lo);
        z.updates = prices.back() - 2 * F;
        z.steps = h;
        z.passes = passes;
        z.bisections = bisect;
        return z;
    }
};
} // namespace settlement

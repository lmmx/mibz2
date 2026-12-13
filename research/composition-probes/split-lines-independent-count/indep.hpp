#pragma once
// Independent observer for #3156's line-visit identity. Written from the
// definitions in Lap::trace (payload.hpp at 5eb1f214), not from tiles.hpp or
// carry.hpp. It uses neither Starts, the tag field nor its emission count.
//
// Per alternative (old lap l, new lap q of the same block):
//   emission of position x = decoded bytes produced at its step, i.e. the
//   difference between before[] at x and at the position whose step follows
//   (decoded.size() after the last step); derived separately in l and q.
//   Walk positions in new step order. Each non-empty emission maps old bytes
//   [l.before[x], +e) to new bytes [q.before[x], +e). Pieces are the maximal
//   runs consecutive in new order and contiguous in old coordinates.
// Checks: equal emission per position in both laps, contiguous new cursor,
// equal bytes, every old byte used exactly once, reconstruction equals new.
// Counts: lines = ceil(n/64); visits counted directly as the number of
// distinct pieces present in each old line, summed; unaligned cuts are
// old positions p in (0,n) where the owning piece changes and p%64 != 0.
// Peak: walk pieces in new order, each visiting its old lines in order; a
// line is held after a visit while visits to it remain; take the maximum.
// Coalesced: visits where the immediately preceding line visit was another
// line (a sensitivity count, no claim of a schedule).
#include <algorithm>
#include <cstring>
#include <fstream>
namespace indep {
constexpr u B = 64;
inline V<u> order(const Lap& l) {
    V<u> o(l.when.size());
    for (u x = 0; x < l.when.size(); x++) o[l.when[x]] = x;
    return o;
}
inline V<u> emission(const Lap& l, const V<u>& o) {
    V<u> e(o.size());
    for (u i = 0; i < o.size(); i++) {
        u next = i + 1 < o.size() ? l.before[o[i + 1]] : u(l.decoded.size());
        assert(next >= l.before[o[i]]);
        e[o[i]] = next - l.before[o[i]];
    }
    return e;
}
struct Piece { u d, s, n; };
inline void observe(u block, u group, const Lap& l, const Lap& q, u bad) {
    static std::ofstream f("independent.tsv");
    assert(f);
    const u n = l.decoded.size(), N = l.when.size();
    assert(q.decoded.size() == n && q.when.size() == N);
    auto ol = order(l), oq = order(q);
    auto el = emission(l, ol), eq = emission(q, oq);
    assert(el == eq);
    V<Piece> pieces;
    V<unsigned char> used(n, 0);
    u cursor = 0;
    for (u i = 0; i < N; i++) {
        u x = oq[i], m = eq[x];
        if (!m) continue;
        u d = q.before[x], s = l.before[x];
        assert(d == cursor && s + m <= n && d + m <= n);
        assert(!std::memcmp(q.decoded.data() + d, l.decoded.data() + s, m));
        for (u k = 0; k < m; k++) { assert(!used[s + k]); used[s + k] = 1; }
        cursor += m;
        if (!pieces.empty() && pieces.back().s + pieces.back().n == s) pieces.back().n += m;
        else pieces.push_back({d, s, m});
    }
    assert(cursor == n);
    assert(std::all_of(used.begin(), used.end(), [](unsigned char c) { return c == 1; }));
    // Reconstruct the new output from old bytes and pieces.
    Bytes out(n);
    for (auto& p : pieces) std::memcpy(out.data() + p.d, l.decoded.data() + p.s, p.n);
    assert(out == q.decoded);
    // Owner of each old byte.
    V<u> owner(n);
    for (u j = 0; j < pieces.size(); j++)
        for (u k = 0; k < pieces[j].n; k++) owner[pieces[j].s + k] = j;
    const u lines = (n + B - 1) / B;
    V<u> perline(lines, 0);
    unsigned long long visits = 0;
    V<u> ids;
    for (u L = 0; L < lines; L++) {
        ids.assign(owner.begin() + L * B, owner.begin() + std::min(n, L * B + B));
        std::sort(ids.begin(), ids.end());
        perline[L] = std::unique(ids.begin(), ids.end()) - ids.begin();
        visits += perline[L];
    }
    u unaligned = 0, aligned = 0;
    for (u p = 1; p < n; p++)
        if (owner[p] != owner[p - 1]) (p % B ? unaligned : aligned)++;
    // Walk in new order.
    V<u> left = perline;
    u held = 0, peak = 0, last = ~0u;
    unsigned long long walked = 0, coalesced = 0;
    for (auto& p : pieces) {
        for (u L = p.s / B; L <= (p.s + p.n - 1) / B; L++) {
            walked++;
            if (L != last) coalesced++;
            last = L;
            assert(left[L] > 0);
            bool first = left[L] == perline[L];
            if (first && perline[L] > 1) held++;   // newly retained
            if (!first && left[L] == 1) held--;    // final visit releases
            if (first && perline[L] == 1) {}       // read once, never held
            left[L]--;
            peak = std::max(peak, held);
        }
    }
    assert(walked == visits && held == 0);
    assert(std::all_of(left.begin(), left.end(), [](u c) { return c == 0; }));
    f << block << '\t' << group << '\t' << n << '\t' << lines << '\t' << pieces.size() << '\t'
      << visits << '\t' << unaligned << '\t' << aligned << '\t' << peak << '\t' << coalesced
      << '\t' << bad << '\t' << (visits == lines + unaligned) << '\n';
    f.flush();
    assert(f);
}
}  // namespace indep

// Exact Online Causal Horizon Check & Constructive Primitive-BWT Obstruction Witness
// Investigation: grothendieckian-synthesis--evolving-inverse-run-formation
//
// Part 1 (Constructive Obstruction):
//   For every alphabet size sigma >= 2 and prefix length parameter m, builds an
//   explicit pair of valid primitive (single-cycle) BWTs (L1, L2) sharing:
//     - identical active alphabet Sigma = {0, 1, ..., sigma-1} (in_use bitmap)
//     - identical orig_ptr p
//     - identical prefix L1[0..t) == L2[0..t) of length t = n - 2 (or n - O(1))
//   such that C1[a] != C2[a] for EVERY a > a0 (= 0).
//   Verifies:
//     - both L1, L2 have single-cycle LF (valid primitive BWTs)
//     - EVERY slot x < t with L[x] > 0 has LF1(x) != LF2(x)
//     - Round-0 two-stack F/B contact directions flip across the completions
//     - solitary-side reducibility flips across the completions
//
// Part 2 (Online a0-Closure & Exact Certifiable Output on Pinned Blocks):
//   Reads trusted entropy stream (from connection-halving/entropy.rs), knows ONLY
//   (orig_ptr p, in_use alphabet Sigma) before EOB, streams MTF/RLE2 left-to-right,
//   computes the exact a0-closure (all outgoing LF contacts from a0, a0->a0 chains,
//   first-exits into non-a0 runs, and the exact certifiable trailing output bytes
//   from p), and verifies 100% agreement against the post-EOB dense LF oracle.

#include "../../foundations/two-stacks/data.hpp"

struct TwinCheck {
    int sigma, n1, n2, t;
    int non_a0_prefix_slots = 0;
    int changed_lf_slots = 0;
    int flipped_fb_runs = 0;
    bool single_cycle_1 = false, single_cycle_2 = false;
    bool all_c_shifted = false;
};

static bool is_single_cycle(const vector<int> &f) {
    int n = int(f.size());
    if (n == 0) return false;
    vector<uint8_t> vis(n, 0);
    int cur = 0, cnt = 0;
    while (!vis[cur]) {
        vis[cur] = 1;
        cur = f[cur];
        cnt++;
    }
    return cnt == n && cur == 0;
}

static array<int, 256> bucket_bases(const vector<Byte> &l) {
    array<int, 257> c = {};
    for (Byte b : l) c[b + 1]++;
    for (int i = 0; i < 256; i++) c[i + 1] += c[i];
    array<int, 256> base = {};
    for (int i = 0; i < 256; i++) base[i] = c[i];
    return base;
}

// Compute Round-0 two-stack F/B assignment per run (wire): returns +1 if wire's
// right end is F (incoming ends <= outgoing), -1 if B, 0 if multiple contacts
// where we track the pair (f_width, b_width) for each run in X-order.
static vector<pair<int, int>> round0_fb_widths(const vector<Byte> &l) {
    vector<Run> runs;
    for (Byte b : l) {
        if (!runs.empty() && runs.back().a == b) runs.back().w++;
        else runs.push_back({b, 1});
    }
    int r = int(runs.size());
    array<vector<int>, 256> buckets;
    for (int i = 0; i < r; i++) buckets[runs[i].a].push_back(i);
    vector<int> Y;
    Y.reserve(r);
    for (int c = 0; c < 256; c++)
        for (int idx : buckets[c]) Y.push_back(idx);

    vector<pair<int, int>> fb(r, {0, 0}); // (f_w on incoming wire, b_w on outgoing wire)
    int x = 0, y = 0, u = 0, v = 0;
    while (x < r) {
        int i = x, j = Y[y];
        int a = runs[j].w - u, c = runs[i].w - v;
        int w = min(a, c);
        if (a <= c) fb[j].first = w;
        else fb[i].second = w;
        if (a == w) { u = 0; y++; } else u += w;
        if (c == w) { v = 0; x++; } else v += w;
    }
    assert(y == r && u == 0 && v == 0);
    return fb;
}

// Construct a valid primitive BWT pair (L1, L2) over Sigma = {0, 1, ..., sigma-1}
// with arbitrarily long shared prefix L[0..t) and C1[a] != C2[a] for all a >= 1.
//
// Construction:
//   Fix sigma >= 2 and repetition parameter m >= 2.
//   Let P be the length-(2*m + sigma - 2) prefix:
//     Start with (sigma-1, sigma-2, ..., 1) repeated? Even simpler:
//     Build a base word with all symbols in {0..sigma-1} appearing in the prefix:
//     Prefix P = [1, 2, ..., sigma-1] repeated? Let's construct cleanly:
//     For any sigma >= 2 and k >= 1:
//       Take prefix P = (1, 0, 1, 0, ..., 1, 0) [2k symbols] followed by (2, 3, ..., sigma-1)
//       (if sigma > 2), wait: we need BOTH completions to be single-cycle AND shift C[a]
//       for all a >= 1 (which means differing in the number of 0's appended in the suffix!).
//   General lemma:
//     For any prefix P containing all symbols {0..sigma-1} and any suffix S1 = 0^d1 ...,
//     S2 = 0^d2 ...: let's prove a clean explicit closed-form infinite family AND verify!
//
// Explicit closed-form infinite family (valid for ALL sigma >= 2, ALL m >= 2):
//   Prefix P of length t = 2*m + (sigma - 2):
//     P = (1, 2, ..., sigma-1) + (0, 1)^(m-1) + (0)   [Wait: check cycles directly!]
//   Actually, take:
//     For sigma = 2, m >= 2:
//       P = 1, 0, 1, 0, ..., 1, 0  (m copies of "10", length 2m)
//       Let's test appending 0^d:
//       In L = (10)^m 0^d:
//         There are m ones and (m + d) zeros, total n = 2m + d.
//         C[0] = 0, C[1] = m + d.
//         LF(2i)   = m + d + i        (for 0 <= i < m, since L[2i] = 1)
//         LF(2i+1) = i                (for 0 <= i < m, since L[2i+1] = 0)
//         LF(2m+j) = m + j            (for 0 <= j < d, since L[2m+j] = 0)
//       Notice: every orbit of LF enters the m-element set {0, 2, ..., 2m-2}?
//       Check the first-return map on {0, 1, ..., m-1} (positions of 1-ranks):
//         For i in [0, m), start at 2i -> m+d+i -> (step down by m while >= 2m) ...
//       Even cleaner! Take P = 1^m 0^m (just TWO runs! Or 1010... with 2m runs!):
//         In L = 1^m 0^m 0^d = 1^m 0^(m+d):
//           n = 2m + d, C[0] = 0, C[1] = m + d.
//           LF(x) = x + m + d (mod 2m + d) = x - m (mod 2m + d)!
//           That's a pure rotation by -m mod (2m + d)!
//           It is a SINGLE CYCLE iff gcd(m, 2m + d) == 1, i.e., gcd(m, d) == 1!!
//           WHOA!! Take d1 = 1 and d2 = 2 (for odd m) or d1 = 1, d2 = m-1 or d1 = 1, d2 = 3 (for m coprime to 3)!
//           EVEN BETTER: Take ANY m >= 2, and pick d1 = 1, d2 = m + 1 (Wait: gcd(m, 1) = 1 AND gcd(m, m+1) = 1 ALWAYS,
//           OR for equal length n: append (0, 1) vs (1, 0)? No, if we want exact equal length n, let's check both!)
//
//   Now extend that EXACT rotation lemma to ANY alphabet size sigma >= 2!!
//     Take block prefix P of length t = m*sigma + ...:
//     L_base(d) = (sigma-1)^m (sigma-2)^m ... 2^m 1^m 0^(m + d)  [Wait: check LF!]
//     In L = (sigma-1)^m (sigma-2)^m ... 1^m 0^(m + d):
//       Total n = sigma*m + d.
//       Count of 0 is m+d; count of each a in {1..sigma-1} is m.
//       C[0] = 0, C[a] = d + a*m for a = 1..sigma-1.
//       Look at LF on block a (which sits in X at [(sigma-1-a)*m, (sigma-a)*m) for a >= 1,
//       and in X at [(sigma-1)*m, sigma*m + d) for a = 0):
//         - For a = 0: X = [(sigma-1)*m, sigma*m + d) -> Y = [0, m + d)  [shift = -(sigma-1)*m]
//         - For a >= 1: X = [(sigma-1-a)*m, (sigma-a)*m) -> Y = [d + a*m, d + (a+1)*m).
//       Wait: for a = sigma-1, X = [0, m) -> Y = [d + (sigma-1)*m, sigma*m + d).
//       If instead we order the prefix as:
//         P = 1^m 2^m ... (sigma-1)^m 0^m   (length sigma * m)
//       and append 0^d (total length n = sigma*m + d):
//         - For a = 1..sigma-1: X = [(a-1)*m, a*m) -> Y = [d + a*m, d + (a+1)*m)  [shift = +(m + d)]
//         - For a = 0: X = [(sigma-1)*m, sigma*m + d) -> Y = [0, m + d)          [shift = -(sigma-1)*m]
//       Notice: +(m + d) === -(sigma-1)*m (mod sigma*m + d)!!
//       SO THE ENTIRE LF MAP IS LITERALLY THE PURE CYCLIC SHIFT:
//         LF(x) = (x + m + d) mod (sigma*m + d)!!
//       IT IS A SINGLE CYCLE (VALID PRIMITIVE BWT!) IF AND ONLY IF:
//         gcd(m + d, sigma*m + d) == 1  <==>  gcd(m + d, (sigma - 1)*m) == 1!
//       WAIT A SECOND! What if instead of 1^m ... we want BOTH equal length n AND multi-run prefix?
//       Even simpler:
//       - Unequal length (different EOB arrival time, exact same prefix P of length sigma*m):
//           Pick d1 = 1 - m? No, d >= 1: pick any two d1 < d2 coprime to m with gcd(m + d, (sigma-1)*m) == 1!
//           Wait: set m = 1? No, for arbitrary m >= 2, take P = 1^m 2^m ... (sigma-1)^m 0^m (all sigma letters appear m times!):
//             Choose d1 = (sigma-1)*m - m + 1? Wait: gcd(m + d, (sigma-1)*m) == 1 is trivially satisfied by
//             choosing m + d = k*(sigma-1)*m + 1, OR even simpler: choose d = 1 when gcd(m+1, (sigma-1)*m) == 1,
//             or just find the first two positive integers d1 < d2 with gcd(m + d, (sigma-1)*m) == 1!
//             Since every integer congruent to 1 mod (sigma-1)*m (and also any prime > (sigma-1)*m, or even small d) works,
//             let's check even EQUAL-LENGTH twins of length n sharing prefix of length n - 2!
//       - Equal-length twins (SAME length n, SAME in_use, SAME orig_ptr, prefix length t = n - 2!):
//           Take prefix P = 1^m 2^m ... (sigma-1)^m 0^m (length sigma*m), with gcd(m + 1, sigma*m + 2) == 1
//           Wait:
//           Suffix 1 = "0, sigma-1" (adds one 0 and one sigma-1; n = sigma*m + 2; C1[a] = m + 1 + (a-1)*m for a >= 1)
//           Suffix 2 = "sigma-1, sigma-1" (adds zero 0s and two sigma-1s; n = sigma*m + 2; C2[a] = m + (a-1)*m for a >= 1)
//           Every C[a] for a >= 1 differs by EXACTLY 1 (C1[a] = C2[a] + 1), SAME length n = sigma*m + 2!!
//           Let's verify single-cycle-ness!

static pair<vector<Byte>, vector<Byte>> make_rotation_twins(int sigma, int m) {
    // Prefix P = 1^m 2^m ... (sigma-1)^m 0^m (length t = sigma * m)
    vector<Byte> P;
    P.reserve(sigma * m);
    for (int a = 1; a < sigma; a++)
        P.insert(P.end(), m, Byte(a));
    P.insert(P.end(), m, Byte(0));

    // Find smallest d1 < d2 >= 1 with gcd(m + d, sigma*m + d) == 1
    int d1 = -1, d2 = -1;
    for (int d = 1; d2 < 0; d++) {
        if (std::gcd(m + d, sigma * m + d) == 1) {
            if (d1 < 0) d1 = d;
            else d2 = d;
        }
    }
    vector<Byte> L1 = P, L2 = P;
    L1.insert(L1.end(), d1, Byte(0));
    L2.insert(L2.end(), d2, Byte(0));
    return {L1, L2};
}

// Also build EQUAL-LENGTH multi-run primitive BWT twins sharing prefix of length t = n - 2
// where BOTH have identical n, identical in_use = {0..sigma-1}, identical orig_ptr = 0,
// and C1[a] = C2[a] + 1 for EVERY a >= 1!
static bool find_equal_len_twins(int sigma, int m, vector<Byte> &L1, vector<Byte> &L2, int &t_out) {
    // Start from P = 1^m 2^m ... (sigma-1)^m 0^m with an alternating disturbance so runs flip F/B
    // Actually P = 1^m 2^m ... (sigma-1)^m 0^m already flips contacts!
    // Try suffixes of length 2: s1 has one '0' and one c1>0; s2 has zero '0's and two c2,c3>0.
    // Even simpler: let P have length t, test suffixes of length 2 or 3.
    vector<Byte> P;
    for (int a = 1; a < sigma; a++) P.insert(P.end(), m, Byte(a));
    P.insert(P.end(), m, Byte(0));
    // Add one extra run alternation inside P so F/B directions definitely flip when C shifts:
    P.push_back(Byte(1));
    P.push_back(Byte(0));
    t_out = int(P.size());

    // Suffix 1 has one '0' and (k-1) copies of (sigma-1); Suffix 2 has k copies of (sigma-1)
    // (or two different counts of '0' with all other suffix bytes equal to sigma-1).
    // Because sigma-1 is the largest byte, adding sigma-1 shifts NO C[a] for a < sigma!
    // Hence C1[a] = C2[a] + (z1 - z2) strictly for EVERY a in {1, ..., sigma - 1}!
    Byte hi = Byte(sigma - 1);
    for (int slen = 2; slen <= 6; slen++) {
        int z_first = -1;
        vector<Byte> first_cand;
        for (int mask = 0; mask < (1 << slen); mask++) {
            vector<Byte> cand = P;
            int zcnt = 0;
            for (int b = 0; b < slen; b++) {
                if ((mask >> b) & 1) { cand.push_back(0); zcnt++; }
                else cand.push_back(hi);
            }
            if (!is_single_cycle(standard(cand))) continue;
            if (z_first < 0) {
                z_first = zcnt;
                first_cand = move(cand);
            } else if (zcnt != z_first) {
                L1 = move(first_cand);
                L2 = move(cand);
                return true;
            }
        }
    }
    return false;
}

static TwinCheck verify_twins(const vector<Byte> &L1, const vector<Byte> &L2, int sigma, int t) {
    TwinCheck tc{};
    tc.sigma = sigma;
    tc.n1 = int(L1.size());
    tc.n2 = int(L2.size());
    tc.t = t;
    for (int i = 0; i < t; i++) assert(L1[i] == L2[i]);

    auto f1 = standard(L1);
    auto f2 = standard(L2);
    tc.single_cycle_1 = is_single_cycle(f1);
    tc.single_cycle_2 = is_single_cycle(f2);
    assert(tc.single_cycle_1 && tc.single_cycle_2);

    auto c1 = bucket_bases(L1);
    auto c2 = bucket_bases(L2);
    tc.all_c_shifted = true;
    for (int a = 1; a < sigma; a++)
        if (c1[a] == c2[a]) tc.all_c_shifted = false;
    assert(tc.all_c_shifted);

    for (int x = 0; x < t; x++) {
        if (L1[x] > 0) {
            tc.non_a0_prefix_slots++;
            if (f1[x] != f2[x]) tc.changed_lf_slots++;
        } else {
            // a0 slots MUST agree! (Theorem 1A)
            assert(f1[x] == f2[x]);
        }
    }
    assert(tc.changed_lf_slots == tc.non_a0_prefix_slots);

    auto fb1 = round0_fb_widths(L1);
    auto fb2 = round0_fb_widths(L2);
    int r_shared = min(int(fb1.size()), int(fb2.size()));
    for (int i = 0; i < r_shared; i++)
        if (fb1[i] != fb2[i]) tc.flipped_fb_runs++;
    return tc;
}

// Exhaustive check on all valid primitive binary BWTs of length n (n <= 12):
// For each prefix P of length t = n - 1, check whether ANY non-a0 slot has a
// constant LF across all valid primitive completions of length n (or <= n+2).
static void run_exhaustive_small() {
    int total_primitives = 0;
    int prefixes_with_two_c1 = 0;
    int violations_a0 = 0;
    int constant_non_a0_when_c1_varies = 0;
    for (int n = 4; n <= 12; n++) {
        // Group all primitive binary BWTs of length n by their prefix of length n-2
        unordered_map<uint32_t, vector<pair<int, vector<int>>>> by_pref;
        for (int mask = 0; mask < (1 << n); mask++) {
            vector<Byte> l(n);
            int z = 0;
            for (int i = 0; i < n; i++) {
                l[i] = Byte((mask >> i) & 1);
                z += (l[i] == 0);
            }
            if (z == 0 || z == n) continue;
            auto f = standard(l);
            if (!is_single_cycle(f)) continue;
            total_primitives++;
            uint32_t pref = mask & ((1 << (n - 2)) - 1);
            by_pref[pref].push_back({z, move(f)});
        }
        for (auto &[pref, vec] : by_pref) {
            int zmin = n, zmax = 0;
            for (auto &[z, f] : vec) { zmin = min(zmin, z); zmax = max(zmax, z); }
            if (zmin == zmax) continue;
            prefixes_with_two_c1++;
            // Check every prefix position x < n - 2
            for (int x = 0; x < n - 2; x++) {
                int bit = (pref >> x) & 1;
                int v0 = vec[0].second[x];
                bool all_same = true;
                for (auto &[z, f] : vec)
                    if (f[x] != v0) all_same = false;
                if (bit == 0 && !all_same) violations_a0++;
                if (bit == 1 && all_same) constant_non_a0_when_c1_varies++;
            }
        }
    }
    assert(violations_a0 == 0);
    assert(constant_non_a0_when_c1_varies == 0);
    cerr << "[exhaustive n=4..12] primitive_binary_bwts=" << total_primitives
         << " ambiguous_t=n-2_prefixes=" << prefixes_with_two_c1
         << " a0_violations=" << violations_a0
         << " non_a0_invariant_when_C1_varies=" << constant_non_a0_when_c1_varies << "\n";
}

// Part 2: Online a0-closure and exact certifiable trailing output on real blocks.
struct OnlineA0Stats {
    long long blocks = 0, large_blocks = 0;
    long long total_n = 0, total_runs = 0;
    long long a0_slots = 0, a0_runs = 0;
    long long a0_exits_to_non_a0 = 0, a0_self_chains = 0;
    long long a0_contacts_verified = 0;
    long long certifiable_output_bytes = 0; // bytes from p backwards strictly certified before EOB
    long long blocks_with_p_in_a0 = 0;
};

static void run_online_a0_on_stream(istream &in) {
    Block b;
    OnlineA0Stats st_all{}, st_large{};
    while (b.read(in)) {
        // What the block header gives BEFORE bit 0 of Huffman:
        //   orig_ptr p, and in_use alphabet (here: minimum byte present in block).
        // Note: in bzip2 in_use bitmap can theoretically list an unused byte, though
        // standard compressors only set in_use for bytes that occur; we use actual min byte
        // present in the block (strictly generous to online a0-closure).
        int a0 = 256;
        for (auto [a, w] : b.runs) a0 = min(a0, a);
        assert(a0 < 256);

        // Online streaming pass directly over b.entropy (MTF/RLE2), knowing ONLY (p, a0):
        // Track X-runs seen so far (x_end[k], sym[k], run_start[k]) and running count o_a0.
        vector<int> x_end;
        vector<Byte> x_sym;
        x_end.reserve(b.runs.size());
        x_sym.reserve(b.runs.size());

        // Dense online verification: record exact LF(x) for every a0 slot as it arrives!
        vector<int> online_lf(b.n, -1);
        vector<Byte> online_l;
        online_l.reserve(b.n);

        int x = 0, o_a0 = 0;
        long long blk_a0_runs = 0, blk_a0_slots = 0;
        long long blk_a0_to_non = 0, blk_a0_to_a0 = 0;

        // Cursor scanning X-runs from 0 upward as o_a0 advances monotonically!
        // Because o_a0 <= x ALWAYS, the target cursor NEVER overtakes x!
        int tgt_run = 0, tgt_off = 0;

        auto m = b.alphabet;
        int z = 1, w = 0;
        auto emit_run = [&](Byte sym, int width) {
            int start_x = x;
            x_end.push_back(start_x + width);
            x_sym.push_back(sym);
            online_l.insert(online_l.end(), width, sym);
            x += width;

            if (sym == a0) {
                blk_a0_runs++;
                blk_a0_slots += width;
                // Target interval is [o_a0, o_a0 + width) which MUST lie inside [0, x)!
                assert(o_a0 + width <= x);
                int rem = width;
                int src = start_x;
                while (rem > 0) {
                    int run_start = tgt_run == 0 ? 0 : x_end[tgt_run - 1];
                    int run_len = x_end[tgt_run] - run_start;
                    int avail = run_len - tgt_off;
                    int take = min(rem, avail);
                    // Record exact online LF contact for [src, src+take) -> [o_a0, o_a0+take)
                    for (int i = 0; i < take; i++) online_lf[src + i] = o_a0 + i;
                    if (x_sym[tgt_run] == a0) blk_a0_to_a0 += take;
                    else blk_a0_to_non += take;
                    src += take;
                    o_a0 += take;
                    rem -= take;
                    tgt_off += take;
                    if (tgt_off == run_len) { tgt_run++; tgt_off = 0; }
                }
            }
        };

        for (auto v : b.entropy) {
            if (v < 2) {
                w += (1 + v) * z;
                z *= 2;
                continue;
            }
            if (w) emit_run(m[0], w);
            if (v == b.entropy.back()) break;
            rotate(m.begin(), m.begin() + v - 1, m.begin() + v);
            w = 1;
            z = 1;
        }
        assert(x == b.n);

        // Now verify online_lf against post-EOB dense LF oracle!
        auto full_lf = standard(online_l);
        long long verified = 0;
        for (int i = 0; i < b.n; i++) {
            if (online_l[i] == a0) {
                assert(online_lf[i] == full_lf[i]);
                verified++;
            } else {
                assert(online_lf[i] == -1);
            }
        }
        assert(verified == blk_a0_slots);

        // Compute exact certifiable trailing output bytes from orig_ptr p before EOB:
        // L[p] is always known once x passes p (1 byte); while L[cur] == a0, next = online_lf[cur]
        // is also known (and <= cur, so already seen!). Stop at the first non-a0 byte!
        int cur = b.p;
        long long cert_bytes = 1; // L[p] itself
        while (online_l[cur] == a0 && cert_bytes < b.n) {
            cur = online_lf[cur];
            cert_bytes++; // L[cur] is also certified!
            if (cur == b.p) break;
        }
        bool p_in_a0 = (online_l[b.p] == a0);

        auto acc = [&](OnlineA0Stats &S) {
            S.blocks++;
            S.total_n += b.n;
            S.total_runs += int(b.runs.size());
            S.a0_slots += blk_a0_slots;
            S.a0_runs += blk_a0_runs;
            S.a0_exits_to_non_a0 += blk_a0_to_non;
            S.a0_self_chains += blk_a0_to_a0;
            S.a0_contacts_verified += verified;
            S.certifiable_output_bytes += cert_bytes;
            S.blocks_with_p_in_a0 += p_in_a0;
        };
        acc(st_all);
        if (b.n > 500000) acc(st_large);
    }

    auto print_stats = [&](const char *tag, const OnlineA0Stats &S) {
        double pct_slots = S.total_n ? 100.0 * S.a0_slots / S.total_n : 0.0;
        double pct_runs = S.total_runs ? 100.0 * S.a0_runs / S.total_runs : 0.0;
        cout << tag << ": blocks=" << S.blocks
             << " total_n=" << S.total_n
             << " total_runs=" << S.total_runs
             << " a0_slots=" << S.a0_slots << " (" << fixed << setprecision(4) << pct_slots << "%)"
             << " a0_runs=" << S.a0_runs << " (" << fixed << setprecision(4) << pct_runs << "%)"
             << " a0_to_non_a0=" << S.a0_exits_to_non_a0
             << " a0_to_a0=" << S.a0_self_chains
             << " verified=" << S.a0_contacts_verified
             << " cert_out_bytes=" << S.certifiable_output_bytes
             << " blocks_p_in_a0=" << S.blocks_with_p_in_a0 << "\n";
    };
    print_stats("ALL_431", st_all);
    print_stats("LARGE_233", st_large);
}

int main(int argc, char **argv) {
    // 1. Exhaustive small primitive binary BWT check
    run_exhaustive_small();

    // 2. Constructive infinite family check across sigma = 2..16 and m = 3..25
    int rot_checks = 0, eq_checks = 0;
    for (int sigma = 2; sigma <= 16; sigma++) {
        for (int m : {3, 5, 7, 11, 17, 23}) {
            auto [L1, L2] = make_rotation_twins(sigma, m);
            auto tc = verify_twins(L1, L2, sigma, sigma * m);
            assert(tc.flipped_fb_runs > 0);
            rot_checks++;

            vector<Byte> E1, E2;
            int te = 0;
            if (find_equal_len_twins(sigma, m, E1, E2, te)) {
                auto tce = verify_twins(E1, E2, sigma, te);
                assert(tce.n1 == tce.n2 && tce.n1 <= te + 6);
                assert(tce.flipped_fb_runs > 0);
                eq_checks++;
            }
        }
    }
    // Print one explicit concrete witness (sigma=5, m=7, equal length n=39, shared prefix t=37)
    {
        vector<Byte> E1, E2;
        int te = 0;
        bool ok = find_equal_len_twins(5, 7, E1, E2, te);
        assert(ok);
        auto tc = verify_twins(E1, E2, 5, te);
        cout << "EQUAL_LEN_WITNESS: sigma=" << tc.sigma << " n=" << tc.n1
             << " shared_prefix_t=" << tc.t << " non_a0_slots=" << tc.non_a0_prefix_slots
             << " changed_lf=" << tc.changed_lf_slots
             << " flipped_fb_runs=" << tc.flipped_fb_runs << "\n";
    }
    cout << "OBSTRUCTION_CHECKS: rotation_twins=" << rot_checks
         << " equal_len_twins=" << eq_checks << " (all PASS, 0 exceptions)\n";

    // 3. If an entropy stream is passed on stdin (or --stream), run online a0-closure on it
    if (argc > 1 && string(argv[1]) == "--stream") {
        run_online_a0_on_stream(cin);
    }
    return 0;
}

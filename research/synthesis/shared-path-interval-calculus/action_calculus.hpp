#pragma once
// Shared path and interval action calculus over two-stack path grammars (326bdb12).
// Defines the algebraic operations (restriction, concatenation, dual state/byte
// reversal, composition, periodic wrap) and direct output-buffer evaluators in
// which sharing survives evaluation without packed-prefix tables or final reversal.

#include "../../foundations/two-stacks/stack_read.hpp"
#include <chrono>
#include <cstdint>
#include <cstring>
#include <memory>

namespace calculus {

using namespace stacks;

// -----------------------------------------------------------------------------
// Part A: Formal Algebraic Calculus (denotational model + exact rewrite laws)
// -----------------------------------------------------------------------------

struct FuncGraph {
    vector<int> next;          // partial function f: S -> S (-1 if none)
    vector<vector<Byte>> word; // leaf/lower-level spelling Phi(s) for each state
};

enum class ActionKind { Lit, Concat, Slice, RevByte, PathFwd, PathRevSt, Pow };

struct Action {
    ActionKind kind;
    int len = 0;
    vector<Byte> lit;
    shared_ptr<const Action> left, right;
    int l = 0, r = 0;          // for Slice [l, r)
    const FuncGraph *g = nullptr;
    int start = -1, count = 0; // for PathFwd / PathRevSt
    int turns = 0, rem = 0;    // for Pow(left, turns, rem) = left^turns . left|[0,rem)

    static shared_ptr<const Action> make_lit(vector<Byte> w) {
        auto a = make_shared<Action>();
        a->kind = ActionKind::Lit;
        a->len = int(w.size());
        a->lit = move(w);
        return a;
    }
    static shared_ptr<const Action> make_concat(shared_ptr<const Action> x,
                                                shared_ptr<const Action> y) {
        if (x->len == 0)
            return y;
        if (y->len == 0)
            return x;
        auto a = make_shared<Action>();
        a->kind = ActionKind::Concat;
        a->len = x->len + y->len;
        a->left = move(x);
        a->right = move(y);
        return a;
    }
    // Law 1: Restriction functoriality & O(1) fusion (A|[l1,r1))|[l2,r2) = A|[l1+l2, l1+r2)
    static shared_ptr<const Action> make_slice(shared_ptr<const Action> x, int l, int r) {
        assert(0 <= l && l <= r && r <= x->len);
        if (l == r)
            return make_lit({});
        if (l == 0 && r == x->len)
            return x;
        if (x->kind == ActionKind::Slice) {
            return make_slice(x->left, x->l + l, x->l + r);
        }
        auto a = make_shared<Action>();
        a->kind = ActionKind::Slice;
        a->len = r - l;
        a->left = move(x);
        a->l = l;
        a->r = r;
        return a;
    }
    // Law 3: Contravariant byte-reversal involution
    static shared_ptr<const Action> make_rev_byte(shared_ptr<const Action> x) {
        if (x->len <= 1)
            return x;
        if (x->kind == ActionKind::RevByte)
            return x->left;
        auto a = make_shared<Action>();
        a->kind = ActionKind::RevByte;
        a->len = x->len;
        a->left = move(x);
        return a;
    }
    static shared_ptr<const Action> make_path(const FuncGraph *g, int start, int count,
                                              bool rev_state) {
        int total = 0, cur = start;
        for (int i = 0; i < count; i++) {
            assert(cur >= 0 && cur < int(g->next.size()));
            total += int(g->word[cur].size());
            cur = g->next[cur];
        }
        auto a = make_shared<Action>();
        a->kind = rev_state ? ActionKind::PathRevSt : ActionKind::PathFwd;
        a->len = total;
        a->g = g;
        a->start = start;
        a->count = count;
        return a;
    }
    static shared_ptr<const Action> make_pow(shared_ptr<const Action> base, int turns, int rem) {
        assert(turns >= 0 && rem >= 0 && (base->len > 0 ? rem < base->len : rem == 0));
        auto a = make_shared<Action>();
        a->kind = ActionKind::Pow;
        a->len = turns * base->len + rem;
        a->left = move(base);
        a->turns = turns;
        a->rem = rem;
        return a;
    }
};

inline vector<Byte> denote(const shared_ptr<const Action> &a) {
    vector<Byte> out;
    out.reserve(a->len);
    switch (a->kind) {
    case ActionKind::Lit:
        return a->lit;
    case ActionKind::Concat: {
        auto x = denote(a->left), y = denote(a->right);
        out.insert(out.end(), x.begin(), x.end());
        out.insert(out.end(), y.begin(), y.end());
        return out;
    }
    case ActionKind::Slice: {
        auto x = denote(a->left);
        return vector<Byte>(x.begin() + a->l, x.begin() + a->r);
    }
    case ActionKind::RevByte: {
        auto x = denote(a->left);
        reverse(x.begin(), x.end());
        return x;
    }
    case ActionKind::PathFwd: {
        int cur = a->start;
        for (int i = 0; i < a->count; i++) {
            const auto &w = a->g->word[cur];
            out.insert(out.end(), w.begin(), w.end());
            cur = a->g->next[cur];
        }
        return out;
    }
    case ActionKind::PathRevSt: {
        vector<int> st;
        st.reserve(a->count);
        int cur = a->start;
        for (int i = 0; i < a->count; i++) {
            st.push_back(cur);
            cur = a->g->next[cur];
        }
        for (int i = a->count - 1; i >= 0; i--) {
            const auto &w = a->g->word[st[i]];
            out.insert(out.end(), w.begin(), w.end());
        }
        return out;
    }
    case ActionKind::Pow: {
        auto base = denote(a->left);
        for (int t = 0; t < a->turns; t++)
            out.insert(out.end(), base.begin(), base.end());
        out.insert(out.end(), base.begin(), base.begin() + a->rem);
        return out;
    }
    }
    abort();
}

// Law 2: Push Slice over Concat
inline shared_ptr<const Action> push_slice_concat(const shared_ptr<const Action> &a,
                                                  const shared_ptr<const Action> &b, int l,
                                                  int r) {
    int mid = a->len;
    if (r <= mid)
        return Action::make_slice(a, l, r);
    if (l >= mid)
        return Action::make_slice(b, l - mid, r - mid);
    return Action::make_concat(Action::make_slice(a, l, mid), Action::make_slice(b, 0, r - mid));
}

// Law 3: Push RevByte over Concat and Slice
inline shared_ptr<const Action> push_rev_byte(const shared_ptr<const Action> &a) {
    switch (a->kind) {
    case ActionKind::Lit: {
        auto w = a->lit;
        reverse(w.begin(), w.end());
        return Action::make_lit(move(w));
    }
    case ActionKind::Concat:
        return Action::make_concat(push_rev_byte(a->right), push_rev_byte(a->left));
    case ActionKind::Slice:
        return Action::make_slice(push_rev_byte(a->left), a->left->len - a->r,
                                  a->left->len - a->l);
    case ActionKind::RevByte:
        return a->left;
    default:
        return Action::make_rev_byte(a);
    }
}

// Law 4: Push Slice over PathFwd / PathRevSt (composition restriction)
inline shared_ptr<const Action> push_slice_path(const shared_ptr<const Action> &p, int l, int r) {
    assert(p->kind == ActionKind::PathFwd || p->kind == ActionKind::PathRevSt);
    assert(0 <= l && l <= r && r <= p->len);
    if (l == r)
        return Action::make_lit({});
    vector<int> states;
    states.reserve(p->count);
    int cur = p->start;
    for (int i = 0; i < p->count; i++) {
        states.push_back(cur);
        cur = p->g->next[cur];
    }
    if (p->kind == ActionKind::PathRevSt)
        reverse(states.begin(), states.end());
    shared_ptr<const Action> acc = Action::make_lit({});
    int off = 0;
    for (int s : states) {
        int wlen = int(p->g->word[s].size());
        int lo = max(l, off), hi = min(r, off + wlen);
        if (lo < hi) {
            auto leaf = Action::make_lit(p->g->word[s]);
            acc = Action::make_concat(acc, Action::make_slice(leaf, lo - off, hi - off));
        }
        off += wlen;
    }
    return acc;
}

// -----------------------------------------------------------------------------
// Part B: Direct Output-Buffer Evaluators Over Two-Stack Book
// -----------------------------------------------------------------------------

struct EvalMetrics {
    long long rule_calls = 0;
    long long rule_first_expansions = 0;
    long long rule_inline_hits = 0;
    long long rule_memcpy_hits = 0;
    long long span_prefix_hits = 0;
    long long span_full_jumps = 0;
    long long cycle_doubles = 0;
    long long state_hops = 0;
    long long leaf_writes = 0;

    long long bytes_leaf = 0;
    long long bytes_inline = 0;
    long long bytes_rule_memcpy = 0;
    long long bytes_span_memcpy = 0;
    long long bytes_cycle_double = 0;

    // Length bins for bulk memcpys (rule + span):
    // 0: 1..8, 1: 9..16, 2: 17..32, 3: 33..64, 4: 65..256, 5: >256
    long long copy_cnt_len[6] = {};
    long long copy_bytes_len[6] = {};

    // Back-copy distance bins (pos - src_pos, unsigned absolute distance):
    // 0: <=32 KiB (L1), 1: <=256 KiB (L2), 2: >256 KiB (L3/DRAM)
    long long dist_cnt[3] = {};
    long long dist_bytes[3] = {};

    size_t temp_bytes = 0;

    void record_copy(size_t len, size_t dist, bool is_span) {
        if (is_span)
            bytes_span_memcpy += len;
        else
            bytes_rule_memcpy += len;
        int lb = (len <= 8) ? 0 : (len <= 16) ? 1 : (len <= 32) ? 2 : (len <= 64) ? 3
                                                                  : (len <= 256)  ? 4
                                                                                  : 5;
        copy_cnt_len[lb]++;
        copy_bytes_len[lb] += len;
        int db = (dist <= 32768) ? 0 : (dist <= 262144) ? 1 : 2;
        dist_cnt[db]++;
        dist_bytes[db] += len;
    }

    void add(const EvalMetrics &o) {
        rule_calls += o.rule_calls;
        rule_first_expansions += o.rule_first_expansions;
        rule_inline_hits += o.rule_inline_hits;
        rule_memcpy_hits += o.rule_memcpy_hits;
        span_prefix_hits += o.span_prefix_hits;
        span_full_jumps += o.span_full_jumps;
        cycle_doubles += o.cycle_doubles;
        state_hops += o.state_hops;
        leaf_writes += o.leaf_writes;
        bytes_leaf += o.bytes_leaf;
        bytes_inline += o.bytes_inline;
        bytes_rule_memcpy += o.bytes_rule_memcpy;
        bytes_span_memcpy += o.bytes_span_memcpy;
        bytes_cycle_double += o.bytes_cycle_double;
        for (int i = 0; i < 6; i++) {
            copy_cnt_len[i] += o.copy_cnt_len[i];
            copy_bytes_len[i] += o.copy_bytes_len[i];
        }
        for (int i = 0; i < 3; i++) {
            dist_cnt[i] += o.dist_cnt[i];
            dist_bytes[i] += o.dist_bytes[i];
        }
        temp_bytes += o.temp_bytes;
    }
};

// Exact periodic completion out[0..k) -> out[0..n) by doubling memcpy (O(log(n/k)) copies)
inline void complete_period_fwd(Byte *out, int k, int n) {
    assert(k > 0 && k <= n);
    int done = k;
    while (done < n) {
        int take = min(done, n - done);
        memcpy(out + done, out, take);
        done += take;
    }
}

// Periodic doubling forward: out[x - period .. x) repeats into out[x .. x + rem)
inline void double_copy_fwd(Byte *out, int x, int period, int rem) {
    assert(period > 0 && rem > 0);
    int avail = period;
    int left = rem;
    int src_base = x - period;
    while (left > 0) {
        int take = min(avail, left);
        memcpy(out + x, out + src_base, take);
        x += take;
        avail += take;
        left -= take;
    }
}

// Periodic doubling backward: out[y .. y + period) repeats backward into out[y - rem .. y)
inline void double_copy_bwd(Byte *out, int y, int period, int rem) {
    assert(period > 0 && rem > 0);
    int avail = period;
    int left = rem;
    while (left > 0) {
        int take = min(avail, left);
        memcpy(out + y - take, out + y + avail - take, take);
        y -= take;
        avail += take;
        left -= take;
    }
}

// -----------------------------------------------------------------------------
// E0: Direct forward evaluation via Law 3 ((F, B)-swap), ZERO sharing, ZERO prep
// -----------------------------------------------------------------------------
template <bool STATS = false> struct EvalNaiveFwd {
    const Book &book;
    EvalMetrics m;

    explicit EvalNaiveFwd(const Book &b) : book(b) {}

    void eval(int j, Byte *out, int pos) {
        if (j <= 256) {
            out[pos] = Byte(j - 1);
            if constexpr (STATS) {
                m.leaf_writes++;
                m.bytes_leaf++;
            }
            return;
        }
        if constexpr (STATS) {
            m.rule_calls++;
            m.rule_first_expansions++;
        }
        auto [f, b] = book.r[j];
        int x = pos;
        int cur = b.start;
        for (int k = 0; k < b.count; k++) {
            const auto &z = book.a[cur];
            if constexpr (STATS)
                m.state_hops++;
            int wlen = book.length(z.word);
            eval(z.word, out, x);
            x += wlen;
            cur = z.prev;
        }
        int y = pos + b.len + f.len;
        cur = f.start;
        for (int k = 0; k < f.count; k++) {
            const auto &z = book.a[cur];
            if constexpr (STATS)
                m.state_hops++;
            int wlen = book.length(z.word);
            y -= wlen;
            eval(z.word, out, y);
            cur = z.next;
        }
        assert(x == y);
    }
};

// -----------------------------------------------------------------------------
// E1: Rule-Level Output-Buffer Memoization (Law 3 + Law 6)
// H = 0: pure first_pos[j] in out (4 B/rule)
// H = 8: inline u64 for len <= 8, first_pos[j] in out for len > 8 (8.125 B/rule)
// H = 16: inline u64[2] for len <= 16, first_pos[j] in out for len > 16 (16.125 B/rule)
// ZERO preparation passes, ZERO final reversal, ZERO auxiliary byte buffer!
// -----------------------------------------------------------------------------
template <int H = 8, bool STATS = false> struct EvalRuleMemo {
    static_assert(H == 0 || H == 8 || H == 16);
    static constexpr uint32_t UNSET = ~uint32_t(0);

    const Book &book;
    vector<uint32_t> pos_only;  // used when H == 0
    vector<uint64_t> slot8;     // used when H == 8 (val or first_pos)
    vector<uint64_t> slot16;    // used when H == 16 (2 u64s per rule)
    vector<uint64_t> ready_bit; // 1 bit per rule when H > 0
    EvalMetrics m;

    explicit EvalRuleMemo(const Book &b) : book(b) {
        size_t nr = b.r.size();
        if constexpr (H == 0) {
            pos_only.assign(nr, UNSET);
            m.temp_bytes = nr * sizeof(uint32_t);
        } else if constexpr (H == 8) {
            slot8.resize(nr);
            ready_bit.assign((nr + 63) >> 6, 0);
            m.temp_bytes = nr * sizeof(uint64_t) + ready_bit.size() * sizeof(uint64_t);
        } else {
            slot16.resize(nr * 2);
            ready_bit.assign((nr + 63) >> 6, 0);
            m.temp_bytes = nr * 2 * sizeof(uint64_t) + ready_bit.size() * sizeof(uint64_t);
        }
    }

    inline bool is_ready(int j) const {
        return (ready_bit[j >> 6] >> (j & 63)) & 1ULL;
    }
    inline void set_ready(int j) {
        ready_bit[j >> 6] |= (1ULL << (j & 63));
    }

    void eval(int j, Byte *out, int pos) {
        if (j <= 256) {
            out[pos] = Byte(j - 1);
            if constexpr (STATS) {
                m.leaf_writes++;
                m.bytes_leaf++;
            }
            return;
        }
        if constexpr (STATS)
            m.rule_calls++;

        const Rule &rule = book.r[j];
        int total_len = rule.down.len + rule.up.len;

        if constexpr (H == 0) {
            uint32_t fp = pos_only[j];
            if (fp != UNSET) {
                memcpy(out + pos, out + fp, total_len);
                if constexpr (STATS) {
                    m.rule_memcpy_hits++;
                    size_t dist = (size_t(pos) >= size_t(fp)) ? (size_t(pos) - size_t(fp))
                                                              : (size_t(fp) - size_t(pos));
                    m.record_copy(total_len, dist, false);
                }
                return;
            }
        } else {
            if (is_ready(j)) {
                if (total_len <= H) {
                    if constexpr (H == 8) {
                        uint64_t v = slot8[j];
                        memcpy(out + pos, &v, total_len);
                    } else {
                        memcpy(out + pos, &slot16[size_t(j) * 2], total_len);
                    }
                    if constexpr (STATS) {
                        m.rule_inline_hits++;
                        m.bytes_inline += total_len;
                    }
                    return;
                } else {
                    uint32_t fp = (H == 8) ? uint32_t(slot8[j]) : uint32_t(slot16[size_t(j) * 2]);
                    memcpy(out + pos, out + fp, total_len);
                    if constexpr (STATS) {
                        m.rule_memcpy_hits++;
                        size_t dist = (size_t(pos) >= size_t(fp)) ? (size_t(pos) - size_t(fp))
                                                                  : (size_t(fp) - size_t(pos));
                        m.record_copy(total_len, dist, false);
                    }
                    return;
                }
            }
        }

        if constexpr (STATS)
            m.rule_first_expansions++;

        // First evaluation: B-leg forward (left-to-right), F-leg backward (right-to-left)
        int x = pos;
        int cur = rule.up.start;
        for (int k = 0; k < rule.up.count; k++) {
            const auto &z = book.a[cur];
            if constexpr (STATS)
                m.state_hops++;
            int wlen = book.length(z.word);
            eval(z.word, out, x);
            x += wlen;
            cur = z.prev;
        }
        int y = pos + total_len;
        cur = rule.down.start;
        for (int k = 0; k < rule.down.count; k++) {
            const auto &z = book.a[cur];
            if constexpr (STATS)
                m.state_hops++;
            int wlen = book.length(z.word);
            y -= wlen;
            eval(z.word, out, y);
            cur = z.next;
        }
        assert(x == y);

        // Post-order record: guaranteed fully populated & disjoint from all future calls!
        if constexpr (H == 0) {
            pos_only[j] = uint32_t(pos);
        } else {
            if (total_len <= H) {
                if constexpr (H == 8) {
                    uint64_t v = 0;
                    memcpy(&v, out + pos, total_len);
                    slot8[j] = v;
                } else {
                    uint64_t v[2] = {0, 0};
                    memcpy(v, out + pos, total_len);
                    slot16[size_t(j) * 2] = v[0];
                    slot16[size_t(j) * 2 + 1] = v[1];
                }
            } else {
                if constexpr (H == 8) {
                    slot8[j] = uint64_t(uint32_t(pos));
                } else {
                    slot16[size_t(j) * 2] = uint64_t(uint32_t(pos));
                }
            }
            set_ready(j);
        }
    }
};

// -----------------------------------------------------------------------------
// E2: Full Shared-Path & Interval-Restriction Evaluator (Laws 1-6)
// Combines:
//  (1) Rule-level inline-H + output-buffer first_pos memoization
//  (2) Bidirectional functional-graph State-Span Restriction memoization
//      (distinct rules sharing overlapping subpaths on F or B reuse via 1 memcpy!)
//  (3) On-the-fly cycle detection & doubling memcpy Pow(C, k, rem)
// -----------------------------------------------------------------------------
template <int H = 8, int MIN_SPAN_BYTES = 1, bool STATS = false> struct EvalPathSpanMemo {
    static_assert(H == 0 || H == 8 || H == 16);
    static constexpr uint32_t UNSET = ~uint32_t(0);

    struct SpanCache {
        uint32_t anchor_pos = 0; // B-leg: start pos in out; F-leg: end pos in out
        uint32_t max_steps = 0;
        uint32_t max_bytes = 0;
        int32_t end_state = -2;  // >=0: exact state after max_steps; -1: sink; -2: prefix-only
    };
    struct TrailEntry {
        int32_t state;
        uint32_t anchor_pos;
        uint32_t step_idx;
        uint32_t byte_off;
    };

    const Book &book;
    vector<uint32_t> pos_only;
    vector<uint64_t> slot8;
    vector<uint64_t> slot16;
    vector<uint64_t> ready_bit;

    vector<SpanCache> span_b; // for B-leg (prev, left-to-right)
    vector<SpanCache> span_f; // for F-leg (next, right-to-left)

    // Cycle detection stamps per state (reused across legs)
    vector<uint32_t> stamp;
    vector<uint32_t> v_step;
    vector<uint32_t> v_bytes;
    uint32_t cur_stamp = 0;
    vector<TrailEntry> trail;

    EvalMetrics m;

    explicit EvalPathSpanMemo(const Book &b) : book(b) {
        size_t nr = b.r.size();
        size_t ns = b.a.size();
        if constexpr (H == 0) {
            pos_only.assign(nr, UNSET);
            m.temp_bytes = nr * sizeof(uint32_t);
        } else if constexpr (H == 8) {
            slot8.resize(nr);
            ready_bit.assign((nr + 63) >> 6, 0);
            m.temp_bytes = nr * sizeof(uint64_t) + ready_bit.size() * sizeof(uint64_t);
        } else {
            slot16.resize(nr * 2);
            ready_bit.assign((nr + 63) >> 6, 0);
            m.temp_bytes = nr * 2 * sizeof(uint64_t) + ready_bit.size() * sizeof(uint64_t);
        }
        span_b.resize(ns);
        span_f.resize(ns);
        stamp.assign(ns, 0);
        v_step.resize(ns);
        v_bytes.resize(ns);
        m.temp_bytes += ns * (2 * sizeof(SpanCache) + 3 * sizeof(uint32_t));
    }

    inline bool is_ready(int j) const {
        return (ready_bit[j >> 6] >> (j & 63)) & 1ULL;
    }
    inline void set_ready(int j) {
        ready_bit[j >> 6] |= (1ULL << (j & 63));
    }

    // Evaluate a B-leg (prev, left-to-right into out[pos .. pos + p.len))
    void eval_b_leg(const Path &p, Byte *out, int pos) {
        if (p.count == 0)
            return;
        int cur = p.start;
        int rem_steps = p.count;
        int rem_bytes = p.len;
        int x = pos;
        int done_steps = 0;
        int done_bytes = 0;

        // Fast check: single-hit prefix restriction right at start!
        if (p.count >= 2 || MIN_SPAN_BYTES <= 1) {
            const SpanCache &sc = span_b[cur];
            if (sc.max_steps >= uint32_t(rem_steps)) {
                memcpy(out + x, out + sc.anchor_pos, rem_bytes);
                if constexpr (STATS) {
                    m.span_prefix_hits++;
                    size_t dist = (size_t(x) >= size_t(sc.anchor_pos))
                                      ? (size_t(x) - size_t(sc.anchor_pos))
                                      : (size_t(sc.anchor_pos) - size_t(x));
                    m.record_copy(rem_bytes, dist, true);
                }
                return;
            }
        }

        size_t trail_base = trail.size();
        uint32_t my_stamp = (p.count >= 2) ? (++cur_stamp) : 0;
        int32_t final_end_state = -2;

        while (rem_steps > 0) {
            const SpanCache &sc = span_b[cur];
            if (sc.max_steps > 0 && rem_steps >= 2) {
                if (uint32_t(rem_steps) <= sc.max_steps) {
                    memcpy(out + x, out + sc.anchor_pos, rem_bytes);
                    if constexpr (STATS) {
                        m.span_prefix_hits++;
                        size_t dist = (size_t(x) >= size_t(sc.anchor_pos))
                                          ? (size_t(x) - size_t(sc.anchor_pos))
                                          : (size_t(sc.anchor_pos) - size_t(x));
                        m.record_copy(rem_bytes, dist, true);
                    }
                    final_end_state = (uint32_t(rem_steps) == sc.max_steps) ? sc.end_state : -2;
                    x += rem_bytes;
                    done_steps += rem_steps;
                    done_bytes += rem_bytes;
                    rem_steps = 0;
                    rem_bytes = 0;
                    break;
                } else if (sc.end_state >= 0 && sc.max_bytes >= uint32_t(MIN_SPAN_BYTES)) {
                    memcpy(out + x, out + sc.anchor_pos, sc.max_bytes);
                    if constexpr (STATS) {
                        m.span_full_jumps++;
                        size_t dist = (size_t(x) >= size_t(sc.anchor_pos))
                                          ? (size_t(x) - size_t(sc.anchor_pos))
                                          : (size_t(sc.anchor_pos) - size_t(x));
                        m.record_copy(sc.max_bytes, dist, true);
                    }
                    x += int(sc.max_bytes);
                    done_steps += int(sc.max_steps);
                    done_bytes += int(sc.max_bytes);
                    rem_steps -= int(sc.max_steps);
                    rem_bytes -= int(sc.max_bytes);
                    cur = sc.end_state;
                    continue;
                }
            }

            // On-the-fly cycle detection: Pow(C, k, rem) doubling copy!
            if (my_stamp && stamp[cur] == my_stamp) {
                int period_steps = done_steps - int(v_step[cur]);
                int period_bytes = done_bytes - int(v_bytes[cur]);
                assert(period_steps > 0 && period_bytes > 0);
                double_copy_fwd(out, x, period_bytes, rem_bytes);
                if constexpr (STATS) {
                    m.cycle_doubles++;
                    m.bytes_cycle_double += rem_bytes;
                }
                // Identify exact final_end_state after rem_steps mod period_steps
                int rem_mod = rem_steps % period_steps;
                // Find the entry in trail with step_idx == v_step[cur] + rem_mod
                int target_step = int(v_step[cur]) + rem_mod;
                final_end_state = -2;
                for (size_t ti = trail_base; ti < trail.size(); ti++) {
                    if (int(trail[ti].step_idx) == target_step) {
                        final_end_state = trail[ti].state;
                        break;
                    }
                }
                x += rem_bytes;
                done_steps += rem_steps;
                done_bytes += rem_bytes;
                rem_steps = 0;
                rem_bytes = 0;
                break;
            }

            if (my_stamp) {
                stamp[cur] = my_stamp;
                v_step[cur] = uint32_t(done_steps);
                v_bytes[cur] = uint32_t(done_bytes);
            }
            if (p.count >= 2) {
                trail.push_back({cur, uint32_t(x), uint32_t(done_steps), uint32_t(done_bytes)});
            }

            const auto &z = book.a[cur];
            if constexpr (STATS)
                m.state_hops++;
            int wlen = book.length(z.word);
            eval(z.word, out, x);
            x += wlen;
            done_steps++;
            done_bytes += wlen;
            rem_steps--;
            rem_bytes -= wlen;
            cur = z.prev;
            if (rem_steps == 0) {
                final_end_state = cur;
            }
        }
        assert(x == pos + p.len);

        // Post-leg span update: all bytes [pos, pos + p.len) are now 100% written!
        for (size_t ti = trail_base; ti < trail.size(); ti++) {
            const auto &e = trail[ti];
            uint32_t cov_steps = uint32_t(p.count) - e.step_idx;
            uint32_t cov_bytes = uint32_t(p.len) - e.byte_off;
            if (cov_steps >= 2 && cov_bytes >= uint32_t(MIN_SPAN_BYTES)) {
                auto &sc = span_b[e.state];
                if (cov_steps > sc.max_steps) {
                    sc.anchor_pos = e.anchor_pos;
                    sc.max_steps = cov_steps;
                    sc.max_bytes = cov_bytes;
                    sc.end_state = final_end_state;
                }
            }
        }
        trail.resize(trail_base);
    }

    // Evaluate an F-leg (next, right-to-left into out[end_pos - p.len .. end_pos))
    void eval_f_leg(const Path &p, Byte *out, int end_pos) {
        if (p.count == 0)
            return;
        int cur = p.start;
        int rem_steps = p.count;
        int rem_bytes = p.len;
        int y = end_pos;
        int done_steps = 0;
        int done_bytes = 0;

        if (p.count >= 2 || MIN_SPAN_BYTES <= 1) {
            const SpanCache &sc = span_f[cur];
            if (sc.max_steps >= uint32_t(rem_steps)) {
                int dst = y - rem_bytes;
                int src = int(sc.anchor_pos) - rem_bytes;
                memcpy(out + dst, out + src, rem_bytes);
                if constexpr (STATS) {
                    m.span_prefix_hits++;
                    size_t dist = (size_t(dst) >= size_t(src)) ? (size_t(dst) - size_t(src))
                                                               : (size_t(src) - size_t(dst));
                    m.record_copy(rem_bytes, dist, true);
                }
                return;
            }
        }

        size_t trail_base = trail.size();
        uint32_t my_stamp = (p.count >= 2) ? (++cur_stamp) : 0;
        int32_t final_end_state = -2;

        while (rem_steps > 0) {
            const SpanCache &sc = span_f[cur];
            if (sc.max_steps > 0 && rem_steps >= 2) {
                if (uint32_t(rem_steps) <= sc.max_steps) {
                    int dst = y - rem_bytes;
                    int src = int(sc.anchor_pos) - rem_bytes;
                    memcpy(out + dst, out + src, rem_bytes);
                    if constexpr (STATS) {
                        m.span_prefix_hits++;
                        size_t dist = (size_t(dst) >= size_t(src)) ? (size_t(dst) - size_t(src))
                                                                   : (size_t(src) - size_t(dst));
                        m.record_copy(rem_bytes, dist, true);
                    }
                    final_end_state = (uint32_t(rem_steps) == sc.max_steps) ? sc.end_state : -2;
                    y -= rem_bytes;
                    done_steps += rem_steps;
                    done_bytes += rem_bytes;
                    rem_steps = 0;
                    rem_bytes = 0;
                    break;
                } else if (sc.end_state >= 0 && sc.max_bytes >= uint32_t(MIN_SPAN_BYTES)) {
                    int dst = y - int(sc.max_bytes);
                    int src = int(sc.anchor_pos) - int(sc.max_bytes);
                    memcpy(out + dst, out + src, sc.max_bytes);
                    if constexpr (STATS) {
                        m.span_full_jumps++;
                        size_t dist = (size_t(dst) >= size_t(src)) ? (size_t(dst) - size_t(src))
                                                                   : (size_t(src) - size_t(dst));
                        m.record_copy(sc.max_bytes, dist, true);
                    }
                    y -= int(sc.max_bytes);
                    done_steps += int(sc.max_steps);
                    done_bytes += int(sc.max_bytes);
                    rem_steps -= int(sc.max_steps);
                    rem_bytes -= int(sc.max_bytes);
                    cur = sc.end_state;
                    continue;
                }
            }

            if (my_stamp && stamp[cur] == my_stamp) {
                int period_steps = done_steps - int(v_step[cur]);
                int period_bytes = done_bytes - int(v_bytes[cur]);
                assert(period_steps > 0 && period_bytes > 0);
                double_copy_bwd(out, y, period_bytes, rem_bytes);
                if constexpr (STATS) {
                    m.cycle_doubles++;
                    m.bytes_cycle_double += rem_bytes;
                }
                int rem_mod = rem_steps % period_steps;
                int target_step = int(v_step[cur]) + rem_mod;
                final_end_state = -2;
                for (size_t ti = trail_base; ti < trail.size(); ti++) {
                    if (int(trail[ti].step_idx) == target_step) {
                        final_end_state = trail[ti].state;
                        break;
                    }
                }
                y -= rem_bytes;
                done_steps += rem_steps;
                done_bytes += rem_bytes;
                rem_steps = 0;
                rem_bytes = 0;
                break;
            }

            if (my_stamp) {
                stamp[cur] = my_stamp;
                v_step[cur] = uint32_t(done_steps);
                v_bytes[cur] = uint32_t(done_bytes);
            }
            if (p.count >= 2) {
                trail.push_back({cur, uint32_t(y), uint32_t(done_steps), uint32_t(done_bytes)});
            }

            const auto &z = book.a[cur];
            if constexpr (STATS)
                m.state_hops++;
            int wlen = book.length(z.word);
            y -= wlen;
            eval(z.word, out, y);
            done_steps++;
            done_bytes += wlen;
            rem_steps--;
            rem_bytes -= wlen;
            cur = z.next;
            if (rem_steps == 0) {
                final_end_state = cur;
            }
        }
        assert(y == end_pos - p.len);

        for (size_t ti = trail_base; ti < trail.size(); ti++) {
            const auto &e = trail[ti];
            uint32_t cov_steps = uint32_t(p.count) - e.step_idx;
            uint32_t cov_bytes = uint32_t(p.len) - e.byte_off;
            if (cov_steps >= 2 && cov_bytes >= uint32_t(MIN_SPAN_BYTES)) {
                auto &sc = span_f[e.state];
                if (cov_steps > sc.max_steps) {
                    sc.anchor_pos = e.anchor_pos;
                    sc.max_steps = cov_steps;
                    sc.max_bytes = cov_bytes;
                    sc.end_state = final_end_state;
                }
            }
        }
        trail.resize(trail_base);
    }

    void eval(int j, Byte *out, int pos) {
        if (j <= 256) {
            out[pos] = Byte(j - 1);
            if constexpr (STATS) {
                m.leaf_writes++;
                m.bytes_leaf++;
            }
            return;
        }
        if constexpr (STATS)
            m.rule_calls++;

        const Rule &rule = book.r[j];
        int total_len = rule.down.len + rule.up.len;

        if constexpr (H == 0) {
            uint32_t fp = pos_only[j];
            if (fp != UNSET) {
                memcpy(out + pos, out + fp, total_len);
                if constexpr (STATS) {
                    m.rule_memcpy_hits++;
                    size_t dist = (size_t(pos) >= size_t(fp)) ? (size_t(pos) - size_t(fp))
                                                              : (size_t(fp) - size_t(pos));
                    m.record_copy(total_len, dist, false);
                }
                return;
            }
        } else {
            if (is_ready(j)) {
                if (total_len <= H) {
                    if constexpr (H == 8) {
                        uint64_t v = slot8[j];
                        memcpy(out + pos, &v, total_len);
                    } else {
                        memcpy(out + pos, &slot16[size_t(j) * 2], total_len);
                    }
                    if constexpr (STATS) {
                        m.rule_inline_hits++;
                        m.bytes_inline += total_len;
                    }
                    return;
                } else {
                    uint32_t fp = (H == 8) ? uint32_t(slot8[j]) : uint32_t(slot16[size_t(j) * 2]);
                    memcpy(out + pos, out + fp, total_len);
                    if constexpr (STATS) {
                        m.rule_memcpy_hits++;
                        size_t dist = (size_t(pos) >= size_t(fp)) ? (size_t(pos) - size_t(fp))
                                                                  : (size_t(fp) - size_t(pos));
                        m.record_copy(total_len, dist, false);
                    }
                    return;
                }
            }
        }

        if constexpr (STATS)
            m.rule_first_expansions++;

        eval_b_leg(rule.up, out, pos);
        eval_f_leg(rule.down, out, pos + total_len);

        if constexpr (H == 0) {
            pos_only[j] = uint32_t(pos);
        } else {
            if (total_len <= H) {
                if constexpr (H == 8) {
                    uint64_t v = 0;
                    memcpy(&v, out + pos, total_len);
                    slot8[j] = v;
                } else {
                    uint64_t v[2] = {0, 0};
                    memcpy(v, out + pos, total_len);
                    slot16[size_t(j) * 2] = v[0];
                    slot16[size_t(j) * 2 + 1] = v[1];
                }
            } else {
                if constexpr (H == 8) {
                    slot8[j] = uint64_t(uint32_t(pos));
                } else {
                    slot16[size_t(j) * 2] = uint64_t(uint32_t(pos));
                }
            }
            set_ready(j);
        }
    }
};

// Standard bzip2 CRC-32 (MSB-first polynomial 0x04C11DB7) for independent verification
inline uint32_t bzip2_crc32(const Byte *data, size_t n) {
    static uint32_t table[256] = {};
    static bool init = false;
    if (!init) {
        for (uint32_t i = 0; i < 256; i++) {
            uint32_t c = i << 24;
            for (int b = 0; b < 8; b++)
                c = (c & 0x80000000u) ? ((c << 1) ^ 0x04C11DB7u) : (c << 1);
            table[i] = c;
        }
        init = true;
    }
    uint32_t crc = 0xFFFFFFFFu;
    for (size_t i = 0; i < n; i++)
        crc = (crc << 8) ^ table[((crc >> 24) ^ data[i]) & 0xFFu];
    return ~crc;
}

} // namespace calculus

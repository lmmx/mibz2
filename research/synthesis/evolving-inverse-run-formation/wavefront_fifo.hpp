#pragma once
// Exact X-Order (MTF/RLE2 Arrival-Order) Evolving Inverse via 256 Mutually-Exclusive Signed FIFO Queues.
// Investigation: grothendieckian-synthesis--evolving-inverse-run-formation
//
// Given bucket offsets C[0..256] (with C[256] = n) and runs (a_k, w_k) arriving strictly in X-order:
//   - Zero sorting of runs
//   - Zero predecessor search trees or bitmap probes
//   - Zero Y-order array materialization
//   - Each bucket b in 0..255 holds at most ONE active FIFO queue (either MODE_X: open X-entrances,
//     or MODE_Y: open Y-exits, NEVER both simultaneously).
//   - Every run piece (split at most once per bucket boundary C[b] and at orig_ptr p) performs
//     only O(1) head pops, O(1) in-place doubly-linked partner splits, O(1) tail pushes, and
//     O(1)-per-band division on self-feedback (a == b*).

#include "../../foundations/two-stacks/data.hpp"

namespace wavefront {

struct WordNode {
    int left = 0;      // word id (0 = empty, 1..256 = single byte id-1, >=257 = internal node)
    int right = 0;     // if right < 0: repeat node of byte (~right) repeated `left` times
    int len = 0;
};

struct WordBook {
    vector<WordNode> nodes;
    WordBook() {
        nodes.resize(257);
        nodes[0] = {0, 0, 0};
        for (int c = 0; c < 256; c++) nodes[c + 1] = {0, ~c, 1};
    }
    int len(int id) const { return nodes[id].len; }
    int lit(Byte c) const { return int(c) + 1; }
    int rep(Byte c, int k) {
        assert(k >= 0);
        if (k == 0) return 0;
        if (k == 1) return int(c) + 1;
        int id = int(nodes.size());
        nodes.push_back({k, ~int(c), k});
        return id;
    }
    int cat(int a, int b) {
        if (a == 0) return b;
        if (b == 0) return a;
        int id = int(nodes.size());
        nodes.push_back({a, b, nodes[a].len + nodes[b].len});
        return id;
    }
    int cat3(int a, int m, int b) { return cat(cat(a, m), b); }

    // Iterative spelling into `out` (avoids recursion depth issues on long chains).
    void spell(int id, Byte *out) const {
        if (id == 0) return;
        vector<int> st;
        st.push_back(id);
        int pos = 0;
        while (!st.empty()) {
            int cur = st.back();
            st.pop_back();
            if (cur == 0) continue;
            if (cur <= 256) {
                out[pos++] = Byte(cur - 1);
                continue;
            }
            auto nd = nodes[cur];
            if (nd.right < 0) {
                Byte ch = Byte(~nd.right);
                memset(out + pos, ch, size_t(nd.left));
                pos += nd.left;
            } else {
                st.push_back(nd.right);
                st.push_back(nd.left);
            }
        }
        assert(pos == nodes[id].len);
    }
};

struct Report {
    int ext_in;   // external input rank (Y-side port)
    int ext_out;  // external output rank (X-side port)
    int w;
    int word;
};

struct Stats {
    long long pieces = 0;          // run pieces after bucket-boundary and mark splits
    long long bkt_splits = 0;      // splits strictly caused by crossing C[b]
    long long internal_strips = 0; // disclosed internal strip pieces (w > threshold)
    long long external_ports = 0;  // retained external pieces (w <= threshold or mark)
    long long joins = 0;           // total zip/bind/rotation iterations
    long long internal_joins = 0;  // zip/rotation iterations on disclosed internal strips only
    long long partner_splits = 0;  // O(1) in-place band splits
    long long self_fb_strips = 0;  // internal strips with a == b*
    long long self_fb_divs = 0;    // times O(1) lap division fired (rem >= q)
    long long self_fb_laps = 0;    // total full laps folded by division
    long long closed_cycles = 0;   // internal closed-cycle slots dropped
    long long reports = 0;         // external-to-external completed bands
    long long report_volume = 0;   // sum of word lengths of emitted reports (excluding reuse)
    long long peak_live_bands = 0; // peak simultaneous active bands across all 256 queues
    long long peak_queue_mass = 0; // peak sum of Q[b].total_w across all 256 queues
    long long grammar_nodes = 0;   // non-literal WordBook nodes created
};

struct Band {
    int w = 0;
    int word = 0;
    // Left end (entrance): either external input port (l_ext=true) or in Q[l_bkt] (MODE_X)
    bool l_ext = false;
    int l_bkt = -1; // bucket if !l_ext, else ext_in address
    int l_prev = -1, l_next = -1;
    // Right end (exit): either external output port (r_ext=true) or in Q[r_bkt] (MODE_Y)
    bool r_ext = false;
    int r_bkt = -1; // bucket if !r_ext, else ext_out address
    int r_prev = -1, r_next = -1;
    bool alive = false;
};

enum QueueMode : int { Q_EMPTY = 0, Q_X = 1, Q_Y = -1 };

struct Queue {
    int head = -1, tail = -1;
    int mode = Q_EMPTY;
    int total_w = 0;
};

struct Solver {
    WordBook book;
    vector<Band> pool;
    vector<int> free_ids;
    array<Queue, 256> Q;
    vector<Report> output;
    Stats stats;
    long long live_bands = 0;
    long long total_queue_mass = 0;

    int alloc_band() {
        int id;
        if (!free_ids.empty()) {
            id = free_ids.back();
            free_ids.pop_back();
            pool[id] = Band{};
        } else {
            id = int(pool.size());
            pool.push_back(Band{});
        }
        pool[id].alive = true;
        live_bands++;
        if (live_bands > stats.peak_live_bands) stats.peak_live_bands = live_bands;
        return id;
    }

    void free_band(int id) {
        assert(pool[id].alive);
        pool[id].alive = false;
        live_bands--;
        free_ids.push_back(id);
    }

    int &prev_of(int id, int mode) { return mode == Q_X ? pool[id].l_prev : pool[id].r_prev; }
    int &next_of(int id, int mode) { return mode == Q_X ? pool[id].l_next : pool[id].r_next; }
    int &bkt_of(int id, int mode) { return mode == Q_X ? pool[id].l_bkt : pool[id].r_bkt; }
    bool &ext_of(int id, int mode) { return mode == Q_X ? pool[id].l_ext : pool[id].r_ext; }

    void push_back(int b, int mode, int id) {
        assert(mode == Q_X || mode == Q_Y);
        assert(pool[id].alive && pool[id].w > 0);
        auto &q = Q[b];
        assert(q.mode == Q_EMPTY || q.mode == mode);
        ext_of(id, mode) = false;
        bkt_of(id, mode) = b;
        prev_of(id, mode) = q.tail;
        next_of(id, mode) = -1;
        if (q.tail >= 0) next_of(q.tail, mode) = id;
        else q.head = id;
        q.tail = id;
        q.mode = mode;
        q.total_w += pool[id].w;
        total_queue_mass += pool[id].w;
        if (total_queue_mass > stats.peak_queue_mass) stats.peak_queue_mass = total_queue_mass;
    }

    void unlink_from_queue(int b, int mode, int id) {
        auto &q = Q[b];
        assert(q.mode == mode && !ext_of(id, mode) && bkt_of(id, mode) == b);
        int pr = prev_of(id, mode), nx = next_of(id, mode);
        if (pr >= 0) next_of(pr, mode) = nx;
        else q.head = nx;
        if (nx >= 0) prev_of(nx, mode) = pr;
        else q.tail = pr;
        prev_of(id, mode) = next_of(id, mode) = -1;
        q.total_w -= pool[id].w;
        total_queue_mass -= pool[id].w;
        if (q.head < 0) {
            assert(q.tail < 0 && q.total_w == 0);
            q.mode = Q_EMPTY;
        }
    }

    void insert_after_in_queue(int b, int mode, int after_id, int new_id) {
        auto &q = Q[b];
        assert(q.mode == mode && !ext_of(after_id, mode) && bkt_of(after_id, mode) == b);
        int nx = next_of(after_id, mode);
        ext_of(new_id, mode) = false;
        bkt_of(new_id, mode) = b;
        prev_of(new_id, mode) = after_id;
        next_of(new_id, mode) = nx;
        next_of(after_id, mode) = new_id;
        if (nx >= 0) prev_of(nx, mode) = new_id;
        else q.tail = new_id;
        // Caller adjusts total_w (when splitting, sum of widths in other queue is unchanged!)
    }

    void replace_in_queue(int b, int mode, int old_id, int new_id) {
        auto &q = Q[b];
        assert(q.mode == mode && !ext_of(old_id, mode) && bkt_of(old_id, mode) == b);
        int pr = prev_of(old_id, mode), nx = next_of(old_id, mode);
        ext_of(new_id, mode) = false;
        bkt_of(new_id, mode) = b;
        prev_of(new_id, mode) = pr;
        next_of(new_id, mode) = nx;
        if (pr >= 0) next_of(pr, mode) = new_id;
        else q.head = new_id;
        if (nx >= 0) prev_of(nx, mode) = new_id;
        else q.tail = new_id;
        prev_of(old_id, mode) = next_of(old_id, mode) = -1;
        // Width of new_id == width of old_id, so total_w unchanged.
    }

    // Pop exact prefix of width `delta` from the head of Q[b] (must have mode == expected_mode
    // and head.w >= delta). If delta < head.w, splits head in place (O(1) on both ends!),
    // leaving suffix at the head of Q[b] and returning the detached-on-`mode` prefix band id.
    int take_front(int b, int expected_mode, int delta) {
        auto &q = Q[b];
        assert(q.mode == expected_mode && q.head >= 0);
        int id = q.head;
        assert(delta > 0 && delta <= pool[id].w);
        if (delta == pool[id].w) {
            unlink_from_queue(b, expected_mode, id);
            return id;
        }
        // Split `id` into prefix (width delta, detached from Q[b]) and suffix (width w-delta, stays at Q[b].head)
        stats.partner_splits++;
        int suf = alloc_band();
        int rem_w = pool[id].w - delta;
        pool[suf].w = rem_w;
        pool[suf].word = pool[id].word;
        pool[id].w = delta;

        // On active side (`expected_mode`): replace `id` at head of Q[b] with `suf`, decreasing total_w by delta.
        int nx = next_of(id, expected_mode);
        ext_of(suf, expected_mode) = false;
        bkt_of(suf, expected_mode) = b;
        prev_of(suf, expected_mode) = -1;
        next_of(suf, expected_mode) = nx;
        q.head = suf;
        if (nx >= 0) prev_of(nx, expected_mode) = suf;
        else q.tail = suf;
        prev_of(id, expected_mode) = next_of(id, expected_mode) = -1;
        q.total_w -= delta;
        total_queue_mass -= delta;

        // On partner side (`other_mode`):
        int other_mode = -expected_mode;
        if (ext_of(id, other_mode)) {
            ext_of(suf, other_mode) = true;
            bkt_of(suf, other_mode) = bkt_of(id, other_mode) + delta;
        } else {
            int ob = bkt_of(id, other_mode);
            insert_after_in_queue(ob, other_mode, id, suf);
        }
        return id;
    }

    void emit_report(int ext_in, int ext_out, int w, int word) {
        assert(w > 0 && word > 0);
        output.push_back({ext_in, ext_out, w, word});
        stats.reports++;
        stats.report_volume += book.len(word);
    }

    // Step 1a for a retained external output port `[ext_out, ext_out + w)` sitting in F-bucket `b_star`:
    void process_ext_out(int b_star, int ext_out, int w) {
        int rem = w, cur_out = ext_out;
        while (rem > 0 && Q[b_star].mode == Q_Y && Q[b_star].total_w > 0) {
            int delta = min(rem, pool[Q[b_star].head].w);
            int u = take_front(b_star, Q_Y, delta);
            stats.joins++;
            if (pool[u].l_ext) {
                emit_report(pool[u].l_bkt, cur_out, delta, pool[u].word);
                free_band(u);
            } else {
                pool[u].r_ext = true;
                pool[u].r_bkt = cur_out;
                pool[u].r_prev = pool[u].r_next = -1;
            }
            cur_out += delta;
            rem -= delta;
        }
        if (rem > 0) {
            if (Q[b_star].mode == Q_X && Q[b_star].tail >= 0) {
                int tl = Q[b_star].tail;
                if (pool[tl].r_ext && pool[tl].word == 0 && pool[tl].r_bkt + pool[tl].w == cur_out) {
                    pool[tl].w += rem;
                    Q[b_star].total_w += rem;
                    total_queue_mass += rem;
                    if (total_queue_mass > stats.peak_queue_mass) stats.peak_queue_mass = total_queue_mass;
                    return;
                }
            }
            int id = alloc_band();
            pool[id].w = rem;
            pool[id].word = 0; // empty suffix word
            pool[id].r_ext = true;
            pool[id].r_bkt = cur_out;
            push_back(b_star, Q_X, id);
        }
    }

    // Step 1b for a retained external input port `[ext_in, ext_in + w)` carrying letter `a` in bucket `a`:
    void process_ext_in(int a, int ext_in, int w) {
        int rem = w, cur_in = ext_in;
        int lit_a = book.lit(Byte(a));
        while (rem > 0 && Q[a].mode == Q_X && Q[a].total_w > 0) {
            int delta = min(rem, pool[Q[a].head].w);
            int v = take_front(a, Q_X, delta);
            stats.joins++;
            int new_word = book.cat(lit_a, pool[v].word);
            if (pool[v].r_ext) {
                emit_report(cur_in, pool[v].r_bkt, delta, new_word);
                free_band(v);
            } else {
                pool[v].word = new_word;
                pool[v].l_ext = true;
                pool[v].l_bkt = cur_in;
                pool[v].l_prev = pool[v].l_next = -1;
            }
            cur_in += delta;
            rem -= delta;
        }
        if (rem > 0) {
            if (Q[a].mode == Q_Y && Q[a].tail >= 0) {
                int tl = Q[a].tail;
                if (pool[tl].l_ext && pool[tl].word == lit_a && pool[tl].l_bkt + pool[tl].w == cur_in) {
                    pool[tl].w += rem;
                    Q[a].total_w += rem;
                    total_queue_mass += rem;
                    if (total_queue_mass > stats.peak_queue_mass) stats.peak_queue_mass = total_queue_mass;
                    return;
                }
            }
            int id = alloc_band();
            pool[id].w = rem;
            pool[id].word = lit_a;
            pool[id].l_ext = true;
            pool[id].l_bkt = cur_in;
            push_back(a, Q_Y, id);
        }
    }

    // Process an internal disclosed strip of width `w` from F-bucket `b_star` to bucket `a` (letter `a`).
    void process_internal(int b_star, int a, int w) {
        stats.internal_strips++;
        int lit_a = book.lit(Byte(a));
        int rem = w;

        if (b_star == a) {
            stats.self_fb_strips++;
            if (Q[a].mode == Q_EMPTY) {
                // Fixed-point closed self-loop (x == y); drop completely.
                stats.closed_cycles += rem;
                return;
            }
            int mode = Q[a].mode; // either Q_Y (append a) or Q_X (prepend a)
            int q = Q[a].total_w;
            assert(q > 0);
            if (rem >= q) {
                int k = rem / q;
                stats.self_fb_divs++;
                stats.self_fb_laps += k;
                int rep_ak = book.rep(Byte(a), k);
                for (int id = Q[a].head; id >= 0; id = next_of(id, mode)) {
                    pool[id].word = (mode == Q_Y) ? book.cat(pool[id].word, rep_ak)
                                                  : book.cat(rep_ak, pool[id].word);
                    stats.joins++;
                    stats.internal_joins++;
                }
                rem %= q;
            }
            while (rem > 0) {
                int delta = min(rem, pool[Q[a].head].w);
                int id = take_front(a, mode, delta);
                pool[id].word = (mode == Q_Y) ? book.cat(pool[id].word, lit_a)
                                              : book.cat(lit_a, pool[id].word);
                push_back(a, mode, id);
                stats.joins++;
                stats.internal_joins++;
                rem -= delta;
            }
            return;
        }

        // General case: b_star != a
        while (rem > 0) {
            bool has_u = (Q[b_star].mode == Q_Y && Q[b_star].total_w > 0);
            bool has_v = (Q[a].mode == Q_X && Q[a].total_w > 0);
            if (has_u && has_v) {
                int hu = Q[b_star].head;
                int hv = Q[a].head;
                if (hu == hv) {
                    // Self-closing internal cycle!
                    int delta = min(rem, pool[hu].w);
                    int u = take_front(b_star, Q_Y, delta);
                    // Because `u` was also at the head of Q[a] (and splitting inserted suf after u in Q[a]),
                    // `u` is still at the head of Q[a] with exact width `delta`!
                    assert(Q[a].head == u && pool[u].w == delta);
                    unlink_from_queue(a, Q_X, u);
                    free_band(u);
                    stats.closed_cycles += delta;
                    stats.joins++;
                    stats.internal_joins++;
                    rem -= delta;
                } else {
                    int delta = min({rem, pool[hu].w, pool[hv].w});
                    int u = take_front(b_star, Q_Y, delta);
                    int v = take_front(a, Q_X, delta);
                    assert(u != v && pool[u].w == delta && pool[v].w == delta);
                    int new_word = book.cat3(pool[u].word, lit_a, pool[v].word);
                    stats.joins++;
                    stats.internal_joins++;
                    if (pool[u].l_ext && pool[v].r_ext) {
                        emit_report(pool[u].l_bkt, pool[v].r_bkt, delta, new_word);
                        free_band(u);
                        free_band(v);
                    } else {
                        // Reuse `u` as the spliced band `M`, inheriting `v`'s right end!
                        pool[u].word = new_word;
                        if (pool[v].r_ext) {
                            pool[u].r_ext = true;
                            pool[u].r_bkt = pool[v].r_bkt;
                            pool[u].r_prev = pool[u].r_next = -1;
                        } else {
                            int rb = pool[v].r_bkt;
                            replace_in_queue(rb, Q_Y, v, u);
                        }
                        free_band(v);
                    }
                    rem -= delta;
                }
            } else if (has_u) {
                int delta = min(rem, pool[Q[b_star].head].w);
                int u = take_front(b_star, Q_Y, delta);
                pool[u].word = book.cat(pool[u].word, lit_a);
                push_back(a, Q_Y, u);
                stats.joins++;
                stats.internal_joins++;
                rem -= delta;
            } else if (has_v) {
                int delta = min(rem, pool[Q[a].head].w);
                int v = take_front(a, Q_X, delta);
                pool[v].word = book.cat(lit_a, pool[v].word);
                push_back(b_star, Q_X, v);
                stats.joins++;
                stats.internal_joins++;
                rem -= delta;
            } else {
                int m = alloc_band();
                pool[m].w = rem;
                pool[m].word = lit_a;
                push_back(b_star, Q_X, m);
                push_back(a, Q_Y, m);
                stats.joins++;
                stats.internal_joins++;
                rem = 0;
            }
        }
    }

    // Run full X-order wavefront disclosure on `runs` with marked row `p`, threshold `t`,
    // and known bucket bases `C[0..256]` (C[256] = n).
    // Returns `(terminal_rank_map, mark_ext_rank)` identical in semantics to `two-stacks/decode.cpp`.
    pair<vector<int>, int> solve(const vector<Run> &runs, int n, int p, int t,
                                 const array<int, 257> &C) {
        // Compute external port rank mapping on the fly (only for retained slots, i.e., w <= t or p):
        //   ext_out rank = X-order index among retained slots (0..m-1)
        //   ext_in  rank = Y-order index among retained slots (0..m-1)
        // Note: ext_in rank within bucket `a` needs `thin_base[a]` (which is the retained-only bucket base!).
        // In t=0 (primary-only), there is ONLY ONE retained slot (p), so m=1, ext_out=0, ext_in=0!
        array<int, 257> thin_cnt = {};
        int x_scan = 0;
        for (auto [a, w] : runs) {
            bool is_ret = (w <= t);
            if (!is_ret && x_scan <= p && p < x_scan + w) {
                thin_cnt[a + 1] += 1;
            } else if (is_ret) {
                thin_cnt[a + 1] += w;
            }
            x_scan += w;
        }
        assert(x_scan == n);
        array<int, 257> thin_base = thin_cnt;
        partial_sum(thin_base.begin(), thin_base.end(), thin_base.begin());
        int m_ext = thin_base[256];
        assert(m_ext >= 1);

        vector<int> terminal(m_ext, -1); // maps ext_out rank -> ext_in rank
        array<int, 256> thin_cur = {};
        for (int c = 0; c < 256; c++) thin_cur[c] = thin_base[c];
        int ext_out_cur = 0;
        int mark_ext = -1;

        // Sweep runs strictly in X-order, advancing F-bucket pointer `b_star` monotonically!
        // Batch consecutive retained pieces within the same F-bucket `b_star` so external output
        // ports coalesce into maximal intervals before popping Q_Y[b_star]!
        int x = 0;
        int b_star = 0;
        while (b_star < 256 && C[b_star + 1] == 0) b_star++;

        int pending_b = -1, pending_out = 0, pending_w = 0;
        struct PendingIn { int a, in_r, w; };
        vector<PendingIn> pending_in;

        auto flush_retained = [&]() {
            if (pending_w == 0) return;
            process_ext_out(pending_b, pending_out, pending_w);
            for (auto [pa, pin, pw] : pending_in) {
                process_ext_in(pa, pin, pw);
            }
            pending_w = 0;
            pending_b = -1;
            pending_in.clear();
        };

        auto feed_piece = [&](int a, int w, bool retained) {
            if (w == 0) return;
            int rem = w;
            while (rem > 0) {
                while (b_star < 256 && x >= C[b_star + 1]) b_star++;
                assert(b_star < 256 && x >= C[b_star] && x < C[b_star + 1]);
                int cap = C[b_star + 1] - x;
                int take = min(rem, cap);
                if (take < rem) stats.bkt_splits++;
                stats.pieces++;
                if (retained) {
                    if (pending_w > 0 && pending_b != b_star) flush_retained();
                    stats.external_ports++;
                    int out_r = ext_out_cur;
                    int in_r = thin_cur[a];
                    if (x <= p && p < x + take) mark_ext = out_r + (p - x);
                    for (int i = 0; i < take; i++) terminal[out_r + i] = in_r + i;
                    if (pending_w == 0) {
                        pending_b = b_star;
                        pending_out = out_r;
                    }
                    pending_w += take;
                    if (!pending_in.empty() && pending_in.back().a == a &&
                        pending_in.back().in_r + pending_in.back().w == in_r) {
                        pending_in.back().w += take;
                    } else {
                        pending_in.push_back({a, in_r, take});
                    }
                    ext_out_cur += take;
                    thin_cur[a] += take;
                } else {
                    flush_retained();
                    process_internal(b_star, a, take);
                }
                x += take;
                rem -= take;
            }
        };

        for (auto [a, w] : runs) {
            if (w > t && x <= p && p < x + w) {
                int left_w = p - x;
                feed_piece(a, left_w, false);
                feed_piece(a, 1, true);
                feed_piece(a, w - 1 - left_w, false);
            } else {
                feed_piece(a, w, w <= t);
            }
        }
        flush_retained();
        assert(x == n && ext_out_cur == m_ext && mark_ext >= 0);

        // At EOB (x == n): EVERY single bucket MUST be completely empty!
        for (int c = 0; c < 256; c++) {
            assert(Q[c].mode == Q_EMPTY && Q[c].head < 0 && Q[c].total_w == 0);
        }
        assert(live_bands == 0 && total_queue_mass == 0);
        stats.grammar_nodes = static_cast<long long>(book.nodes.size()) - 257;
        return {move(terminal), mark_ext};
    }

    // Reconstruct pre-RLE1 inverse BWT text from `output` + `terminal` + `mark_ext`.
    vector<Byte> reconstruct(int n, const vector<int> &terminal, int mark_ext) const {
        int m = int(terminal.size());
        vector<pair<int, int>> step(m, {-1, 0});
        for (auto [ext_in, ext_out, w, word] : output) {
            for (int i = 0; i < w; i++) {
                assert(step[ext_in + i].second == 0);
                step[ext_in + i] = {ext_out + i, word};
            }
        }
        vector<Byte> s(n);
        int j = mark_ext, k = 0;
        do {
            auto [nx, wid] = step.at(terminal[j]);
            assert(wid > 0 && k + book.len(wid) <= n);
            book.spell(wid, s.data() + k);
            k += book.len(wid);
            j = nx;
        } while (j != mark_ext);
        assert(k > 0);
        for (int i = k; i < n; i++) s[i] = s[i - k];
        reverse(s.begin(), s.end());
        return s;
    }
};

} // namespace wavefront

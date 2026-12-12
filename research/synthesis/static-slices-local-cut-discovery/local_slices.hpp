#pragma once
#include "bzip_column.hpp"
#include <algorithm>
#include <array>
#include <cassert>
#include <chrono>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <numeric>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

namespace local_slices {

using std::vector;
using Bytes = vector<Byte>;
using U = std::uint64_t;

inline U low_mask(int k) { return (U(1) << k) - 1; }

enum class Arm {
    B0_Frozen,              // Exact bdf6d1ed baseline + per-site rank breakdown
    A1_LocalWatchOnly,      // B0 + monotone K-watched-gap L-side local discovery (K>=2 only)
    A2_CachedGlobal,        // B0 + cached (lu,fu) + twin + no redundant unsplit glue expose
    A3_LocalWatchCached,    // A1 + A2 + compact sparse watch-owner hash table
    A4_LocalWatchCompactDir,// A3 + compact hash-table Directory (replaces 7.2 MB dense id[n])
    A5_FWatchDense,         // Refined: F-side K-watched-gap local discovery + cached slices (dense owner)
    A6_FWatchSparse         // Refined: F-side K-watched-gap local discovery + cached slices (sparse owner)
};

inline const char* arm_name(Arm arm) {
    switch (arm) {
        case Arm::B0_Frozen: return "B0_frozen";
        case Arm::A1_LocalWatchOnly: return "A1_local_watch";
        case Arm::A2_CachedGlobal: return "A2_cached_global";
        case Arm::A3_LocalWatchCached: return "A3_local_cached";
        case Arm::A4_LocalWatchCompactDir: return "A4_local_compact_dir";
        case Arm::A5_FWatchDense: return "A5_fwatch_dense";
        case Arm::A6_FWatchSparse: return "A6_fwatch_sparse";
    }
    return "unknown";
}

inline bool uses_f_watch(Arm arm) {
    return arm == Arm::A5_FWatchDense || arm == Arm::A6_FWatchSparse;
}

inline bool uses_local_watch(Arm arm) {
    return arm == Arm::A1_LocalWatchOnly ||
           arm == Arm::A3_LocalWatchCached ||
           arm == Arm::A4_LocalWatchCompactDir ||
           uses_f_watch(arm);
}

inline bool uses_cached_slices(Arm arm) {
    return arm == Arm::A2_CachedGlobal ||
           arm == Arm::A3_LocalWatchCached ||
           arm == Arm::A4_LocalWatchCompactDir ||
           uses_f_watch(arm);
}

inline bool uses_sparse_watch_owner(Arm arm) {
    return arm == Arm::A3_LocalWatchCached ||
           arm == Arm::A4_LocalWatchCompactDir ||
           arm == Arm::A6_FWatchSparse;
}

inline bool uses_compact_dir(Arm arm) {
    return arm == Arm::A4_LocalWatchCompactDir;
}

struct Meter {
    // Core structural counts (comparable directly with bdf6d1ed)
    int initial = 0, vertices = 0, edges = 0, slots = 0;
    int joined = 0, paths = 0, price = 0;
    int waves = 0, retry = 0, test = 0, propose = 0, again = 0, multi = 0;
    int common = 0, scans = 0, finds = 0, probes = 0, peak = 0;
    int rank = 0;

    // Fine-grained rank attribution
    int rank_coincide = 0, rank_expose = 0, rank_first = 0, rank_trace = 0, rank_open = 0;
    int single_strip_trace_hits = 0;

    // Smooth width breakdown (k=1 vs k>=2, w==1 vs w>1)
    int smooth_k1 = 0, smooth_k2p_w1 = 0, smooth_k2p_wgt1 = 0;

    // Local-witness accounting (A1, A3, A4)
    int watch_insert = 0, watch_remove = 0, watch_hits = 0;
    int watch_range_calls = 0, watch_range_empty = 0, watch_range_probes = 0;
    int wake_pops = 0, wake_cut = 0, wake_repark = 0;
    int advance_finds = 0, open_finds = 0;
    int live_watches = 0, peak_watches = 0;
    int live_vertices_peak = 0;

    // Compact hash table accounting (A3 watch map, A4 dir map)
    int watch_map_probes = 0;
    int dir_map_probes = 0;
    size_t peak_dir_bytes = 0;
    size_t peak_watch_bytes = 0;
};

struct Rule {
    int first, rest, len;
};

struct Book {
    vector<Rule> rules;
    Book() {
        rules.reserve(4096);
        rules.push_back({0, 0, 0});
        for (int i = 0; i < 256; ++i) rules.push_back({i, -1, 1});
    }
    int pair(int a, int b) {
        if (!b) return a;
        rules.push_back({a, b, rules[a].len + rules[b].len});
        return int(rules.size()) - 1;
    }
    int len(int w) const { return rules[w].len; }
    void spell(int w, Bytes& z) const {
        vector<int> stack;
        stack.reserve(1024);
        stack.push_back(w);
        while (!stack.empty()) {
            int i = stack.back();
            stack.pop_back();
            if (i <= 256) {
                assert(i > 0);
                z.push_back(Byte(i - 1));
                continue;
            }
            auto v = rules[i];
            stack.push_back(v.rest);
            stack.push_back(v.first);
        }
    }
};

struct Strip {
    int x, other, twin;
};

struct Axis {
    vector<Strip> list;
    vector<U> bits;
    vector<int> base;

    int rank(int x) const {
        return base[x >> 6] + __builtin_popcountll(bits[x >> 6] & low_mask(x & 63));
    }
    int index(int x) const {
        return rank(x + 1) - 1;
    }
    bool cut(int x) const {
        return (bits[x >> 6] >> (x & 63)) & 1;
    }
    int project(int x) const {
        auto a = list[index(x)];
        return x + a.other - a.x;
    }
    void make(int n) {
        bits.assign((n >> 6) + 1, 0);
        int z = -1;
        for (auto e : list) {
            assert(e.x > z);
            bits[e.x >> 6] |= U(1) << (e.x & 63);
            z = e.x;
        }
        base.clear();
        base.reserve(bits.size());
        int p = 0;
        for (auto u : bits) {
            base.push_back(p);
            p += __builtin_popcountll(u);
        }
        assert(p == int(list.size()));
        list.push_back({n, n, int(list.size())});
    }
};

struct Vertex {
    int l, f, w, word;
    int lu, fu;
    int at(int s) const { return s ? f : l; }
    int idx(int s) const { return s ? fu : lu; }
};

struct Initial {
    Axis a[2];
    vector<Vertex> v;
    int n = 0, p = 0;

    explicit Initial(const Column& c) : n(c.n), p(c.primary) {
        std::array<int, 256> sym_count{};
        for (auto r : c.runs) sym_count[r.symbol] += r.len;

        std::array<int, 256> sym_to_bucket;
        sym_to_bucket.fill(-1);
        vector<int> b{0}, values;
        for (int s = 0; s < 256; ++s) {
            if (sym_count[s] > 0) {
                sym_to_bucket[s] = int(values.size());
                values.push_back(1 + s);
                b.push_back(b.back() + sym_count[s]);
            }
        }
        assert(b.back() == n);
        int nb = int(values.size());
        vector<int> count(nb + 1, 0);
        auto y = b;
        vector<int> init_lu(nb, -1);

        int i = 0, h = 0;
        vector<int> id;
        id.reserve(c.runs.size() + nb + 2);
        a[0].list.reserve(c.runs.size() + nb + 2);

        for (auto r : c.runs) {
            int sym = sym_to_bucket[r.symbol];
            int rem = r.len;
            while (rem) {
                while (b[h + 1] <= i) ++h;
                if (i == b[h]) init_lu[h] = int(a[0].list.size());
                int k = std::min(rem, b[h + 1] - i);
                if (i == p) k = 1;
                else if (i < p) k = std::min(k, p - i);
                a[0].list.push_back({i, y[sym], -1});
                ++count[sym + 1];
                id.push_back(sym);
                i += k;
                y[sym] += k;
                rem -= k;
            }
        }
        assert(i == n);
        std::partial_sum(count.begin(), count.end(), count.begin());
        vector<int> init_fu(count.begin(), count.begin() + nb);

        a[1].list.resize(a[0].list.size());
        for (int k = 0; k < int(a[0].list.size()); ++k) {
            int cidx = id[k];
            int fidx = count[cidx]++;
            auto e = a[0].list[k];
            a[1].list[fidx] = {e.other, e.x, k};
            a[0].list[k].twin = fidx;
        }
        for (auto& s : a) s.make(n);

        v.reserve(nb);
        for (int j = 0; j < nb; ++j) {
            assert(init_lu[j] >= 0 && a[0].list[init_lu[j]].x == b[j]);
            assert(a[1].list[init_fu[j]].x == b[j]);
            v.push_back({b[j], b[j], b[j + 1] - b[j], values[j], init_lu[j], init_fu[j]});
        }
    }
};

// Open-addressed integer->int hash table with backward-shift deletion (zero tombstones).
struct IntMap {
    struct Entry {
        int key = -1;
        int val = -1;
    };
    vector<Entry> tab;
    int mask = 0;
    int size = 0;

    static inline uint32_t hash_u32(uint32_t x) {
        x ^= x >> 16;
        x *= 0x7feb352dU;
        x ^= x >> 15;
        x *= 0x846ca68bU;
        x ^= x >> 16;
        return x;
    }

    explicit IntMap(int init_cap = 64) {
        int cap = 64;
        while (cap < init_cap) cap <<= 1;
        tab.assign(cap, {-1, -1});
        mask = cap - 1;
    }

    size_t bytes() const { return tab.size() * sizeof(Entry); }

    void grow() {
        int ncap = int(tab.size()) * 2;
        vector<Entry> old = std::move(tab);
        tab.assign(ncap, {-1, -1});
        mask = ncap - 1;
        size = 0;
        for (auto e : old) {
            if (e.key >= 0) {
                int dummy = 0;
                set(e.key, e.val, dummy);
            }
        }
    }

    void set(int k, int v, int& probes) {
        if ((size + 1) * 10 >= int(tab.size()) * 7) grow();
        int idx = int(hash_u32(uint32_t(k)) & uint32_t(mask));
        for (;;) {
            ++probes;
            if (tab[idx].key == -1) {
                tab[idx] = {k, v};
                ++size;
                return;
            }
            if (tab[idx].key == k) {
                tab[idx].val = v;
                return;
            }
            idx = (idx + 1) & mask;
        }
    }

    int get(int k, int& probes) const {
        int idx = int(hash_u32(uint32_t(k)) & uint32_t(mask));
        for (;;) {
            ++probes;
            if (tab[idx].key == -1) return -1;
            if (tab[idx].key == k) return tab[idx].val;
            idx = (idx + 1) & mask;
        }
    }

    int erase_get(int k, int& probes) {
        int idx = int(hash_u32(uint32_t(k)) & uint32_t(mask));
        for (;;) {
            ++probes;
            if (tab[idx].key == -1) return -1;
            if (tab[idx].key == k) break;
            idx = (idx + 1) & mask;
        }
        int ret = tab[idx].val;
        --size;
        // Backward-shift deletion
        int hole = idx;
        int cur = (hole + 1) & mask;
        while (tab[cur].key != -1) {
            ++probes;
            int ideal = int(hash_u32(uint32_t(tab[cur].key)) & uint32_t(mask));
            // Check if ideal lies cyclically in (hole, cur]
            int dist_cur = (cur - ideal) & mask;
            int dist_hole = (hole - ideal) & mask;
            if (dist_hole < dist_cur) {
                tab[hole] = tab[cur];
                hole = cur;
            }
            cur = (cur + 1) & mask;
        }
        tab[hole] = {-1, -1};
        return ret;
    }
};

// Insert-only hierarchical 64-ary bitmap directory with selectable dense vs compact ID storage.
struct Directory {
    bool compact = false;
    vector<int> dense_id;
    IntMap sparse_id;
    vector<vector<U>> m;

    Directory(int n, bool is_compact, int init_hint = 1024)
        : compact(is_compact),
          dense_id(is_compact ? 0 : n, -1),
          sparse_id(is_compact ? std::max(64, init_hint) : 64) {
        for (int k = (n + 63) / 64;; k = (k + 63) / 64) {
            m.emplace_back(k, 0);
            if (k == 1) break;
        }
    }

    size_t mem_bytes() const {
        size_t s = 0;
        for (auto& lvl : m) s += lvl.size() * sizeof(U);
        if (compact) s += sparse_id.bytes();
        else s += dense_id.size() * sizeof(int);
        return s;
    }

    void add(int x, int i, Meter& b) {
        if (compact) {
            sparse_id.set(x, i, b.dir_map_probes);
        } else {
            dense_id[x] = i;
        }
        for (auto& z : m) {
            U& q = z[x >> 6];
            U old = q;
            q |= U(1) << (x & 63);
            if (old) break;
            x >>= 6;
        }
    }

    void update(int x, int i, Meter& b) {
        if (compact) {
            if (i < 0) sparse_id.erase_get(x, b.dir_map_probes);
            else sparse_id.set(x, i, b.dir_map_probes);
        } else {
            dense_id[x] = i;
        }
    }

    int get(int x, Meter& b) const {
        if (compact) return sparse_id.get(x, b.dir_map_probes);
        return dense_id[x];
    }

    int prev(int x, Meter& b) const {
        ++b.finds;
        int h = 0;
        for (;;) {
            ++b.probes;
            U v = m[h][x >> 6] & (UINT64_MAX >> (63 - (x & 63)));
            if (v) {
                x = (x & ~63) + 63 - __builtin_clzll(v);
                break;
            }
            x = (x >> 6) - 1;
            ++h;
            assert(x >= 0);
        }
        while (h--) {
            ++b.probes;
            x = x * 64 + 63 - __builtin_clzll(m[h][x]);
        }
        int res = get(x, b);
        assert(res >= 0);
        return res;
    }
};

// Dynamic coordinate-indexed 64-ary hierarchical bitmap for watched internal L-gaps.
struct WatchIndex {
    int n = 0;
    bool sparse_owner = false;
    vector<vector<U>> m;
    vector<int> dense_owner;
    IntMap sparse_map;

    WatchIndex(int n_, bool use_sparse, int hint = 1024)
        : n(n_),
          sparse_owner(use_sparse),
          dense_owner(use_sparse ? 0 : n_, -1),
          sparse_map(use_sparse ? std::max(64, hint) : 64) {
        if (n <= 0) return;
        for (int k = (n + 63) / 64;; k = (k + 63) / 64) {
            m.emplace_back(k, 0);
            if (k == 1) break;
        }
    }

    size_t mem_bytes() const {
        size_t s = 0;
        for (auto& lvl : m) s += lvl.size() * sizeof(U);
        if (sparse_owner) s += sparse_map.bytes();
        else s += dense_owner.size() * sizeof(int);
        return s;
    }

    void set(int x, int owner, Meter& b) {
        ++b.watch_insert;
        ++b.live_watches;
        if (b.live_watches > b.peak_watches) b.peak_watches = b.live_watches;
        if (sparse_owner) {
            sparse_map.set(x, owner, b.watch_map_probes);
        } else {
            assert(dense_owner[x] == -1);
            dense_owner[x] = owner;
        }
        for (auto& z : m) {
            U& q = z[x >> 6];
            U old = q;
            q |= U(1) << (x & 63);
            if (old) break;
            x >>= 6;
        }
    }

    void clear_bit(int x) {
        for (auto& z : m) {
            U& q = z[x >> 6];
            q &= ~(U(1) << (x & 63));
            if (q) break;
            x >>= 6;
        }
    }

    void remove(int x, Meter& b) {
        ++b.watch_remove;
        --b.live_watches;
        if (sparse_owner) {
            int got = sparse_map.erase_get(x, b.watch_map_probes);
            assert(got >= 0);
        } else {
            assert(dense_owner[x] >= 0);
            dense_owner[x] = -1;
        }
        clear_bit(x);
    }

    // Smallest watched coordinate >= pos, or n if none.
    int next_set(int pos, Meter& b) const {
        if (pos >= n) return n;
        int w = pos >> 6;
        int bit = pos & 63;
        ++b.watch_range_probes;
        U v = m[0][w] & (~U(0) << bit);
        if (v) return (w << 6) + __builtin_ctzll(v);

        int h = 0;
        int cur = w;
        while (true) {
            ++h;
            if (h >= int(m.size())) return n;
            int parent_w = cur >> 6;
            int child_bit = cur & 63;
            if (child_bit < 63) {
                ++b.watch_range_probes;
                U pv = m[h][parent_w] & (~U(0) << (child_bit + 1));
                if (pv) {
                    cur = (parent_w << 6) + __builtin_ctzll(pv);
                    break;
                }
            }
            cur = parent_w;
        }
        while (h--) {
            ++b.watch_range_probes;
            U cv = m[h][cur];
            assert(cv != 0);
            cur = (cur << 6) + __builtin_ctzll(cv);
        }
        return cur;
    }

    // Extract and remove all watched coordinates strictly inside (lo, hi).
    // Pushes (coord, owner) pairs into out.
    void extract_open(int lo, int hi, vector<std::pair<int, int>>& out, Meter& b) {
        out.clear();
        int a = lo + 1, end = hi - 1;
        if (a > end) return;
        ++b.watch_range_calls;

        int wa = a >> 6, wb = end >> 6;
        auto take_word = [&](int widx, U word) {
            while (word) {
                int bit = __builtin_ctzll(word);
                word &= word - 1;
                int x = (widx << 6) + bit;
                int owner;
                if (sparse_owner) {
                    owner = sparse_map.erase_get(x, b.watch_map_probes);
                } else {
                    owner = dense_owner[x];
                    dense_owner[x] = -1;
                }
                assert(owner >= 0);
                --b.live_watches;
                ++b.watch_remove;
                clear_bit(x);
                out.push_back({x, owner});
            }
        };

        if (wa == wb) {
            ++b.watch_range_probes;
            U mask = (~U(0) << (a & 63)) & (~U(0) >> (63 - (end & 63)));
            U word = m[0][wa] & mask;
            if (!word) {
                ++b.watch_range_empty;
                return;
            }
            take_word(wa, word);
            return;
        }
        if (wa + 1 == wb) {
            ++b.watch_range_probes;
            U w0 = m[0][wa] & (~U(0) << (a & 63));
            ++b.watch_range_probes;
            U w1 = m[0][wb] & (~U(0) >> (63 - (end & 63)));
            if (!(w0 | w1)) {
                ++b.watch_range_empty;
                return;
            }
            if (w0) take_word(wa, w0);
            if (w1) take_word(wb, w1);
            return;
        }

        // General multi-word range using hierarchical next_set
        int cur = a;
        while (cur <= end) {
            int x = next_set(cur, b);
            if (x > end) break;
            int owner;
            if (sparse_owner) {
                owner = sparse_map.erase_get(x, b.watch_map_probes);
            } else {
                owner = dense_owner[x];
                dense_owner[x] = -1;
            }
            assert(owner >= 0);
            --b.live_watches;
            ++b.watch_remove;
            clear_bit(x);
            out.push_back({x, owner});
            cur = x + 1;
        }
        if (out.empty()) ++b.watch_range_empty;
    }
};

struct Link {
    int l, f;
};

struct PathStep {
    int id, t, new_lu, new_fu;
};

// Inline fixed-capacity small vector with automatic heap fallback for arbitrary K > 6.
template <typename T, int N>
struct SmallVec {
    T buf[N]{};
    int sz = 0; // < 0 means data lives in heap
    vector<T> heap;

    bool on_heap() const { return sz < 0; }
    size_t size() const { return on_heap() ? heap.size() : size_t(sz); }
    bool empty() const { return size() == 0; }
    T& operator[](size_t i) { return on_heap() ? heap[i] : buf[i]; }
    const T& operator[](size_t i) const { return on_heap() ? heap[i] : buf[i]; }
    T& back() { return (*this)[size() - 1]; }
    const T& back() const { return (*this)[size() - 1]; }
    void push_back(T val) {
        if (on_heap()) {
            heap.push_back(val);
        } else if (sz < N) {
            buf[sz++] = val;
        } else {
            heap.assign(buf, buf + sz);
            heap.push_back(val);
            sz = -1;
        }
    }
    void erase_at(size_t idx) {
        if (on_heap()) {
            heap.erase(heap.begin() + idx);
        } else {
            for (int i = int(idx); i + 1 < sz; ++i) buf[i] = buf[i + 1];
            --sz;
        }
    }
};

struct HeadState {
    SmallVec<int, 6> g;    // exact contiguous prefix of live L-gap coordinates: g[0] == head
    SmallVec<int, 6> lu;   // immutable a[0] strip index for each g[r] (used when cached_slices)
    SmallVec<int, 6> y;    // F-exit coordinates paired with g[0..y.size()-1] (used when f_watch)
    SmallVec<int, 6> y_fu; // cached a[1] strip index for y[r] (-1 until projected or single-strip)
    bool alive = true;
    bool in_wake = false;
};

struct Network {
    const Initial& in;
    const Axis* a;
    Arm arm;
    bool local_watch;
    bool f_watch;
    bool cached_slices;
    bool compact_dir;

    Directory d[2];
    WatchIndex watches;
    vector<Vertex> v;
    Book words;
    Meter b;

    vector<Link> pending;
    vector<int> heads;          // global sweep mode (B0, A2)
    vector<int> head_lus;       // parallel strip index for heads in A2
    vector<PathStep> path;

    // Local watch mode (A1, A3, A4, A5, A6)
    vector<HeadState> hstate;
    vector<int> alive_heads;
    vector<int> wake;
    size_t wake_head = 0;
    vector<std::pair<int, int>> retired_buf;

    int p = 0;
    bool closed = false;

    Network(const Initial& u, Arm arm_)
        : in(u),
          a(u.a),
          arm(arm_),
          local_watch(uses_local_watch(arm_)),
          f_watch(uses_f_watch(arm_)),
          cached_slices(uses_cached_slices(arm_)),
          compact_dir(uses_compact_dir(arm_)),
          d{Directory(u.n, uses_compact_dir(arm_), int(u.a[0].list.size())),
            Directory(u.n, uses_compact_dir(arm_), int(u.a[0].list.size()))},
          watches(uses_local_watch(arm_) ? u.n : 0, uses_sparse_watch_owner(arm_), 2048),
          p(u.p) {
        b.initial = b.edges = int(a[0].list.size()) - 1;
        b.slots = in.n;
        v.reserve(b.initial * 2);
        for (auto e : u.v) start(e);
    }

    void track_mem() {
        size_t db = d[0].mem_bytes() + d[1].mem_bytes();
        if (db > b.peak_dir_bytes) b.peak_dir_bytes = db;
        if (local_watch) {
            size_t wb = watches.mem_bytes();
            if (wb > b.peak_watch_bytes) b.peak_watch_bytes = wb;
        }
    }

    int start(Vertex z) {
        int i = int(v.size());
        v.push_back(z);
        ++b.vertices;
        if (b.vertices > b.live_vertices_peak) b.live_vertices_peak = b.vertices;
        d[0].add(z.l, i, b);
        d[1].add(z.f, i, b);
        return i;
    }

    void push(int l, int f) {
        if (l == p) return;
        int i = d[0].get(l, b), j = d[1].get(f, b);
        if (i < 0 || j < 0 || v[i].w != v[j].w) return;
        pending.push_back({l, f});
        ++b.propose;
        b.peak = std::max(b.peak, int(pending.size()));
    }

    void expose(int i) {
        auto z = v[i];
        for (int s : {0, 1}) {
            auto& t = a[s];
            int x = z.at(s);
            int j;
            if (cached_slices) {
                j = z.idx(s);
                assert(j == t.index(x));
            } else {
                j = t.index(x);
                ++b.rank;
                ++b.rank_expose;
            }
            if (t.list[j + 1].x < x + z.w) continue;
            int y = x + t.list[j].other - t.list[j].x;
            if (s) push(y, x);
            else push(x, y);
        }
    }

    int separate(int i, int k, int new_lu = -1, int new_fu = -1) {
        auto z = v[i];
        assert(k > 0 && k < z.w);
        v[i].w = k;
        z.l += k;
        z.f += k;
        z.w -= k;
        z.lu = new_lu;
        z.fu = new_fu;
        return start(z);
    }

    // All common internal boundaries of a fresh product are price one.
    void coincide(int i, bool from_glue) {
        auto z = v[i];
        int x = z.l, y = z.f;
        int u, h;
        if (cached_slices) {
            u = z.lu + 1;
            h = z.fu + 1;
            assert(z.lu == a[0].index(x) && z.fu == a[1].index(y));
        } else {
            u = a[0].index(x) + 1;
            h = a[1].index(y) + 1;
            b.rank += 2;
            b.rank_coincide += 2;
        }
        int left = 0;
        bool did_split = false;
        for (;;) {
            int l = a[0].list[u].x - x;
            int f = a[1].list[h].x - y;
            if (l >= z.w || f >= z.w) break;
            ++b.scans;
            if (l < f) { ++u; continue; }
            if (f < l) { ++h; continue; }
            ++b.price;
            ++b.paths;
            ++b.common;
            did_split = true;
            int next = separate(i, l - left, u, h);
            expose(i);
            i = next;
            left = l;
            ++u;
            ++h;
        }
        // If from_glue and did_split == false, cached_slices skips redundant expose(i):
        // neither y.l nor x.f changed width or boundary, so any full match was already offered.
        if (!cached_slices || !from_glue || did_split) {
            expose(i);
        }
    }

    void glue(bool eager) {
        while (!pending.empty() && !closed) {
            auto e = pending.back();
            pending.pop_back();
            int i = d[0].get(e.l, b), j = d[1].get(e.f, b);
            if (i < 0 || j < 0 || v[i].w != v[j].w) {
                ++b.again;
                continue;
            }
            if (i == j) {
                closed = true;
                return;
            }
            auto x = v[i];
            auto& y = v[j];
            assert(x.l == e.l && y.f == e.f && a[0].project(x.l) == y.f);

            // In local watch mode (K>=2), retire all watched internal coordinates in the retired interval.
            if (local_watch && !eager && x.w > 1) {
                if (f_watch) {
                    // F-side watch: y's old F-interval (y.f, y.f+y.w) retires.
                    watches.extract_open(y.f, y.f + y.w, retired_buf, b);
                    for (auto [wy, hi] : retired_buf) {
                        ++b.watch_hits;
                        auto& hs = hstate[hi];
                        assert(hs.alive);
                        bool found = false;
                        for (size_t idx = 0; idx < hs.y.size(); ++idx) {
                            if (hs.y[idx] == wy) {
                                hs.y.erase_at(idx);
                                hs.y_fu.erase_at(idx);
                                if (idx + 1 < hs.g.size()) {
                                    hs.g.erase_at(idx + 1);
                                    hs.lu.erase_at(idx + 1);
                                }
                                found = true;
                                break;
                            }
                        }
                        assert(found);
                        if (!hs.in_wake) {
                            hs.in_wake = true;
                            wake.push_back(hi);
                        }
                    }
                } else {
                    // L-side watch: x's L-interval (x.l, x.l+x.w) retires.
                    watches.extract_open(x.l, x.l + x.w, retired_buf, b);
                    for (auto [wx, hi] : retired_buf) {
                        ++b.watch_hits;
                        auto& hs = hstate[hi];
                        assert(hs.alive);
                        bool found = false;
                        for (size_t idx = 1; idx < hs.g.size(); ++idx) {
                            if (hs.g[idx] == wx) {
                                hs.g.erase_at(idx);
                                if (cached_slices) hs.lu.erase_at(idx);
                                found = true;
                                break;
                            }
                        }
                        assert(found);
                        if (!hs.in_wake) {
                            hs.in_wake = true;
                            wake.push_back(hi);
                        }
                    }
                }
            }

            d[0].update(e.l, -1, b);
            d[1].update(e.f, -1, b);
            y.word = words.pair(y.word, x.word);
            y.f = x.f;
            y.fu = x.fu;
            d[1].update(y.f, j, b);
            v[i].w = 0;

            --b.edges;
            --b.vertices;
            b.slots -= y.w;
            ++b.joined;
            if (eager) ++b.smooth_k1;
            else if (y.w == 1) ++b.smooth_k2p_w1;
            else ++b.smooth_k2p_wgt1;

            if (eager) {
                coincide(j, true);
            } else if (!cached_slices) {
                expose(j);
            }
        }
    }

    void first() {
        for (int i = 0; i < int(in.v.size()); ++i) coincide(i, false);
        glue(true);
        for (auto z : v) {
            if (z.w > 1) {
                int u;
                if (cached_slices) {
                    u = z.lu + 1;
                    assert(z.lu == a[0].index(z.l));
                } else {
                    u = a[0].index(z.l) + 1;
                    ++b.rank;
                    ++b.rank_first;
                }
                while (a[0].list[u].x < z.l + z.w) {
                    if (local_watch) {
                        int hi = int(hstate.size());
                        HeadState hs;
                        hs.g.push_back(a[0].list[u].x);
                        if (cached_slices) {
                            hs.lu.push_back(u);
                        }
                        hstate.push_back(std::move(hs));
                        alive_heads.push_back(hi);
                    } else {
                        heads.push_back(a[0].list[u].x);
                        if (cached_slices) head_lus.push_back(u);
                    }
                    ++u;
                }
            }
        }
        int nh = local_watch ? int(alive_heads.size()) : int(heads.size());
        assert(closed || nh == b.edges - b.vertices);
        track_mem();
    }

    // ---- Global sweep mode (B0, A2) ----
    bool trace_global(int x, int x_lu, int k) {
        path.clear();
        int cur_lu = x_lu;
        for (int i = 1; i <= k; ++i) {
            int j = d[0].prev(x, b);
            auto z = v[j];
            int t = x - z.l;
            assert(0 < t && t < z.w);
            ++b.test;

            if (!cached_slices) {
                path.push_back({j, t, -1, -1});
                if (a[1].cut(z.f + t)) return true;
                if (i < k) {
                    x = a[1].project(z.f + t);
                    ++b.rank;
                    ++b.rank_trace;
                }
            } else {
                // Fast check: if z has only one F-strip, z.f+t cannot be an F-cut!
                bool single_f = (a[1].list[z.fu + 1].x >= z.f + z.w);
                if (single_f) {
                    ++b.single_strip_trace_hits;
                    path.push_back({j, t, cur_lu, z.fu});
                    if (i < k) {
                        auto& st = a[1].list[z.fu];
                        x = (z.f + t) + st.other - st.x;
                        cur_lu = st.twin;
                    }
                } else {
                    if (a[1].cut(z.f + t)) {
                        int fu_here = a[1].index(z.f + t);
                        ++b.rank;
                        ++b.rank_open;
                        path.push_back({j, t, cur_lu, fu_here});
                        return true;
                    }
                    if (i < k) {
                        int fu_here = a[1].index(z.f + t);
                        ++b.rank;
                        ++b.rank_trace;
                        auto& st = a[1].list[fu_here];
                        path.push_back({j, t, cur_lu, fu_here});
                        x = (z.f + t) + st.other - st.x;
                        cur_lu = st.twin;
                    } else {
                        path.push_back({j, t, cur_lu, -1});
                    }
                }
            }
        }
        return false;
    }

    void open_path() {
        ++b.paths;
        b.price += int(path.size());
        b.edges += int(path.size()) - 1;
        if (path.size() > 1) ++b.multi;
        // Different visits to the same vertex need not be consecutive: sort descending by t per id.
        for (int i = 0; i < int(path.size()); ++i) {
            for (int j = i + 1; j < int(path.size()); ++j) {
                if (path[i].id == path[j].id && path[j].t > path[i].t) {
                    std::swap(path[i], path[j]);
                }
            }
        }
        int old = int(v.size());
        for (auto& step : path) {
            int nlu = step.new_lu;
            int nfu = step.new_fu;
            if (cached_slices) {
                assert(nlu >= 0 && nlu == a[0].index(v[step.id].l + step.t));
                if (nfu < 0) {
                    auto z = v[step.id];
                    if (a[1].list[z.fu + 1].x >= z.f + z.w) {
                        nfu = z.fu;
                    } else {
                        nfu = a[1].index(z.f + step.t);
                        ++b.rank;
                        ++b.rank_open;
                    }
                }
                assert(nfu == a[1].index(v[step.id].f + step.t));
            }
            separate(step.id, step.t, nlu, nfu);
        }
        for (auto& step : path) expose(step.id);
        for (int j = old; j < int(v.size()); ++j) expose(j);
    }

    void sweep_global(int k) {
        for (;;) {
            int next = 0;
            bool did = false;
            ++b.waves;
            for (int idx = 0; idx < int(heads.size()); ++idx) {
                int x = heads[idx];
                int xlu = cached_slices ? head_lus[idx] : -1;
                if (trace_global(x, xlu, k)) {
                    open_path();
                    glue(false);
                    did = true;
                    if (closed) return;
                } else {
                    heads[next] = x;
                    if (cached_slices) head_lus[next] = xlu;
                    ++next;
                    ++b.retry;
                }
            }
            heads.resize(next);
            if (cached_slices) head_lus.resize(next);
            if (!did || !next) break;
        }
        assert(int(heads.size()) == b.edges - b.vertices);
        track_mem();
    }

    // ---- Local monotone K-watched-gap discovery (A1, A3, A4) ----
    void sweep_local(int k) {
        wake.clear();
        wake_head = 0;
        for (int hi : alive_heads) {
            auto& hs = hstate[hi];
            assert(hs.alive && !hs.in_wake);
            assert(int(hs.g.size()) <= k);
            hs.in_wake = true;
            wake.push_back(hi);
        }

        while (wake_head < wake.size() && !closed) {
            int hi = wake[wake_head++];
            auto& hs = hstate[hi];
            hs.in_wake = false;
            if (!hs.alive) continue;
            ++b.wake_pops;

            bool cut_now = false;
            int last_j = -1, last_t = -1, last_fu = -1;

            while (int(hs.g.size()) <= k) {
                int cur_x = hs.g.back();
                int j = d[0].prev(cur_x, b);
                ++b.advance_finds;
                auto z = v[j];
                int t = cur_x - z.l;
                assert(0 < t && t < z.w);
                ++b.test;

                if (!cached_slices) {
                    if (a[1].cut(z.f + t)) {
                        cut_now = true;
                        last_j = j;
                        last_t = t;
                        break;
                    }
                    int next_x = a[1].project(z.f + t);
                    ++b.rank;
                    ++b.rank_trace;
                    hs.g.push_back(next_x);
                    watches.set(next_x, hi, b);
                } else {
                    bool single_f = (a[1].list[z.fu + 1].x >= z.f + z.w);
                    if (single_f) {
                        ++b.single_strip_trace_hits;
                        auto& st = a[1].list[z.fu];
                        int next_x = (z.f + t) + st.other - st.x;
                        hs.g.push_back(next_x);
                        hs.lu.push_back(st.twin);
                        watches.set(next_x, hi, b);
                    } else if (a[1].cut(z.f + t)) {
                        cut_now = true;
                        last_j = j;
                        last_t = t;
                        last_fu = a[1].index(z.f + t);
                        ++b.rank;
                        ++b.rank_open;
                        break;
                    } else {
                        int fu_here = a[1].index(z.f + t);
                        ++b.rank;
                        ++b.rank_trace;
                        auto& st = a[1].list[fu_here];
                        int next_x = (z.f + t) + st.other - st.x;
                        hs.g.push_back(next_x);
                        hs.lu.push_back(st.twin);
                        watches.set(next_x, hi, b);
                    }
                }
            }

            if (cut_now) {
                ++b.wake_cut;
                hs.alive = false;
                // Remove all remaining watches on this path before opening.
                for (size_t r = 1; r < hs.g.size(); ++r) {
                    watches.remove(hs.g[r], b);
                }
                // Assemble exact live gaps for open_path():
                // r = 0..len-2 need d[0].prev; r = len-1 already resolved as (last_j, last_t).
                path.clear();
                size_t len = hs.g.size();
                for (size_t r = 0; r + 1 < len; ++r) {
                    int x = hs.g[r];
                    int j = d[0].prev(x, b);
                    ++b.open_finds;
                    auto z = v[j];
                    int t = x - z.l;
                    assert(0 < t && t < z.w);
                    int nlu = cached_slices ? hs.lu[r] : -1;
                    path.push_back({j, t, nlu, -1});
                }
                int last_lu = cached_slices ? hs.lu[len - 1] : -1;
                path.push_back({last_j, last_t, last_lu, last_fu});

                open_path();
                glue(false);
            } else {
                ++b.wake_repark;
                assert(int(hs.g.size()) == k + 1);
            }
        }

        // Compact alive_heads for the next budget k+1
        int next = 0;
        for (int hi : alive_heads) {
            if (hstate[hi].alive) alive_heads[next++] = hi;
        }
        alive_heads.resize(next);
        assert(closed || int(alive_heads.size()) == b.edges - b.vertices);
        track_mem();
    }

    // ---- Refined local F-side K-watched-gap discovery (A5, A6) ----
    // Watches the F-exit coordinates y[0..k-1] instead of L-entry coordinates g[1..k]:
    // avoids projecting y[k-1] -> g[k] when certifying length >= k+1, and caches y_fu[r]
    // so open_path() needs zero extra rank_open calls on r = 0..len-2.
    void sweep_f_watch(int k) {
        wake.clear();
        wake_head = 0;
        for (int hi : alive_heads) {
            auto& hs = hstate[hi];
            assert(hs.alive && !hs.in_wake);
            assert(int(hs.y.size()) < k);
            hs.in_wake = true;
            wake.push_back(hi);
        }

        while (wake_head < wake.size() && !closed) {
            int hi = wake[wake_head++];
            auto& hs = hstate[hi];
            hs.in_wake = false;
            if (!hs.alive) continue;
            ++b.wake_pops;

            bool cut_now = false;
            int last_j = -1, last_t = -1, last_fu = -1;

            while (int(hs.y.size()) < k) {
                if (hs.y.size() == hs.g.size()) {
                    // Project y.back() -> next_x only now that we must advance past it.
                    int wy = hs.y.back();
                    int wfu = hs.y_fu.back();
                    if (wfu < 0) {
                        wfu = a[1].index(wy);
                        ++b.rank;
                        ++b.rank_trace;
                        hs.y_fu.back() = wfu;
                    }
                    auto& st = a[1].list[wfu];
                    int next_x = wy + st.other - st.x;
                    hs.g.push_back(next_x);
                    hs.lu.push_back(st.twin);
                }
                assert(hs.y.size() + 1 == hs.g.size());
                int cur_x = hs.g.back();
                int j = d[0].prev(cur_x, b);
                ++b.advance_finds;
                auto z = v[j];
                int t = cur_x - z.l;
                assert(0 < t && t < z.w);
                ++b.test;

                int cur_y = z.f + t;
                bool single_f = (a[1].list[z.fu + 1].x >= z.f + z.w);
                if (single_f) {
                    ++b.single_strip_trace_hits;
                    hs.y.push_back(cur_y);
                    hs.y_fu.push_back(z.fu);
                    watches.set(cur_y, hi, b);
                } else if (a[1].cut(cur_y)) {
                    cut_now = true;
                    last_j = j;
                    last_t = t;
                    last_fu = a[1].index(cur_y);
                    ++b.rank;
                    ++b.rank_open;
                    break;
                } else {
                    hs.y.push_back(cur_y);
                    hs.y_fu.push_back(-1); // deferred: zero rank call unless projected later!
                    watches.set(cur_y, hi, b);
                }
            }

            if (cut_now) {
                ++b.wake_cut;
                hs.alive = false;
                for (size_t r = 0; r < hs.y.size(); ++r) {
                    watches.remove(hs.y[r], b);
                }
                path.clear();
                size_t len = hs.g.size();
                assert(hs.y.size() + 1 == len);
                for (size_t r = 0; r + 1 < len; ++r) {
                    int x = hs.g[r];
                    int j = d[0].prev(x, b);
                    ++b.open_finds;
                    auto z = v[j];
                    int t = x - z.l;
                    assert(0 < t && t < z.w);
                    assert(hs.y_fu[r] >= 0 && hs.y[r] == z.f + t);
                    path.push_back({j, t, hs.lu[r], hs.y_fu[r]});
                }
                path.push_back({last_j, last_t, hs.lu[len - 1], last_fu});

                open_path();
                glue(false);
            } else {
                ++b.wake_repark;
                assert(int(hs.y.size()) == k && int(hs.g.size()) == k);
            }
        }

        int next = 0;
        for (int hi : alive_heads) {
            if (hstate[hi].alive) alive_heads[next++] = hi;
        }
        alive_heads.resize(next);
        assert(closed || int(alive_heads.size()) == b.edges - b.vertices);
        track_mem();
    }

    void sweep(int k) {
        if (f_watch) sweep_f_watch(k);
        else if (local_watch) sweep_local(k);
        else sweep_global(k);
    }

    int root() const {
        if (b.slots != 1 || closed) return -1;
        Meter dummy;
        int i = d[0].get(p, dummy);
        assert(i >= 0 && v[i].w == 1);
        return v[i].word;
    }

    // Collect currently alive head coordinates (for audit()).
    vector<int> current_heads() const {
        if (!local_watch) return heads;
        vector<int> out;
        out.reserve(alive_heads.size());
        for (int hi : alive_heads) {
            assert(hstate[hi].alive);
            out.push_back(hstate[hi].g[0]);
        }
        return out;
    }
};

// ---- Evaluator handoff / SLP reuse census ----
struct SlpCensus {
    int total_rules = 0;          // non-terminal binary rules in Book
    int reachable_rules = 0;      // distinct non-terminals reachable from root
    int shared_rules = 0;         // reachable non-terminals with ref_count >= 2
    int once_rules = 0;           // reachable non-terminals with ref_count == 1
    long long dag_expansions = 0; // total non-terminal visits if expanded as tree (== n - 1)
    long long shared_bytes = 0;   // total emitted bytes coming from non-first visits to shared rules (reuse savings)
    int max_depth = 0;
    int max_refcount = 0;
};

inline SlpCensus analyze_slp(const Book& book, int root_id) {
    SlpCensus c;
    int R = int(book.rules.size());
    c.total_rules = std::max(0, R - 257);
    if (root_id <= 256) return c;

    // Topological bottom-up: rules[i] only references indices < i.
    vector<int> ref_in(R, 0);
    vector<int> reach(R, 0);
    reach[root_id] = 1;
    // Top-down reachability & parent reference counts (in the DAG, not expanded tree)
    for (int i = R - 1; i > 256; --i) {
        if (!reach[i]) continue;
        ++c.reachable_rules;
        int f = book.rules[i].first;
        int r = book.rules[i].rest;
        if (f > 256) { reach[f] = 1; ++ref_in[f]; }
        if (r > 256) { reach[r] = 1; ++ref_in[r]; }
    }

    // Top-down tree-occurrence multiplicity (capped to avoid overflow, though sum <= n)
    vector<long long> occ(R, 0);
    occ[root_id] = 1;
    for (int i = R - 1; i > 256; --i) {
        if (!occ[i]) continue;
        c.dag_expansions += occ[i];
        int f = book.rules[i].first;
        int r = book.rules[i].rest;
        if (f > 256) occ[f] += occ[i];
        if (r > 256) occ[r] += occ[i];
    }

    // Bottom-up depth
    vector<int> depth(R, 0);
    for (int i = 257; i < R; ++i) {
        if (!reach[i]) continue;
        depth[i] = 1 + std::max(depth[book.rules[i].first], depth[book.rules[i].rest]);
        if (depth[i] > c.max_depth) c.max_depth = depth[i];
        if (ref_in[i] >= 2) {
            ++c.shared_rules;
            if (ref_in[i] > c.max_refcount) c.max_refcount = ref_in[i];
        } else if (i != root_id) {
            ++c.once_rules;
        }
    }
    // Count root as once if not shared
    if (ref_in[root_id] < 2) ++c.once_rules;

    // Compute exact bytes emitted by maximal shared sub-DAGs without double-counting:
    // Mark nodes that are entered with occ >= 2; a node's "saved bytes" if memoized is
    // counted at maximal shared boundaries: top-down, if a child has occ >= 2, its
    // (occ - 1) extra evaluations are shared; better yet, count directly how many leaf
    // emissions happen inside nodes with occ >= 2 (i.e. unique bytes emitted if every
    // reachable rule were evaluated once vs full tree expansion).
    // Even cleaner: compute `first_visit_bytes` = number of leaf bytes if each reachable
    // node is expanded at most once? No, a DAG can be expanded in O(reachable_rules) grammar
    // symbols; to measure how much of the output stream is covered by repeated rules,
    // compute `shared_cover_bytes`: bytes emitted from any leaf that has at least one
    // ancestor with occ >= 2 (exact fraction of output covered by repeated SLP subwords!).
    vector<uint8_t> under_shared(R, 0);
    for (int i = R - 1; i > 256; --i) {
        if (!occ[i]) continue;
        if (occ[i] >= 2) under_shared[i] = 1;
        if (under_shared[i]) {
            int f = book.rules[i].first;
            int r = book.rules[i].rest;
            if (f > 256) under_shared[f] = 1;
            else c.shared_bytes += occ[i];
            if (r > 256) under_shared[r] = 1;
            else c.shared_bytes += occ[i];
        }
    }
    return c;
}

// ---- Utilities: RLE1 decode, CRC-32/BZIP2, dense oracle audit ----
inline Bytes finish_rle1(const Bytes& x) {
    Bytes b;
    b.reserve(x.size());
    int last = -1, k = 0;
    for (int a : x) {
        if (k == 4) {
            b.insert(b.end(), a, Byte(last));
            last = -1;
            k = 0;
        } else {
            k = (last == a) ? k + 1 : 1;
            last = a;
            b.push_back(Byte(a));
        }
    }
    assert(k != 4);
    return b;
}

inline uint32_t bzip2_crc(const Bytes& b) {
    static auto t = []() {
        std::array<uint32_t, 256> a{};
        for (uint32_t j = 0; j < 256; ++j) {
            uint32_t v = j << 24;
            for (int k = 0; k < 8; ++k) v = (v << 1) ^ ((v >> 31) * 0x04c11db7U);
            a[j] = v;
        }
        return a;
    }();
    uint32_t v = ~0u;
    for (Byte c : b) v = (v << 8) ^ t[(v >> 24) ^ c];
    return ~v;
}

struct DenseOracle {
    vector<int> psi;
    Bytes f;
    int period = 0;
    explicit DenseOracle(const Column& c) : psi(c.n), f(c.n) {
        for (auto t : c.runs) {
            for (int j = 0; j < t.len; ++j) {
                psi[t.dest + j] = t.source + j;
                f[t.dest + j] = Byte(t.symbol);
            }
        }
        int x = c.primary;
        do {
            ++period;
            x = psi[x];
        } while (x != c.primary);
    }
};

// Independent dense-oracle audit after any stage k.
inline void audit_stage(const Network& h, const Column& c, int depth) {
    auto& a = h.in.a[0];
    auto& f = h.in.a[1];
    int n = c.n;
    vector<int> l(n, -1), r(n, -1), edges(n, -1), y(n, -1);
    int m = 0, vc = 0, ec = 0, sum = 0;
    Meter dummy;

    for (int i = 0; i < int(h.v.size()); ++i) {
        auto z = h.v[i];
        if (!z.w) continue;
        ++vc;
        ++ec;
        if (h.cached_slices) {
            assert(z.lu == a.index(z.l));
            assert(z.fu == f.index(z.f));
        }
        for (int t = 0; t < z.w; ++t) {
            int u = z.l + t, q = z.f + t;
            assert(l[u] == -1 && r[q] == -1);
            l[u] = i;
            r[q] = i;
            ++m;
            ec += (t && a.cut(u));
        }
        assert(h.d[0].get(z.l, dummy) == i && h.d[1].get(z.f, dummy) == i);
        sum += h.words.len(z.word) * z.w;
    }
    assert(sum == n && vc == h.b.vertices && m == h.b.slots && ec == h.b.edges);

    for (int i = 0; i < n; ++i) {
        if (r[i] >= 0) {
            int t = f.project(i);
            assert(l[t] >= 0 && a.project(t) == i);
            auto x = h.v[r[i]], z = h.v[l[t]];
            assert((x.f == i || f.cut(i)) == (z.l == t || a.cut(t)));
            y[x.l + i - x.f] = t;
        }
    }

    // Verify every surviving head has length > depth AND (in local_watch mode) exact witness prefix!
    int gaps = 0;
    auto cur_heads = h.current_heads();
    for (int start : cur_heads) {
        int x = start, k = 0;
        assert(l[x] >= 0 && a.cut(x) && h.v[l[x]].l < x);
        while (true) {
            assert(edges[x] < 0);
            edges[x] = start;
            auto z = h.v[l[x]];
            assert(z.l < x);
            ++gaps;
            ++k;
            if (f.cut(z.f + x - z.l)) break;
            x = y[x];
        }
        assert(k > depth);
    }
    assert(gaps == m - vc);

    // Extra audit for local_watch: verify every alive HeadState holds exact contiguous prefix
    // and exact watch count matches live_watches!
    if (h.local_watch && depth >= 2) {
        int expected_watches = 0;
        for (int hi : h.alive_heads) {
            const auto& hs = h.hstate[hi];
            assert(hs.alive && !hs.in_wake);
            if (h.f_watch) {
                assert(int(hs.g.size()) == depth && int(hs.y.size()) == depth);
                int x = hs.g[0];
                for (int step = 0; step < depth; ++step) {
                    assert(hs.g[step] == x);
                    assert(hs.lu[step] == a.index(x));
                    auto z = h.v[l[x]];
                    assert(z.l < x && x < z.l + z.w);
                    int cy = z.f + (x - z.l);
                    assert(hs.y[step] == cy);
                    assert(!f.cut(cy));
                    x = y[x];
                }
            } else {
                assert(int(hs.g.size()) == depth + 1);
                int x = hs.g[0];
                for (int step = 0; step <= depth; ++step) {
                    assert(hs.g[step] == x);
                    if (h.cached_slices) assert(hs.lu[step] == a.index(x));
                    auto z = h.v[l[x]];
                    assert(z.l < x && x < z.l + z.w);
                    if (step < depth) {
                        assert(!f.cut(z.f + x - z.l));
                        x = y[x];
                    }
                }
            }
            expected_watches += depth;
        }
        assert(expected_watches == h.b.live_watches);
    }

    DenseOracle ref(c);
    int cur = c.primary, seen = 0, at = c.primary;
    for (int i = 0; i < m; ++i) {
        if (i) assert(cur != c.primary);
        auto z = h.v[l[cur]];
        Bytes out;
        h.words.spell(z.word, out);
        for (int ch : out) {
            assert(ch == ref.f[at]);
            at = ref.psi[at];
            ++seen;
        }
        cur = y[cur];
    }
    assert(cur == c.primary && seen == n);
}

} // namespace local_slices

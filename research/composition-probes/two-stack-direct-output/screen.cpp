// Stage-1 screening harness for decoder-composition--two-stack-direct-output.
// Keeps research/foundations/two-stacks/{stacks.hpp,stack_read.hpp} completely unmodified
// (direction selector fixed: a <= c -> forward, a > c -> backward).
#include "../../../research/foundations/two-stacks/stack_read.hpp"
#include <chrono>
#include <iomanip>

using namespace stacks;
using Clock = std::chrono::steady_clock;

static double ms_since(Clock::time_point t0, Clock::time_point t1) {
    return std::chrono::duration<double, std::milli>(t1 - t0).count();
}

// Exact CRC-32/BZIP2 (poly 0x04C11DB7, MSB-first, init ~0u, final ~0u), slice-by-16,
// matching src/crc.rs::update().
struct Bz2Crc {
    uint32_t t[16][256];
    Bz2Crc() {
        constexpr uint32_t POLY = 0x04C11DB7u;
        for (uint32_t i = 0; i < 256; i++) {
            uint32_t c = i << 24;
            for (int k = 0; k < 8; k++)
                c = (c & 0x80000000u) ? ((c << 1) ^ POLY) : (c << 1);
            t[0][i] = c;
        }
        for (int j = 1; j < 16; j++)
            for (int i = 0; i < 256; i++) {
                uint32_t p = t[j - 1][i];
                t[j][i] = (p << 8) ^ t[0][p >> 24];
            }
    }
    uint32_t update(uint32_t s, const Byte *data, size_t n) const {
        size_t i = 0;
        for (; i + 16 <= n; i += 16) {
            const Byte *c = data + i;
            uint32_t w = (uint32_t(c[0]) << 24) | (uint32_t(c[1]) << 16) |
                         (uint32_t(c[2]) << 8) | uint32_t(c[3]);
            uint32_t hi = s ^ w;
            uint32_t a = (t[15][hi >> 24] ^ t[14][(hi >> 16) & 0xff]) ^
                         (t[13][(hi >> 8) & 0xff] ^ t[12][hi & 0xff]);
            uint32_t b = (t[11][c[4]] ^ t[10][c[5]]) ^ (t[9][c[6]] ^ t[8][c[7]]);
            uint32_t d = (t[7][c[8]] ^ t[6][c[9]]) ^ (t[5][c[10]] ^ t[4][c[11]]);
            uint32_t e = (t[3][c[12]] ^ t[2][c[13]]) ^ (t[1][c[14]] ^ t[0][c[15]]);
            s = (a ^ b) ^ (d ^ e);
        }
        for (; i < n; i++)
            s = (s << 8) ^ t[0][((s >> 24) ^ data[i]) & 0xff];
        return s;
    }
};

static const Bz2Crc CRC;

static uint64_t fold_words(const Byte *data, size_t n) {
    uint64_t acc = 0;
    size_t i = 0;
    for (; i + 8 <= n; i += 8) {
        uint64_t w;
        memcpy(&w, data + i, 8);
        acc += w;
    }
    if (i < n) {
        uint64_t w = 0;
        memcpy(&w, data + i, n - i);
        acc += w;
    }
    return acc;
}

// Identical graph construction to decode.cpp::Source, optionally retaining
// rev_terminal[y] = x (which Source already computes before discarding).
struct SourceBoth {
    Graph g;
    vector<int> terminal;     // x -> y (LF order on cut slots, as in decode.cpp)
    vector<int> rev_terminal; // y -> x (FL order on cut slots, for forward output)
    int mark = -1;
    SourceBoth(const Block &b, int t, bool want_rev) {
        array<vector<int>, 256> list;
        vector<int> rank;
        g.V = 1;
        int x = 0;
        auto add = [&](int a, int w, bool cut) {
            if (!w)
                return;
            if (cut) {
                int off = rank.size();
                if (x <= b.p && b.p < x + w)
                    mark = off + b.p - x;
                list[a].push_back(~off);
                rank.push_back(-w);
                rank.resize(off + w);
                if (!g.X.empty() && g.a[g.X.back()].v < 0)
                    g.a[g.X.back()].w += w;
                else
                    g.X.push_back(g.add(0, ~off, w, 0));
            } else {
                int id = g.add(0, 0, w, a + 1);
                list[a].push_back(id);
                g.X.push_back(id);
            }
            x += w;
        };
        for (auto [a, w] : b.runs) {
            if (w > t && x <= b.p && b.p < x + w) {
                int l = b.p - x;
                add(a, l, false);
                add(a, 1, true);
                add(a, w - 1 - l, false);
            } else
                add(a, w, w <= t);
        }
        assert(x == b.n && mark >= 0);
        rev_terminal.reserve(rank.size());
        for (int c = 0; c < 256; c++) {
            bool tail = false;
            for (int j : list[c]) {
                if (j >= 0) {
                    g.Y.push_back(j);
                    tail = false;
                } else {
                    int px = ~j, w = -rank[px], y = rev_terminal.size();
                    if (tail)
                        g.a[g.Y.back()].w += w;
                    else
                        g.Y.push_back(g.add(~y, 0, w, c + 1));
                    tail = true;
                    for (int i = 0; i < w; i++) {
                        rev_terminal.push_back(px + i);
                        if (!want_rev)
                            rank[px + i] = y + i;
                    }
                }
            }
        }
        if (!want_rev) {
            terminal = move(rank);
            rev_terminal.clear();
            rev_terminal.shrink_to_fit();
        }
    }
};

// Fast matched RLE1 + incremental CRC-32 sink (no per-byte vector::push_back overhead).
struct RleCrcSink {
    int last = -1;
    int run = 0;
    uint32_t crc_reg = ~0u;
    vector<Byte> buf;
    size_t len = 0;

    void reset(size_t reserve_bytes) {
        last = -1;
        run = 0;
        crc_reg = ~0u;
        len = 0;
        if (buf.size() < reserve_bytes)
            buf.resize(reserve_bytes);
    }

    void ensure(size_t extra) {
        if (len + extra > buf.size())
            buf.resize(max(buf.size() * 2, len + extra + 4096));
    }

    inline void push_byte(Byte a) {
        if (run == 4) {
            if (a) {
                ensure(a);
                memset(buf.data() + len, last, a);
                len += a;
            }
            run = 0;
            last = -1;
        } else {
            if (len == buf.size())
                ensure(4096);
            buf[len++] = a;
            run = (int(a) == last) ? (run + 1) : 1;
            last = int(a);
        }
    }

    void push_slab(const Byte *src, size_t n) {
        size_t start_out = len;
        ensure(n + 512);
        Byte *dst = buf.data();
        size_t cap = buf.size();
        size_t p = len;
        int l = last, r = run;
        for (size_t i = 0; i < n; i++) {
            int a = src[i];
            if (r == 4) {
                if (a) {
                    if (p + size_t(a) + (n - i) + 256 > cap) {
                        len = p;
                        ensure(size_t(a) + (n - i) + 4096);
                        dst = buf.data();
                        cap = buf.size();
                    }
                    memset(dst + p, l, size_t(a));
                    p += size_t(a);
                }
                r = 0;
                l = -1;
            } else {
                dst[p++] = Byte(a);
                r = (a == l) ? (r + 1) : 1;
                l = a;
            }
        }
        len = p;
        last = l;
        run = r;
        if (len > start_out)
            crc_reg = CRC.update(crc_reg, buf.data() + start_out, len - start_out);
    }

    uint32_t finish_crc_only() const {
        assert(run != 4);
        return ~crc_reg;
    }

    uint32_t finish_crc_whole() {
        assert(run != 4);
        crc_reg = CRC.update(~0u, buf.data(), len);
        return ~crc_reg;
    }
};

struct Metrics {
    double setup_ms = 0;
    double construct_ms = 0;
    double emit_prep_ms = 0;
    double emit_ms = 0;
    double deliver_ms = 0;
    double total_ms = 0;

    uint64_t bytes_book = 0;
    uint64_t bytes_reader_tbl = 0;
    uint64_t bytes_port_tbl = 0;
    uint64_t bytes_down_stack = 0;
    uint64_t bytes_slab_or_s = 0;
    uint64_t bytes_plain_out = 0;

    uint64_t wire_hops = 0;
    uint64_t rule_calls = 0;
    uint64_t down_walk_hops = 0;
    uint64_t peak_down_stack = 0;
    uint64_t port_visits = 0;
    uint64_t span_probes = 0;
    uint64_t slab_flushes = 0;
    uint64_t total_plain_bytes = 0;
    uint64_t fold_xor = 0;
    uint64_t fold_sum = 0;
};

static uint64_t reader_temp_bytes(const Book &bk) {
    uint64_t b = 0;
    b += bk.r.size() * (sizeof(uint64_t) * 2 + sizeof(Reader<8>::Skip));
    b += bk.a.size() * (sizeof(Reader<8>::View) * 2);
    for (auto s : bk.stages) {
        uint64_t n = s.n, nr = s.last - s.first;
        b += 2 * (n * sizeof(char) + n * sizeof(int));
        b += (6 * n + nr + 1) * sizeof(int) + (n * 8 + 8);
    }
    return b;
}

static uint64_t book_bytes(const Solver &p) {
    return p.book.a.size() * sizeof(Tag) + p.book.r.size() * sizeof(Rule) +
           p.output.size() * sizeof(Report);
}

// Arm 0: Unchanged two-stack reference writer (Reader<8> + step[m] + s + reverse + fast RLE1 + CRC + fold)
Metrics run_ref_packed(const vector<Block> &blocks, int t, vector<Byte> *dump_out) {
    Metrics m;
    if (dump_out)
        dump_out->clear();
    RleCrcSink sink;
    for (const auto &b : blocks) {
        auto t0 = Clock::now();
        SourceBoth u(b, t, false);
        auto t1 = Clock::now();

        Solver p(move(u.g));
        auto t2 = Clock::now();

        Reader<8> read(p.book);
        int nm = int(u.terminal.size());
        vector<pair<int, int>> step(nm);
        for (auto [y, x, w, label] : p.output)
            for (int i = 0; i < w; i++)
                step[y + i] = {x + i, label};
        auto t3 = Clock::now();

        vector<Byte> s(b.n);
        int j = u.mark, k = 0;
        uint64_t visits = 0;
        do {
            auto [x, id] = step[u.terminal[j]];
            read.visit(id, s.data() + k);
            k += p.book.length(id);
            j = x;
            visits++;
        } while (j != u.mark);
        reverse(s.begin(), s.begin() + k);
        for (int i = k; i < b.n; i++)
            s[i] = s[i - k];
        auto t4 = Clock::now();

        sink.reset(size_t(b.n) + 4096);
        sink.push_slab(s.data(), s.size());
        uint32_t crc = sink.finish_crc_only();
        assert(crc == b.crc);
        uint64_t f = fold_words(sink.buf.data(), sink.len);
        auto t5 = Clock::now();

        m.setup_ms += ms_since(t0, t1);
        m.construct_ms += ms_since(t1, t2);
        m.emit_prep_ms += ms_since(t2, t3);
        m.emit_ms += ms_since(t3, t4);
        m.deliver_ms += ms_since(t4, t5);
        m.total_ms += ms_since(t0, t5);

        m.bytes_book += book_bytes(p);
        m.bytes_reader_tbl += reader_temp_bytes(p.book);
        m.bytes_port_tbl += uint64_t(nm) * sizeof(pair<int, int>);
        m.bytes_slab_or_s += uint64_t(b.n) + uint64_t(k);
        m.bytes_plain_out += sink.len;

        m.wire_hops += read.steps;
        m.rule_calls += read.calls;
        m.port_visits += visits;
        m.total_plain_bytes += sink.len;
        m.fold_sum += f;
        m.fold_xor ^= f;
        if (dump_out)
            dump_out->insert(dump_out->end(), sink.buf.data(), sink.buf.data() + sink.len);
    }
    return m;
}

// Arm 1: Pure streaming direct-span evaluator (no Reader<8>, no s, forced second walk on down)
struct StreamEval {
    const Book &bk;
    RleCrcSink &sink;
    vector<int> &down_stack;
    int remaining = 0;
    uint64_t wire_hops = 0;
    uint64_t rule_calls = 0;
    uint64_t down_walk_hops = 0;
    uint64_t down_stack_bytes = 0;
    uint64_t peak_down_stack = 0;

    void emit(int id) {
        if (remaining <= 0)
            return;
        rule_calls++;
        if (id <= 256) {
            sink.push_byte(Byte(id - 1));
            remaining--;
            return;
        }
        const Rule &ru = bk.r[id];
        int j = ru.up.start;
        for (int c = ru.up.count; c > 0 && remaining > 0; --c) {
            wire_hops++;
            const Tag &z = bk.a[j];
            if (z.word <= 256) {
                sink.push_byte(Byte(z.word - 1));
                remaining--;
            } else {
                emit(z.word);
            }
            j = z.prev;
        }
        if (remaining <= 0)
            return;
        if (ru.down.count == 1) {
            wire_hops++;
            int w = bk.a[ru.down.start].word;
            if (w <= 256) {
                sink.push_byte(Byte(w - 1));
                remaining--;
            } else {
                emit(w);
            }
            return;
        }
        size_t base = down_stack.size();
        j = ru.down.start;
        for (int c = ru.down.count; c > 0; --c) {
            down_walk_hops++;
            const Tag &z = bk.a[j];
            down_stack.push_back(z.word);
            j = z.next;
        }
        if (down_stack.size() > peak_down_stack)
            peak_down_stack = down_stack.size();
        down_stack_bytes += (down_stack.size() - base) * sizeof(int);
        for (size_t idx = down_stack.size(); idx > base && remaining > 0; --idx) {
            wire_hops++;
            int w = down_stack[idx - 1];
            if (w <= 256) {
                sink.push_byte(Byte(w - 1));
                remaining--;
            } else {
                emit(w);
            }
        }
        down_stack.resize(base);
    }
};

Metrics run_direct_stream_flat(const vector<Block> &blocks, int t, vector<Byte> *dump_out) {
    Metrics m;
    if (dump_out)
        dump_out->clear();
    RleCrcSink sink;
    vector<int> down_stack;
    down_stack.reserve(4096);
    for (const auto &b : blocks) {
        auto t0 = Clock::now();
        SourceBoth u(b, t, true);
        auto t1 = Clock::now();

        Solver p(move(u.g));
        auto t2 = Clock::now();

        int nm = int(u.rev_terminal.size());
        vector<pair<int, int>> rev_step;
        if (nm > 1) {
            rev_step.resize(nm);
            for (auto [y, x, w, label] : p.output)
                for (int i = 0; i < w; i++)
                    rev_step[x + i] = {y + i, label};
        }
        auto t3 = Clock::now();

        sink.reset(size_t(b.n) + 4096);
        StreamEval ev{p.book, sink, down_stack, b.n};
        uint64_t visits = 0;
        if (nm == 1) {
            int root = p.output[0].label;
            while (ev.remaining > 0) {
                ev.emit(root);
                visits++;
            }
        } else {
            int x = u.mark;
            while (ev.remaining > 0) {
                auto [y, id] = rev_step[x];
                ev.emit(id);
                x = u.rev_terminal[y];
                visits++;
            }
        }
        auto t4 = Clock::now();

        uint32_t crc = sink.finish_crc_whole();
        assert(crc == b.crc);
        uint64_t f = fold_words(sink.buf.data(), sink.len);
        auto t5 = Clock::now();

        m.setup_ms += ms_since(t0, t1);
        m.construct_ms += ms_since(t1, t2);
        m.emit_prep_ms += ms_since(t2, t3);
        m.emit_ms += ms_since(t3, t4);
        m.deliver_ms += ms_since(t4, t5);
        m.total_ms += ms_since(t0, t5);

        m.bytes_book += book_bytes(p);
        m.bytes_port_tbl += rev_step.size() * sizeof(pair<int, int>);
        m.bytes_down_stack += ev.down_stack_bytes;
        m.bytes_plain_out += sink.len;

        m.wire_hops += ev.wire_hops;
        m.rule_calls += ev.rule_calls;
        m.down_walk_hops += ev.down_walk_hops;
        m.peak_down_stack = max(m.peak_down_stack, ev.peak_down_stack);
        m.port_visits += visits;
        m.total_plain_bytes += sink.len;
        m.fold_sum += f;
        m.fold_xor ^= f;
        if (dump_out)
            dump_out->insert(dump_out->end(), sink.buf.data(), sink.buf.data() + sink.len);
    }
    return m;
}

// Batched L1-hot 32 KiB slab evaluator, optionally with lazy 16-byte rule memo.
template <bool LAZY16> struct SlabEval {
    static constexpr int SLAB = 32768;
    const Book &bk;
    RleCrcSink &sink;
    Byte *slab;
    vector<int> &down_stack;
    // Only used when LAZY16 == true: 16 bytes payload + 1 byte filled flag per rule
    array<Byte, 16> *memo = nullptr;
    uint8_t *memo_ok = nullptr;
    int slab_pos = 0;
    int remaining = 0;
    double flush_ms = 0;
    uint64_t wire_hops = 0;
    uint64_t rule_calls = 0;
    uint64_t down_walk_hops = 0;
    uint64_t down_stack_bytes = 0;
    uint64_t peak_down_stack = 0;
    uint64_t slab_writes = 0;
    uint64_t slab_flushes = 0;

    void flush() {
        if (!slab_pos)
            return;
        auto t0 = Clock::now();
        int n = min(slab_pos, remaining);
        if (n > 0) {
            sink.push_slab(slab, size_t(n));
            remaining -= n;
        }
        slab_pos = 0;
        slab_flushes++;
        flush_ms += ms_since(t0, Clock::now());
    }

    void fill_fwd(int id, Byte *dst) {
        rule_calls++;
        if (id <= 256) {
            *dst = Byte(id - 1);
            return;
        }
        const Rule &ru = bk.r[id];
        int tot = ru.up.len + ru.down.len;
        if constexpr (LAZY16) {
            if (tot <= 16 && memo_ok[id]) {
                memcpy(dst, memo[id].data(), size_t(tot));
                return;
            }
        }
        Byte *p = dst;
        int j = ru.up.start;
        for (int c = ru.up.count; c > 0; --c) {
            wire_hops++;
            const Tag &z = bk.a[j];
            if (z.word <= 256) {
                *p++ = Byte(z.word - 1);
            } else {
                int l = bk.length(z.word);
                if constexpr (LAZY16) {
                    if (l <= 16 && memo_ok[z.word]) {
                        memcpy(p, memo[z.word].data(), size_t(l));
                        p += l;
                        j = z.prev;
                        continue;
                    }
                }
                fill_fwd(z.word, p);
                p += l;
            }
            j = z.prev;
        }
        Byte *q = dst + tot;
        j = ru.down.start;
        for (int c = ru.down.count; c > 0; --c) {
            wire_hops++;
            const Tag &z = bk.a[j];
            if (z.word <= 256) {
                *--q = Byte(z.word - 1);
            } else {
                int l = bk.length(z.word);
                q -= l;
                if constexpr (LAZY16) {
                    if (l <= 16 && memo_ok[z.word]) {
                        memcpy(q, memo[z.word].data(), size_t(l));
                        j = z.next;
                        continue;
                    }
                }
                fill_fwd(z.word, q);
            }
            j = z.next;
        }
        if constexpr (LAZY16) {
            if (tot <= 16) {
                memcpy(memo[id].data(), dst, size_t(tot));
                memo_ok[id] = 1;
            }
        }
    }

    void emit(int id) {
        if (remaining <= 0)
            return;
        int len = bk.length(id);
        if (len <= SLAB) {
            if (slab_pos + len > SLAB)
                flush();
            if (remaining <= 0)
                return;
            fill_fwd(id, slab + slab_pos);
            slab_pos += len;
            slab_writes += uint64_t(len);
            if (slab_pos >= remaining)
                flush();
            return;
        }
        rule_calls++;
        const Rule &ru = bk.r[id];
        int j = ru.up.start;
        for (int c = ru.up.count; c > 0 && remaining > 0; --c) {
            wire_hops++;
            const Tag &z = bk.a[j];
            if (z.word <= 256) {
                if (slab_pos == SLAB)
                    flush();
                if (remaining <= 0)
                    return;
                slab[slab_pos++] = Byte(z.word - 1);
                slab_writes++;
            } else {
                emit(z.word);
            }
            j = z.prev;
        }
        if (remaining <= 0)
            return;
        if (ru.down.count == 1) {
            wire_hops++;
            emit(bk.a[ru.down.start].word);
            return;
        }
        size_t base = down_stack.size();
        j = ru.down.start;
        for (int c = ru.down.count; c > 0; --c) {
            down_walk_hops++;
            const Tag &z = bk.a[j];
            down_stack.push_back(z.word);
            j = z.next;
        }
        if (down_stack.size() > peak_down_stack)
            peak_down_stack = down_stack.size();
        down_stack_bytes += (down_stack.size() - base) * sizeof(int);
        for (size_t idx = down_stack.size(); idx > base && remaining > 0; --idx) {
            wire_hops++;
            int w = down_stack[idx - 1];
            if (w <= 256) {
                if (slab_pos == SLAB)
                    flush();
                if (remaining <= 0)
                    return;
                slab[slab_pos++] = Byte(w - 1);
                slab_writes++;
            } else {
                emit(w);
            }
        }
        down_stack.resize(base);
    }
};

enum class PortMode { Flat, SpanBinary, SpanBucket };

template <bool LAZY16>
Metrics run_direct_slab(const vector<Block> &blocks, int t, PortMode mode,
                        vector<Byte> *dump_out) {
    Metrics m;
    if (dump_out)
        dump_out->clear();
    RleCrcSink sink;
    vector<Byte> slab_buf(SlabEval<LAZY16>::SLAB + 16);
    vector<int> down_stack;
    down_stack.reserve(4096);
    for (const auto &b : blocks) {
        auto t0 = Clock::now();
        SourceBoth u(b, t, true);
        auto t1 = Clock::now();

        Solver p(move(u.g));
        auto t2 = Clock::now();

        int nm = int(u.rev_terminal.size());
        vector<pair<int, int>> rev_step;
        vector<Report> spans;
        vector<uint32_t> bucket;
        vector<array<Byte, 16>> memo;
        vector<uint8_t> memo_ok;
        constexpr int BSHIFT = 8;
        if constexpr (LAZY16) {
            memo.resize(p.book.r.size());
            memo_ok.assign(p.book.r.size(), 0);
        }
        if (nm > 1) {
            if (mode == PortMode::Flat) {
                rev_step.resize(nm);
                for (auto [y, x, w, label] : p.output)
                    for (int i = 0; i < w; i++)
                        rev_step[x + i] = {y + i, label};
            } else {
                spans = p.output;
                sort(spans.begin(), spans.end(),
                     [](const Report &a, const Report &c) { return a.x < c.x; });
                if (mode == PortMode::SpanBucket) {
                    int nb = (nm >> BSHIFT) + 2;
                    bucket.resize(nb);
                    size_t si = 0;
                    for (int bi = 0; bi < nb; bi++) {
                        int x0 = bi << BSHIFT;
                        while (si + 1 < spans.size() && spans[si + 1].x <= x0)
                            si++;
                        bucket[bi] = uint32_t(si);
                    }
                }
            }
        }
        auto t3 = Clock::now();

        sink.reset(size_t(b.n) + 4096);
        SlabEval<LAZY16> ev{p.book, sink, slab_buf.data(), down_stack,
                            LAZY16 ? memo.data() : nullptr,
                            LAZY16 ? memo_ok.data() : nullptr, 0, b.n};
        uint64_t visits = 0, probes = 0;
        if (nm == 1) {
            int root = p.output[0].label;
            while (ev.remaining > 0) {
                ev.emit(root);
                visits++;
            }
        } else if (mode == PortMode::Flat) {
            int x = u.mark;
            while (ev.remaining > 0) {
                auto [y, id] = rev_step[x];
                ev.emit(id);
                x = u.rev_terminal[y];
                visits++;
            }
        } else if (mode == PortMode::SpanBinary) {
            int x = u.mark;
            const size_t ns = spans.size();
            while (ev.remaining > 0) {
                size_t lo = 0, hi = ns;
                while (lo + 1 < hi) {
                    size_t mid = lo + ((hi - lo) >> 1);
                    probes++;
                    if (spans[mid].x <= x)
                        lo = mid;
                    else
                        hi = mid;
                }
                const Report &r = spans[lo];
                int y = r.y + (x - r.x);
                ev.emit(r.label);
                x = u.rev_terminal[y];
                visits++;
            }
        } else {
            int x = u.mark;
            const size_t ns = spans.size();
            while (ev.remaining > 0) {
                int bi = x >> BSHIFT;
                size_t lo = bucket[bi];
                size_t hi = min(ns, size_t(bucket[bi + 1]) + 1);
                while (lo + 1 < hi) {
                    size_t mid = lo + ((hi - lo) >> 1);
                    probes++;
                    if (spans[mid].x <= x)
                        lo = mid;
                    else
                        hi = mid;
                }
                const Report &r = spans[lo];
                int y = r.y + (x - r.x);
                ev.emit(r.label);
                x = u.rev_terminal[y];
                visits++;
            }
        }
        ev.flush();
        auto t4 = Clock::now();

        uint32_t crc = sink.finish_crc_only();
        assert(crc == b.crc);
        uint64_t f = fold_words(sink.buf.data(), sink.len);
        auto t5 = Clock::now();

        double emit_total = ms_since(t3, t4);
        m.setup_ms += ms_since(t0, t1);
        m.construct_ms += ms_since(t1, t2);
        m.emit_prep_ms += ms_since(t2, t3);
        m.emit_ms += max(0.0, emit_total - ev.flush_ms);
        m.deliver_ms += ev.flush_ms + ms_since(t4, t5);
        m.total_ms += ms_since(t0, t5);

        m.bytes_book += book_bytes(p);
        if constexpr (LAZY16) {
            uint64_t filled = 0;
            for (auto ok : memo_ok)
                filled += ok;
            m.bytes_reader_tbl += memo_ok.size() + filled * 16;
        }
        m.bytes_port_tbl += rev_step.size() * sizeof(pair<int, int>) +
                            spans.size() * sizeof(Report) +
                            bucket.size() * sizeof(uint32_t);
        m.bytes_down_stack += ev.down_stack_bytes;
        m.bytes_slab_or_s += ev.slab_writes;
        m.bytes_plain_out += sink.len;

        m.wire_hops += ev.wire_hops;
        m.rule_calls += ev.rule_calls;
        m.down_walk_hops += ev.down_walk_hops;
        m.peak_down_stack = max(m.peak_down_stack, ev.peak_down_stack);
        m.port_visits += visits;
        m.span_probes += probes;
        m.slab_flushes += ev.slab_flushes;
        m.total_plain_bytes += sink.len;
        m.fold_sum += f;
        m.fold_xor ^= f;
        if (dump_out)
            dump_out->insert(dump_out->end(), sink.buf.data(), sink.buf.data() + sink.len);
    }
    return m;
}

// Diagnostic Arm: Minimal equivalent phrase list at t > 0 (like Open's inline16 + spelling).
// Expands ONLY the unique external Reports ONCE in forward decoded order into inline16 + spelling,
// then walks rev_step[m] emitting into the L1-hot 32 KiB slab -> fast RLE1 + CRC.
Metrics run_report_inline16_slab(const vector<Block> &blocks, int t, vector<Byte> *dump_out) {
    Metrics m;
    if (dump_out)
        dump_out->clear();
    RleCrcSink sink;
    constexpr int SLAB = 32768;
    vector<Byte> slab_buf(SLAB + 32);
    vector<int> down_stack;
    for (const auto &b : blocks) {
        auto t0 = Clock::now();
        SourceBoth u(b, t, true);
        auto t1 = Clock::now();

        Solver p(move(u.g));
        auto t2 = Clock::now();

        int nm = int(u.rev_terminal.size());
        size_t nrep = p.output.size();
        struct WordSlot {
            array<Byte, 16> bytes;
            uint32_t off;
            uint32_t len;
        };
        vector<WordSlot> words;
        vector<Byte> spelling;
        SlabEval<false> expander{p.book, sink, slab_buf.data(), down_stack, nullptr, nullptr, 0, b.n};
        vector<pair<int, int>> rev_step;
        if (nm > 1) {
            words.resize(nrep);
            rev_step.resize(nm);
            for (size_t ri = 0; ri < nrep; ri++) {
                auto [y, x, w, label] = p.output[ri];
                int len = p.book.length(label);
                words[ri].len = uint32_t(len);
                if (len <= 16) {
                    expander.fill_fwd(label, words[ri].bytes.data());
                } else {
                    uint32_t off = uint32_t(spelling.size());
                    spelling.resize(off + size_t(len));
                    expander.fill_fwd(label, spelling.data() + off);
                    words[ri].off = off;
                }
                for (int i = 0; i < w; i++)
                    rev_step[x + i] = {y + i, int(ri)};
            }
        }
        auto t3 = Clock::now();

        sink.reset(size_t(b.n) + 4096);
        int slab_pos = 0, remaining = b.n;
        double flush_ms = 0;
        uint64_t flushes = 0, visits = 0;
        if (nm == 1) {
            int root = p.output[0].label;
            while (expander.remaining > 0) {
                expander.emit(root);
                visits++;
            }
            expander.flush();
            flush_ms = expander.flush_ms;
            flushes = expander.slab_flushes;
        } else {
            auto flush = [&]() {
                if (!slab_pos)
                    return;
                auto ft0 = Clock::now();
                int n = min(slab_pos, remaining);
                if (n > 0) {
                    sink.push_slab(slab_buf.data(), size_t(n));
                    remaining -= n;
                }
                slab_pos = 0;
                flushes++;
                flush_ms += ms_since(ft0, Clock::now());
            };

            int x = u.mark;
            while (remaining > 0) {
                auto [y, ri] = rev_step[x];
                const WordSlot &ws = words[ri];
                int len = int(ws.len);
                if (len <= 16) {
                    if (slab_pos + 16 > SLAB)
                        flush();
                    if (remaining <= 0)
                        break;
                    memcpy(slab_buf.data() + slab_pos, ws.bytes.data(), 16);
                    slab_pos += len;
                } else if (len <= SLAB) {
                    if (slab_pos + len > SLAB)
                        flush();
                    if (remaining <= 0)
                        break;
                    memcpy(slab_buf.data() + slab_pos, spelling.data() + ws.off, size_t(len));
                    slab_pos += len;
                } else {
                    flush();
                    if (remaining <= 0)
                        break;
                    int take = min(len, remaining);
                    auto ft0 = Clock::now();
                    sink.push_slab(spelling.data() + ws.off, size_t(take));
                    remaining -= take;
                    flushes++;
                    flush_ms += ms_since(ft0, Clock::now());
                }
                if (slab_pos >= remaining)
                    flush();
                x = u.rev_terminal[y];
                visits++;
            }
            flush();
        }
        auto t4 = Clock::now();

        uint32_t crc = sink.finish_crc_only();
        assert(crc == b.crc);
        uint64_t f = fold_words(sink.buf.data(), sink.len);
        auto t5 = Clock::now();

        double emit_total = ms_since(t3, t4);
        m.setup_ms += ms_since(t0, t1);
        m.construct_ms += ms_since(t1, t2);
        m.emit_prep_ms += ms_since(t2, t3);
        m.emit_ms += max(0.0, emit_total - flush_ms);
        m.deliver_ms += flush_ms + ms_since(t4, t5);
        m.total_ms += ms_since(t0, t5);

        m.bytes_book += book_bytes(p);
        m.bytes_reader_tbl += words.size() * sizeof(WordSlot) + spelling.size();
        m.bytes_port_tbl += rev_step.size() * sizeof(pair<int, int>);
        m.bytes_slab_or_s += uint64_t(b.n);
        m.bytes_plain_out += sink.len;

        m.wire_hops += expander.wire_hops;
        m.rule_calls += expander.rule_calls;
        m.port_visits += visits;
        m.slab_flushes += flushes;
        m.total_plain_bytes += sink.len;
        m.fold_sum += f;
        m.fold_xor ^= f;
        if (dump_out)
            dump_out->insert(dump_out->end(), sink.buf.data(), sink.buf.data() + sink.len);
    }
    return m;
}

static double median_vec(vector<double> v) {
    sort(v.begin(), v.end());
    return v[v.size() / 2];
}

int main(int argc, char **argv) {
    if (argc < 2) {
        cerr << "Usage: " << argv[0]
             << " <obs_file> [rounds=5] [verify_plain_file] [thresholds=0,1,4,8,16]\n";
        return 1;
    }
    string obs_path = argv[1];
    int rounds = argc > 2 ? atoi(argv[2]) : 5;
    string plain_path = argc > 3 ? argv[3] : "";
    vector<int> thresholds;
    if (argc > 4 && string(argv[4]).size()) {
        string s = argv[4], tok;
        stringstream ss(s);
        while (getline(ss, tok, ','))
            thresholds.push_back(atoi(tok.c_str()));
    } else {
        thresholds = {0, 1, 4, 8, 16};
    }

    vector<Block> blocks;
    {
        ifstream in(obs_path, ios::binary);
        assert(in && "cannot open obs file");
        Block b;
        while (b.read(in))
            blocks.push_back(b);
    }
    vector<Byte> expected_plain;
    if (!plain_path.empty()) {
        ifstream in(plain_path, ios::binary);
        assert(in && "cannot open plain file");
        expected_plain.assign(istreambuf_iterator<char>(in), istreambuf_iterator<char>());
    }

    uint64_t tot_pre = 0;
    for (const auto &b : blocks)
        tot_pre += b.n;
    cerr << "Loaded " << blocks.size() << " blocks, pre-RLE1=" << tot_pre
         << " bytes, rounds=" << rounds << "\n";

    const char *arm_names[] = {
        "ref_packed", "direct_stream_flat", "direct_slab_flat",
        "direct_slab_span_bin", "direct_slab_span_bkt",
        "direct_slab_lazy16", "report_inline16_slab"
    };
    cout << "t,arm,setup_ms,construct_ms,emit_prep_ms,emit_ms,deliver_ms,total_ms,"
            "emit_plus_deliv_ms,bytes_book,bytes_reader_tbl,bytes_port_tbl,"
            "bytes_down_stack,bytes_slab_or_s,bytes_plain_out,bytes_temp_total,"
            "wire_hops,rule_calls,down_walk_hops,peak_down_stack,port_visits,"
            "span_probes,slab_flushes\n";

    for (int t : thresholds) {
        vector<Byte> ref_out;
        for (int a = 0; a < 7; a++) {
            if (t == 0 && (a == 3 || a == 4 || a == 6))
                continue;
            vector<Byte> out;
            auto run_once = [&](vector<Byte> *dump) -> Metrics {
                if (a == 0)
                    return run_ref_packed(blocks, t, dump);
                if (a == 1)
                    return run_direct_stream_flat(blocks, t, dump);
                if (a == 2)
                    return run_direct_slab<false>(blocks, t, PortMode::Flat, dump);
                if (a == 3)
                    return run_direct_slab<false>(blocks, t, PortMode::SpanBinary, dump);
                if (a == 4)
                    return run_direct_slab<false>(blocks, t, PortMode::SpanBucket, dump);
                if (a == 5)
                    return run_direct_slab<true>(blocks, t, PortMode::Flat, dump);
                return run_report_inline16_slab(blocks, t, dump);
            };
            Metrics warm = run_once(&out);
            if (!expected_plain.empty())
                assert(out == expected_plain && "decoded bytes mismatch expected plain!");
            if (a == 0)
                ref_out = move(out);
            else
                assert(out == ref_out && "arm output mismatch ref_packed!");

            vector<double> setup_v, cons_v, prep_v, emit_v, deliv_v, tot_v, ed_v;
            Metrics last = warm;
            if (rounds == 0) {
                setup_v.push_back(warm.setup_ms);
                cons_v.push_back(warm.construct_ms);
                prep_v.push_back(warm.emit_prep_ms);
                emit_v.push_back(warm.emit_ms);
                deliv_v.push_back(warm.deliver_ms);
                tot_v.push_back(warm.total_ms);
                ed_v.push_back(warm.emit_prep_ms + warm.emit_ms + warm.deliver_ms);
            }
            for (int r = 0; r < rounds; r++) {
                last = run_once(nullptr);
                assert(last.fold_sum == warm.fold_sum && last.fold_xor == warm.fold_xor);
                setup_v.push_back(last.setup_ms);
                cons_v.push_back(last.construct_ms);
                prep_v.push_back(last.emit_prep_ms);
                emit_v.push_back(last.emit_ms);
                deliv_v.push_back(last.deliver_ms);
                tot_v.push_back(last.total_ms);
                ed_v.push_back(last.emit_prep_ms + last.emit_ms + last.deliver_ms);
            }
            uint64_t temp_tot = last.bytes_book + last.bytes_reader_tbl + last.bytes_port_tbl +
                                last.bytes_down_stack + last.bytes_slab_or_s;
            cout << fixed << setprecision(2) << t << ',' << arm_names[a] << ','
                 << median_vec(setup_v) << ',' << median_vec(cons_v) << ','
                 << median_vec(prep_v) << ',' << median_vec(emit_v) << ','
                 << median_vec(deliv_v) << ',' << median_vec(tot_v) << ','
                 << median_vec(ed_v) << ',' << last.bytes_book << ',' << last.bytes_reader_tbl
                 << ',' << last.bytes_port_tbl << ',' << last.bytes_down_stack << ','
                 << last.bytes_slab_or_s << ',' << last.bytes_plain_out << ',' << temp_tot
                 << ',' << last.wire_hops << ',' << last.rule_calls << ','
                 << last.down_walk_hops << ',' << last.peak_down_stack << ','
                 << last.port_visits << ',' << last.span_probes << ','
                 << last.slab_flushes << '\n';
            cout.flush();
        }
    }
    cerr << "ALL ARMS BYTE-EXACT AND CRC-EXACT!\n";
}

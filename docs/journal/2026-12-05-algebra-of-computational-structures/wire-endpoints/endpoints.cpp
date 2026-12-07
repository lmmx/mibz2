// C++17, a source-level transaction ledger. Verification storage and loads
// appear outside CacheModel calls. Values are accessed only on their live side.
#include "cache.hpp"
#include <algorithm>
#include <array>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <stdexcept>
#include <string>
#include <vector>

using U = std::uint32_t;
using Count = std::uint64_t;
namespace fs = std::filesystem;
constexpr U K = 16;
constexpr U poison = UINT32_MAX;

static void require(bool ok, const char *reason) {
    if (!ok) throw std::runtime_error(reason);
}

static U read_word(std::istream &in) {
    std::array<unsigned char, 4> b{};
    require(bool(in.read(reinterpret_cast<char *>(b.data()), 4)), "short trace");
    return U(b[0]) | (U(b[1]) << 8) | (U(b[2]) << 16) | (U(b[3]) << 24);
}

struct Event { U u, v, length; };

// K is a power of two. One constant reciprocal per block. The low estimate of
// x/m misses by at most one for x < 2^32; both products fit in uint64_t.
struct Cuts {
    U m, mark;
    Count reciprocal;
    explicit Cuts(U rows, U first) : m(rows), mark(first), reciprocal((Count(1) << 32) / rows) {}
    U start(U k) const { return (mark + k * m / K) % m; }
    U split(U v) const {
        const U d = v >= mark ? v - mark : v + (m - mark);
        const U x = K * (d + 1) - 1;
        U k = U((x * reciprocal) >> 32);
        k += (k + 1) * m <= x;
        return (k * m / K == d) ? m + k : v;
    }
};

struct Walk {
    // Uncharged reference. Payload tags exercise retention of arbitrary high
    // bits; native code IDs are not reconstructed from spelling lengths.
    std::vector<U> packed, weight;
    U mask = 1;
    Walk(U m, const std::vector<Event> &events) : packed(m), weight(m, 0) {
        while (mask < m - 1) mask = 2 * mask + 1;
        for (auto e : events) {
            require(e.u < m && e.v < m && e.length && !weight[e.u], "invalid source");
            packed[e.u] = e.v | ((e.u * 2654435761u) & ~mask);
            weight[e.u] = e.length;
        }
    }
};

using Counts = std::map<std::string, Count>;
struct Changes {
    Count consecutive = 0, same_line = 0, backwards = 0;
    U prev = poison;
    void add(U x) {
        if (prev != poison) {
            consecutive += x == prev + 1;
            same_line += x / 16 == prev / 16;
            backwards += x < prev;
        }
        prev = x;
    }
    void save(Counts &c, const std::string &key) const {
        c[key + "_plus1"] = consecutive;
        c[key + "_same64"] = same_line;
        c[key + "_back"] = backwards;
    }
};

static Counts replay(const std::vector<Event> &ev, const Cuts &cut, bool row, const Walk &ref) {
    const U m = cut.m;
    std::vector<U> f(m, poison), t(m, 0), w(m, poison);
    CacheModel lines(m);
    for (U i = 0; i < m; ++i) lines.access(1, i, true);
    if (!row) for (U i = 0; i < m; ++i) {
        f[i] = i;
        lines.access(0, i, true);
    }

    Count cases[2][2]{}, live = 0, peak = 0, peak_at = 0, finished = 0, active_peak = 0;
    Count far_right = 0, far_left = 0, long_words = 0, read_u = 0, tail_stores = 0;
    Count start_tests = 0, queue_position = 0;
    Changes slot, dest, head_write, tail_write;
    for (auto e : ev) {
        const U u = e.u, v = e.v;
        require(!row || v == queue_position, "not row order");
        slot.add(u);
        dest.add(v);
        U h = u;
        bool load_left = !row;
        if (row && u < v) {
            ++start_tests;
            load_left = cut.split(u) == u;
        }
        if (load_left) {
            ++read_u;
            lines.access(0, u, false);
            h = f[u];
        }
        require(h < m, "read stale tail slot");
        const bool left = h != u;
        const U lifted = cut.split(v);
        require(h != lifted, "uncut closed component");
        U tail = lifted, right_weight = 0;
        bool right = false;
        if (lifted < m) {
            lines.access(1, v, false);
            right = t[v] != 0;
            if (right) {
                tail = t[v] - 1;
                lines.access(2, v, false);
                right_weight = w[v];
                // A verifier access to the already committed first successor.
                far_right += cut.split(f[v] & ref.mask) != tail;
            }
        }
        U left_weight = 0;
        if (left) {
            lines.access(2, h, false);
            left_weight = w[h];
            far_left += cut.split(ref.packed[h] & ref.mask) != u;
        }
        long_words += e.length > 16;
        ++cases[left][right];
        if (!left && !right) ++live;
        if (left && right) { require(live > 1, "bad component count"); --live; }
        if (tail >= m && cut.split(h) != h) ++finished;  // verifier only
        if (live > peak) { peak = live; peak_at = queue_position + 1; }
        active_peak = std::max(active_peak, live - finished);

        lines.access(1, h, true);
        t[h] = tail + 1;
        lines.access(2, h, true);
        w[h] = left_weight + e.length + right_weight;
        head_write.add(h);
        if (tail < m) {
            lines.access(0, tail, true);
            f[tail] = h;
            ++tail_stores;
            tail_write.add(tail);
        }
        lines.access(0, u, true);
        lines.baseline_write(u);
        f[u] = e.v | ((u * 2654435761u) & ~ref.mask);
        ++queue_position;
    }
    require(f == ref.packed && live == K && finished == K, "edge retention or closure differs");

    U a = cut.mark, seen = 0, vertex = a, walked = 0;
    Count sum = 0;
    for (U s = 0; s < K; ++s) {
        const U anchor = cut.split(a) - m;
        require(a == vertex && anchor < K && !(seen & (1u << anchor)), "bad root order");
        seen |= 1u << anchor;
        lines.access(1, a, false);
        lines.access(2, a, false);
        const U sink = t[a] - 1;
        require(sink >= m && sink < m + K, "root did not reach sink");
        U len = 0;
        do {
            require(++walked <= m, "invalid reference lap");
            len += ref.weight[vertex];
            vertex = ref.packed[vertex] & ref.mask;
        } while (cut.split(vertex) == vertex);
        require(len == w[a] && cut.split(vertex) == sink, "weighted root differs");
        sum += len;
        a = cut.start(sink - m);
    }
    require(a == cut.mark && walked == m && sum <= 900000, "incomplete reference");
    const Count left = cases[1][0] + cases[1][1], right = cases[0][1] + cases[1][1];
    Counts c = {
        {"m",m},{"pre_rle1_B",sum},{"birth",cases[0][0]},{"only_left",cases[1][0]},
        {"only_right",cases[0][1]},{"both",cases[1][1]},{"right_ge2",far_right},
        {"left_ge2",far_left},{"peak_paths",peak},{"first_peak_event",peak_at},
        {"peak_unfinished_paths",active_peak},{"F_init_B",row ? 0 : 4ULL*m},
        {"T_init_B",4ULL*m},{"F_u_read_B",4*read_u},{"T_v_read_B",4ULL*(m-K)},
        {"W_v_read_B",4*right},{"W_h_read_B",4*left},{"T_h_write_B",4ULL*m},
        {"W_h_write_B",4ULL*m},{"F_t_write_B",4*tail_stores},{"F_u_shared_B",4ULL*m},
        {"lens_read_B",m},{"long_fields_read_B",8*long_words},{"roots_read_B",8*K},
        {"added_array_capacity_B",8ULL*m},{"F_T_W_capacity_B",12ULL*m},
        {"split_v",m},{"split_u",start_tests},{"line_base_B",lines.baseline_bytes()},
        {"line_candidate_B",lines.candidate_bytes()},{"small_base_B",lines.baseline_small_bytes()},
        {"small_candidate_B",lines.candidate_small_bytes()}
    };
    c["added_logical_B"] = c["F_init_B"] + c["T_init_B"] + c["F_u_read_B"] +
        c["T_v_read_B"] + c["W_v_read_B"] + c["W_h_read_B"] + c["T_h_write_B"] +
        c["W_h_write_B"] + c["F_t_write_B"] + c["lens_read_B"] +
        c["long_fields_read_B"] + c["roots_read_B"];
    slot.save(c,"u"); dest.save(c,"v"); head_write.save(c,"h"); tail_write.save(c,"t");
    return c;
}

int main(int argc, char **argv) {
    try {
        require(argc == 2, "usage: endpoints TRACE_DIR");
        std::vector<fs::path> files;
        for (const auto &entry : fs::directory_iterator(argv[1]))
            if (entry.path().extension() == ".wire") files.push_back(entry.path());
        std::sort(files.begin(), files.end());
        require(files.size() == 233, "expected all 233 Open blocks");
        bool header = true;
        for (const auto &path : files) {
            std::ifstream in(path, std::ios::binary);
            U m = read_word(in), mark = read_word(in);
            require(m >= K && m <= 900000 && mark < m, "invalid extent or mark");
            Cuts cut(m, mark);
            for (U i = 0; i < m; ++i) {
                U lifted = cut.split(i);
                require(lifted == i || (lifted < m + K && cut.start(lifted - m) == i),
                        "invalid reciprocal anchor recognition");
            }
            for (U k = 0; k < K; ++k) require(cut.split(cut.start(k)) == m+k,"missed anchor");
            std::vector<Event> events(m);
            for (auto &e : events) e = {read_word(in),read_word(in),read_word(in)};
            require(in.peek() == EOF, "trailing event");
            Walk ref(m, events);
            for (bool row : {false,true}) {
                if (row) std::sort(events.begin(), events.end(),
                                   [](Event a, Event b){ return a.v < b.v; });
                Counts c = replay(events,cut,row,ref);
                if (header) {
                    std::cout << "block\torder";
                    for (const auto &p : c) std::cout << '\t' << p.first;
                    std::cout << '\n'; header = false;
                }
                std::cout << path.stem().string() << '\t' << (row ? "row" : "queued");
                for (const auto &p : c) std::cout << '\t' << p.second;
                std::cout << '\n';
            }
        }
    } catch (const std::exception &e) {
        std::cerr << e.what() << '\n';
        return 1;
    }
}

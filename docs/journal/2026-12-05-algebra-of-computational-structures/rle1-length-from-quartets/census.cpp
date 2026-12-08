// C++17. Link original_column from ../assembly-checks/assembly_open_census.cpp
// with that translation unit's main renamed. Each .block has a little-endian
// u32 primary followed by libbzip2's decoded bytes. Its sibling .coded is the
// original block in a single-block bzip2 stream. Neither is a new wire format.
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>

using Bytes = std::vector<unsigned char>;
namespace fs = std::filesystem;
Bytes original_column(const fs::path &, int primary, int n);

namespace {
using Row = std::uint32_t;
using Byte = unsigned char;
constexpr Row absent = UINT32_MAX;
using Hit = std::tuple<Row, Row, unsigned>; // start row, count row, count byte
void check(bool ok, const char *message) {
    if (!ok) throw std::runtime_error(message);
}

struct Queries {
    std::uint64_t rank = 0, select = 0, bucket = 0;
};

// Per byte, runs in L order. The previous end is this run's occurrence
// prefix, so two u32s suffice for both rank and select. No dense FL, L, or F
// column is kept in this index. Alphabet directories and allocator slack are
// additional to the reported run payload.
struct Run { Row begin, occurrence_end; };
static_assert(sizeof(Run) == 8);
struct RunIndex {
    std::array<std::vector<Run>, 256> runs;
    std::array<Row, 257> first{};
    Row run_count = 0;
    Queries queries;
    explicit RunIndex(const Bytes &last) {
        std::array<Row, 256> counts{};
        for (Row i = 0; i < last.size();) {
            Row j = i + 1;
            const Byte c = last[i];
            while (j < last.size() && last[j] == c) ++j;
            counts[c] += j - i;
            runs[c].push_back({i, counts[c]});
            ++run_count;
            i = j;
        }
        for (unsigned c = 0; c < 256; ++c) first[c + 1] = first[c] + counts[c];
    }
    Row rank(Byte c, Row x) {
        ++queries.rank;
        const auto &v = runs[c];
        auto end = std::upper_bound(v.begin(), v.end(), x,
            [](Row pos, const Run &r) { return pos < r.begin; });
        if (end == v.begin()) return 0;
        auto it = end - 1;
        const Row prefix = it == v.begin() ? 0 : (it - 1)->occurrence_end;
        return prefix + std::min(x - it->begin, it->occurrence_end - prefix);
    }
    Byte bucket(Row row) {
        ++queries.bucket;
        check(row < first.back(), "F row outside block");
        return Byte(std::upper_bound(first.begin(), first.end(), row) - first.begin() - 1);
    }
    Row forward(Row row) {
        const Byte c = bucket(row);
        const Row k = row - first[c];
        ++queries.select;
        const auto &v = runs[c];
        auto it = std::upper_bound(v.begin(), v.end(), k,
            [](Row occ, const Run &r) { return occ < r.occurrence_end; });
        check(it != v.end(), "select outside bucket");
        const Row prefix = it == v.begin() ? 0 : (it - 1)->occurrence_end;
        return it->begin + k - prefix;
    }
};

struct Event {
    Row start, next = absent, count_row = absent;
    unsigned gap = 0, extra = 0;
    bool wraps = false, terminal = false, has_previous = false;
};
struct SparseResult {
    Row cyclic = 0, wraps = 0, terminal = 0, components = 0, singletons = 0;
    Row max_component = 0;
    std::array<Row, 5> gaps{};
    std::int64_t length = 0, headroom = 0;
    bool unfinished = false;
    std::vector<Hit> hits; // verification instrumentation, not the length payload
};

// Precondition: primary's FL orbit has n rows. The dense reference below
// establishes that condition for this census. The sparse calculation neither
// computes an orbit certificate nor receives text positions or reference bytes.
SparseResult sparse_length(RunIndex &index, Row primary) {
    const Row n = index.first.back();
    SparseResult result;
    result.length = n;
    // Keep cyclic counts even at n=1; a return to the mark cuts that hit.
    struct Interval { Row lo, hi, offset; };
    std::array<Interval, 256> ranges{};
    std::vector<Event> events;
    for (unsigned c = 0; c < 256; ++c) {
        Row lo = index.first[c], hi = index.first[c + 1]; // I(c)
        for (int k = 1; k < 4 && lo < hi; ++k) {
            lo = index.first[c] + index.rank(Byte(c), lo);
            hi = index.first[c] + index.rank(Byte(c), hi);
        }
        ranges[c] = {lo, hi, Row(events.size())};
        for (Row row = lo; row < hi; ++row) events.push_back({row});
    }
    result.cyclic = Row(events.size());

    // In F order, each I(cccc) is contiguous. These 256 ranges give
    // membership and the event index; no n-row lookup table is needed.
    for (auto &e : events) {
        Row row = e.start;
        for (unsigned d = 1; d <= 4; ++d) {
            row = index.forward(row);
            if (row == primary) {
                if (d == 4) { e.terminal = true; ++result.terminal; }
                else { e.wraps = true; ++result.wraps; }
                break;
            }
            const Byte c = index.bucket(row);
            const auto &range = ranges[c];
            if (e.next == absent && row >= range.lo && row < range.hi) {
                e.next = range.offset + row - range.lo;
                e.gap = d;
            }
            if (d == 4) { e.count_row = row; e.extra = c; }
        }
    }
    for (auto &e : events) {
        if (e.wraps || (e.next != absent && events[e.next].wraps)) e.next = absent;
        if (e.next != absent) {
            check(!events[e.next].has_previous, "quartet path has two incoming arcs");
            events[e.next].has_previous = true;
            ++result.gaps[e.gap];
        }
    }
    Row visited = 0;
    std::int64_t gains = 0, excursion = 0;
    for (Row i = 0; i < events.size(); ++i) {
        if (events[i].wraps || events[i].has_previous) continue;
        Row size = 0;
        unsigned blocked = 0;
        std::int64_t growth = 0, peak = 0;
        for (Row j = i; j != absent; j = events[j].next) {
            const auto &e = events[j];
            ++size;
            check(++visited <= events.size(), "candidate cycle after cutting at primary");
            if (blocked == 0) {
                if (e.terminal) result.unfinished = true;
                else {
                    check(e.count_row != absent, "missing count");
                    result.hits.emplace_back(e.start, e.count_row, e.extra);
                    growth += int(e.extra) - 1;
                    peak = std::max(peak, growth);
                }
                blocked = 5;
            }
            blocked -= std::min(blocked, e.gap);
        }
        const auto positive = std::max<std::int64_t>(0, growth);
        gains += positive;
        excursion = std::max(excursion, peak - positive);
        result.length += growth;
        ++result.components;
        if (size == 1) ++result.singletons;
        result.max_component = std::max(result.max_component, size);
    }
    result.headroom = gains + excursion;
    check(visited + result.wraps == events.size(), "candidate components did not cover starts");
    return result;
}

// Independent reference. It builds the full inverse permutation, walks exactly
// n positions from the mark (repeating if the cycle is short), and expands
// RLE1 in text order. Its rows, bytes and period do not enter sparse_length.
struct Reference {
    Row period = 0;
    std::int64_t peak = 0, first_accepted_offset = -1;
    bool unfinished = false;
    Bytes encoded, output;
    std::vector<Hit> hits;
    std::vector<std::pair<Row, Byte>> tokens; // text offsets, reference-only
};
Reference dense_reference(const Bytes &last, Row primary) {
    const Row n = Row(last.size());
    std::array<Row, 256> counts{}, cursor{};
    for (Byte c : last) ++counts[c];
    for (unsigned c = 1; c < 256; ++c) cursor[c] = cursor[c - 1] + counts[c - 1];
    std::vector<Row> next(n), rows(n);
    for (Row r = 0; r < n; ++r) next[cursor[last[r]]++] = r;
    Bytes text(n);
    Reference result;
    Row row = primary;
    for (Row i = 0; i < n; ++i) {
        rows[i] = row;
        row = next[row];
        text[i] = last[row];
        if (row == primary && result.period == 0) result.period = i + 1;
    }
    std::int64_t growth = 0;
    for (Row i = 0; i < n;) {
        const Byte c = text[i];
        if (i + 3 < n && c == text[i + 1] && c == text[i + 2] && c == text[i + 3]) {
            if (i + 4 == n) { result.unfinished = true; break; }
            result.hits.emplace_back(rows[i], rows[i + 4], text[i + 4]);
            result.tokens.emplace_back(i, text[i + 4]);
            if (result.first_accepted_offset < 0) result.first_accepted_offset = i;
            growth += int(text[i + 4]) - 1;
            result.peak = std::max(result.peak, growth);
            result.output.insert(result.output.end(), 4 + text[i + 4], c);
            i += 5;
        } else {
            result.output.push_back(c);
            ++i;
        }
    }
    result.encoded = std::move(text);
    return result;
}

// Charge ordinary literal bytes when their source and destination differ.
// Every token takes five encoded bytes. With the source initially at gap,
// a literal interval after net growth d has displacement d-gap. In shipped
// unrle_in_place the pre-first-token prefix never moved off its destination.
std::int64_t literal_moves(const Reference &ref, Row n, std::int64_t gap, bool shipped) {
    if (gap < ref.peak || (shipped && gap > n)) return -1;
    Row cursor = 0;
    std::int64_t growth = 0, moved = 0;
    for (auto [start, count] : ref.tokens) {
        if (growth != gap && !(shipped && cursor == 0)) moved += start - cursor;
        cursor = start + 5;
        growth += int(count) - 1;
    }
    if (growth != gap) moved += n - cursor;
    return moved;
}

// Consumer refinement only. The source already occupies slot[pad..end); this
// routine receives no oracle, expected bytes, row coordinates or expected H.
// It validates the whole run table before writing. On success the output stays
// in the same allocation at [begin,end); hashing/delivery must use that view.
enum class Status { ok, over_pad, unfinished };
struct View {
    Status status;
    std::size_t begin = 0, end = 0, moved = 0;
};
View compact_late(Bytes &slot, std::size_t pad) {
    check(pad <= slot.size(), "pad outside slot");
    struct Token { std::size_t start; Byte c, count; };
    std::vector<Token> tokens;
    std::int64_t growth = 0, peak = 0;
    for (std::size_t i = pad; i < slot.size();) {
        const Byte c = slot[i];
        if (slot.size() - i >= 4 && slot[i+1] == c && slot[i+2] == c && slot[i+3] == c) {
            if (slot.size() - i == 4) return {Status::unfinished};
            const Byte count = slot[i+4];
            tokens.push_back({i, c, count});
            growth += int(count) - 1;
            peak = std::max(peak, growth);
            i += 5;
        } else {
            ++i;
        }
    }
    if (std::uint64_t(peak) > pad) return {Status::over_pad};
    View result{Status::ok, pad - std::size_t(peak)};
    std::size_t src = pad, dst = result.begin;
    auto literals_until = [&](std::size_t until) {
        check(dst <= src && src <= until && until <= slot.size(), "literal bounds");
        const auto length = until - src;
        if (dst != src && length) {
            std::memmove(slot.data() + dst, slot.data() + src, length);
            result.moved += length;
        }
        src = until;
        dst += length;
    };
    for (const auto &token : tokens) {
        literals_until(token.start);
        check(slot.size() - src >= 5 && slot[src] == token.c && slot[src+4] == token.count,
              "clobbered unread token");
        src += 5;
        const std::size_t width = 4 + token.count;
        check(dst <= src && width <= src - dst, "fill crosses unread source or slot end");
        std::fill_n(slot.begin() + dst, width, token.c);
        dst += width;
    }
    literals_until(slot.size());
    result.end = dst;
    check(result.begin <= dst && dst <= slot.size(), "output view outside slot");
    return result;
}

void check_late_view(const Reference &ref, const Bytes &decoded) {
    constexpr std::size_t pad = 256;
    Bytes slot(pad, 0xad);
    // Fixture setup in lieu of an integrated emitter writing at pad.
    slot.insert(slot.end(), ref.encoded.begin(), ref.encoded.end());
    const auto view = compact_late(slot, pad);
    check(view.status == Status::ok && view.begin == pad - std::size_t(ref.peak),
          "unexpected late-origin admission or start");
    check(view.end - view.begin == decoded.size() &&
          std::equal(decoded.begin(), decoded.end(), slot.begin() + view.begin),
          "late-origin view disagrees with libbzip2");
    check(std::int64_t(view.moved) == literal_moves(ref, Row(ref.encoded.size()), ref.peak, false),
          "literal movement differs from exact-H layout");
    check(std::all_of(slot.begin(), slot.begin() + view.begin, [](Byte c) { return c == 0xad; }),
          "late writer changed prefix outside output view");
}

void block(const fs::path &path) {
    std::ifstream f(path, std::ios::binary);
    std::array<Byte, 4> h{};
    f.read(reinterpret_cast<char *>(h.data()), h.size());
    check(bool(f) && h[3] == 0, "bad little-endian primary header");
    const Row primary = h[0] | (Row(h[1]) << 8) | (Row(h[2]) << 16);
    const Bytes decoded{std::istreambuf_iterator<char>(f), {}};
    auto coded = path;
    const auto last = original_column(coded.replace_extension(".coded"), int(primary), 900000);
    const Row n = Row(last.size());
    check(last.size() <= 900000 && primary < n, "invalid fixture dimensions");
    auto reference = dense_reference(last, primary);
    check(!reference.unfinished && reference.output == decoded, "libbzip2 byte mismatch");
    check_late_view(reference, decoded);

    RunIndex index(last);
    const bool full = reference.period == n;
    auto r = full ? sparse_length(index, primary) : SparseResult{};
    if (full) {
        std::sort(r.hits.begin(), r.hits.end());
        std::sort(reference.hits.begin(), reference.hits.end());
        check(r.hits == reference.hits, "accepted start/count rows or values differ");
        check(!r.unfinished && r.length == std::int64_t(decoded.size()), "sparse length differs");
        check(r.headroom >= reference.peak, "unsafe component headroom");
    }
    const auto count_extra = [&r](unsigned value) {
        return std::count_if(r.hits.begin(), r.hits.end(),
            [value](const Hit &hit) { return std::get<2>(hit) == value; });
    };
    std::int64_t fills = 0;
    for (auto token : reference.tokens) fills += 4 + token.second;
    const auto literals = std::int64_t(n) - 5 * std::int64_t(reference.tokens.size());
    check(literals + fills == std::int64_t(decoded.size()), "literal/fill partition");
    std::cout << path.stem().string() << '\t' << n << '\t' << decoded.size() << '\t'
              << reference.period << '\t' << full << '\t' << index.run_count << '\t'
              << 8ull * index.run_count << '\t' << r.cyclic << '\t' << r.wraps << '\t'
              << r.terminal << '\t' << r.hits.size() << '\t' << count_extra(0) << '\t'
              << count_extra(255) << '\t' << r.components << '\t' << r.singletons << '\t'
              << r.max_component;
    for (unsigned d = 1; d <= 4; ++d) std::cout << '\t' << r.gaps[d];
    std::cout << '\t' << index.queries.rank << '\t' << index.queries.select << '\t'
              << index.queries.bucket << '\t' << (full ? r.length : -1) << '\t'
              << reference.peak << '\t' << (full ? r.headroom : -1) << '\t'
              << reference.first_accepted_offset << '\t'
              << (reference.peak > 0 && reference.peak <= n ? n - reference.first_accepted_offset : 0)
              << '\t' << literal_moves(reference, n, reference.peak, true)
              << '\t' << literal_moves(reference, n, reference.peak, false)
              << '\t' << (full ? literal_moves(reference, n, r.headroom, false) : -1)
              << '\t' << literal_moves(reference, n, 256, false)
              << '\t' << literals << '\t' << fills << '\n';
}

// Exercise the very index and component loop used above on inputs for which
// overlaps, unfinished counts and count=255 actually occur. Enumeration is
// over L, so non-full orbits are represented and the guard is explicit.
void self_test() {
    // A partial token and two consecutive maximal growing tokens exercise
    // both decline paths. Neither may publish or change the source slot.
    for (const auto &item : {std::make_pair(Bytes{7,7,7,7}, Status::unfinished),
                            std::make_pair(Bytes{7,7,7,7,255,8,8,8,8,255}, Status::over_pad)}) {
        Bytes slot(256, 0xad);
        slot.insert(slot.end(), item.first.begin(), item.first.end());
        const auto before = slot;
        check(compact_late(slot, 256).status == item.second && slot == before,
              "late-origin decline mutated slot or changed error");
    }
    std::uint64_t tested = 0, overlaps = 0, unfinished = 0, count255 = 0, declined = 0;
    const std::array<Byte, 3> alphabet{0, 255, 1};
    for (unsigned k : {2u, 3u}) {
        unsigned words = 1;
        for (unsigned n = 1; n <= (k == 2 ? 10u : 7u); ++n) {
            words *= k;
            for (unsigned code = 0; code < words; ++code) {
                Bytes last(n);
                unsigned value = code;
                for (auto &c : last) { c = alphabet[value % k]; value /= k; }
                RunIndex index(last);
                for (Row mark = 0; mark < n; ++mark) {
                    auto ref = dense_reference(last, mark);
                    if (ref.period != n) { ++declined; continue; }
                    auto result = sparse_length(index, mark);
                    std::sort(ref.hits.begin(), ref.hits.end());
                    std::sort(result.hits.begin(), result.hits.end());
                    check(result.hits == ref.hits && result.unfinished == ref.unfinished,
                          "self-test: scalar accepted rows or error differ");
                    if (!ref.unfinished) {
                        check(result.length == std::int64_t(ref.output.size()),
                              "self-test: scalar length differs");
                        check(result.headroom >= ref.peak, "self-test: insufficient headroom");
                    }
                    ++tested;
                    overlaps += result.max_component > 1;
                    unfinished += result.unfinished;
                    for (auto hit : result.hits) count255 += std::get<2>(hit) == 255;
                }
            }
        }
    }
    check(tested && overlaps && unfinished && count255 && declined, "weak self-test coverage");
    std::cout << "full-orbit marks " << tested << ", overlapping " << overlaps
              << ", unfinished " << unfinished << ", count=255 hits " << count255
              << ", declined multicycle marks " << declined << '\n';
}
} // namespace

int main(int argc, char **argv) {
    if (argc == 2 && std::string(argv[1]) == "--self-test") { self_test(); return 0; }
    if (argc < 2) { std::cerr << "usage: census sorted.block ...\n"; return 2; }
    std::cout << "block\tpre_rle1\tdecoded\tmark_period\tfull_orbit\truns\trun_payload_B"
                 "\tcyclic_quartets\twrapping\tterminal\taccepted\tcount0\tcount255"
                 "\tcomponents\tsingletons\tmax_component\tgap1\tgap2\tgap3\tgap4"
                 "\trank_queries\tselect_queries\tbucket_queries\tsparse_length"
                 "\tordered_peak_H\theadroom_U\tfirst_accepted_offset\tshipped_shift_source_B"
                 "\tshipped_literal_move_B\tH_literal_move_B\tU_literal_move_B"
                 "\tfixed256_literal_move_B\tliterals_B\trun_fill_B\n";
    for (int i = 1; i < argc; ++i) {
        try { block(argv[i]); }
        catch (const std::exception &e) {
            std::cerr << argv[i] << ": " << e.what() << '\n'; return 1;
        }
    }
}

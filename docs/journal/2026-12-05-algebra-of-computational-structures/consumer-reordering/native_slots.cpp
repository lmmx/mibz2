// Scalar accounting oracle. Compile with assembly-checks/assembly_open_census.cpp's
// original_column() and rle1() as in basis.md. Arguments: open-word-counts.tsv blocks/.
// Counts report logical operations of replay. The dense recorder is outside that model.
#include <algorithm>
#include <array>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iomanip>
#include <iostream>
#include <iterator>
#include <limits>
#include <map>
#include <memory>
#include <numeric>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

namespace fs = std::filesystem;
using Bytes = std::vector<unsigned char>;
using U32 = std::uint32_t;
using Sixteen = std::array<U32, 16>;
constexpr U32 missing = std::numeric_limits<U32>::max();
Bytes original_column(const fs::path &, int primary, int limit);
Bytes rle1(const Bytes &);

static void require(bool ok, const char *why) {
    if (!ok) throw std::runtime_error(why);
}

U32 block_crc(const Bytes &out) {
    static const auto table = [] {
        std::array<U32, 256> lut{};
        for (U32 byte = 0; byte < 256; ++byte) {
            U32 c = byte << 24;
            for (int j = 0; j < 8; ++j)
                c = (c << 1) ^ ((c & 0x80000000u) ? 0x04c11db7u : 0u);
            lut[byte] = c;
        }
        return lut;
    }();
    U32 state = missing;
    for (auto c : out) state = (state << 8) ^ table[(state >> 24) ^ c];
    return ~state;
}

// One ordered read per pre-RLE1 byte. A pending run of four requires a count.
// A block failing this check cannot contribute a corpus row.
Bytes expand_rle(const unsigned char *stage, U32 n) {
    Bytes out;
    unsigned run = 0, last = 0;
    for (U32 i = 0; i < n; ++i) {
        const auto byte = stage[i];
        if (run == 4) {
            out.insert(out.end(), 4 + byte, last);
            run = 0;
        } else if (!run || last == byte) {
            last = byte;
            ++run;
        } else {
            out.insert(out.end(), run, last);
            last = byte;
            run = 1;
        }
    }
    require(run != 4, "unfinished RLE1 run");
    out.insert(out.end(), run, last);
    return out;
}

struct Event { U32 code, placement; };
static_assert(sizeof(Event) == 8);
struct Recording {
    Sixteen tokens{}, bytes{};
    std::vector<std::string> spellings; // checker-only names, equality is bytewise
    std::vector<Event> wire;
};

struct Prior { U32 n, m, words; };
Recording record(const Bytes &last, U32 primary, const Bytes &reference, Prior ref) {
    const U32 n = last.size();
    require(n && n == ref.n && n == reference.size() && primary < n, "bad pre-RLE1 extent or primary");
    Bytes retained(n);
    retained[primary] = 1;
    for (U32 a = 0; a < n;) {
        U32 b = a + 1;
        while (b < n && last[b] == last[a]) ++b;
        if (b - a <= 16) std::fill(retained.begin() + a, retained.begin() + b, 1);
        a = b;
    }
    std::vector<U32> rank(n);
    std::exclusive_scan(retained.begin(), retained.end(), rank.begin(), U32{0});
    U32 m = rank.back() + retained.back();
    require(m == ref.m && m >= 16 && m < (1U << 28), "bad section size");
    Bytes anchor(m);
    for (U32 k = 0; k < 16; ++k) anchor[(rank[primary] + k*m/16) % m] = 1;
    std::array<U32,256> freq{}, cursor{};
    for (auto b : last) ++freq[b];
    std::exclusive_scan(freq.begin(), freq.end(), cursor.begin(), U32{0});
    std::vector<U32> fl(n);
    for (U32 i = 0; i < n; ++i) fl[cursor[last[i]]++] = i;

    // Record one (production-equivalent byte spelling, segment, ordinal) at
    // its destination rank. Only the offline recorder knows text coordinates.
    Recording rec;
    std::map<std::string,U32> dict;
    std::vector<Event> by_dest(m, {missing, missing});
    U32 row = primary, seg = 0;
    std::string word;
    for (U32 i = 0; i < n; ++i) {
        row = fl[row];
        require(last[row] == reference[i] && (row == primary) == (i+1 == n), "bad lap");
        word += static_cast<char>(last[row]);
        if (!retained[row]) continue;
        const auto id = dict.emplace(word, static_cast<U32>(dict.size())).first->second;
        U32 dest = rank[row];
        require(seg < 16 && by_dest[dest].code == missing, "invalid destination");
        by_dest[dest] = {id, (seg << 28) | rec.tokens[seg]};
        ++rec.tokens[seg];
        rec.bytes[seg] += word.size();
        word.clear();
        if (anchor[dest]) ++seg;
    }
    require(seg == 16 && word.empty() && dict.size() == ref.words, "prior dictionary disagrees");
    rec.spellings.resize(dict.size());
    for (const auto &[w, id] : dict) rec.spellings[id] = w;
    // ReaderOf::wire drains queued destination ranks ascending within byte.
    std::array<std::vector<Event>,256> buckets;
    for (U32 i = 0; i < n; ++i) if (retained[i]) {
        Event e = by_dest[rank[i]];
        require(e.code != missing && static_cast<unsigned char>(rec.spellings[e.code].back()) == last[i],
                "terminal byte mismatch");
        buckets[last[i]].push_back(e);
    }
    rec.wire.reserve(m);
    for (const auto &bucket : buckets) rec.wire.insert(rec.wire.end(), bucket.begin(), bucket.end());
    return rec;
}

struct Counts {
    U32 direct=0, stored=0, occupied_probe=0, empty_probe=0;
    U32 peak_pending=0, peak_one_segment=0, long_words=0;
};

Counts replay(const Recording &rec, unsigned char *stage, U32 n) {
    const U32 m = rec.wire.size();
    Sixteen base{}, next{}, end{}, byte_cursor{};
    std::exclusive_scan(rec.tokens.begin(), rec.tokens.end(), base.begin(), U32{0});
    next = base;
    std::transform(base.begin(), base.end(), rec.tokens.begin(), end.begin(), std::plus<U32>());
    std::exclusive_scan(rec.bytes.begin(), rec.bytes.end(), byte_cursor.begin(), U32{0});
    require(end.back() == m && byte_cursor.back() + rec.bytes.back() == n, "bad header");
    std::vector<U32> slots(m, missing);
    Counts cost;
    // Diagnostic-only counts and bounds; no fullness map in this representation.
    Sixteen occupancy{}, byte_end{};
    for (unsigned s = 0; s < 16; ++s) byte_end[s] = byte_cursor[s] + rec.bytes[s];
    U32 pending = 0;
    for (const auto &e : rec.wire) {
        const unsigned seg = e.placement >> 28;
        const U32 index = base[seg] + (e.placement & 0x0fffffff);
        require(index >= next[seg] && index < end[seg], "late or invalid coordinate");
        if (index != next[seg]) {
            slots[index] = e.code;
            ++cost.stored;
            cost.peak_pending = std::max(cost.peak_pending, ++pending);
            cost.peak_one_segment = std::max(cost.peak_one_segment, ++occupancy[seg]);
            continue;
        }
        ++cost.direct;
        U32 code = e.code;
        for (;;) {
            const auto &word = rec.spellings.at(code);
            require(word.size() <= byte_end[seg] - byte_cursor[seg], "segment overrun");
            std::copy(word.begin(), word.end(), stage + byte_cursor[seg]);
            byte_cursor[seg] += word.size();
            cost.long_words += word.size() > 16;
            if (++next[seg] == end[seg]) break;
            code = slots[next[seg]];
            if (code == missing) {
                ++cost.empty_probe;
                break;
            }
            ++cost.occupied_probe;
            --pending;
            --occupancy[seg];
        }
    }
    require(next == end && byte_cursor == byte_end && pending == 0 &&
            cost.occupied_probe == cost.stored && cost.stored + cost.direct == m,
            "incomplete replay");
    return cost;
}

// Independent of the slot replay: the release time of ordinal j is the
// largest arrival time among ordinals 0..j. Count records and live intervals.
void check_releases(const Recording &rec, const Counts &c) {
    const U32 m = rec.wire.size();
    std::array<std::vector<U32>,16> arrival_times;
    for (unsigned s = 0; s < 16; ++s) arrival_times[s].resize(rec.tokens[s], missing);
    for (U32 t = 0; t < m; ++t) {
        U32 p = rec.wire[t].placement;
        U32 &cell = arrival_times[p >> 28].at(p & 0x0fffffff);
        require(cell == missing, "repeated ordinal");
        cell = t;
    }
    U32 direct = 0, segment_peak = 0;
    std::vector<U32> releases(m,0);
    for (const auto &times : arrival_times) {
        U32 watermark = 0;
        for (U32 t : times) {
            require(t < m, "missing ordinal");
            watermark = std::max(t, watermark);
            ++releases[watermark];
            direct += t == watermark;
        }
    }
    U32 pending = 0, peak = 0;
    Sixteen segment_pending{};
    for (U32 t = 0; t < m; ++t) {
        unsigned s = rec.wire[t].placement >> 28;
        require(releases[t] <= 1 + segment_pending[s], "impossible release count");
        segment_pending[s] = 1 + segment_pending[s] - releases[t];
        pending = 1 + pending - releases[t];
        peak = std::max(peak, pending);
        segment_peak = std::max(segment_peak, segment_pending[s]);
    }
    require(!pending && peak == c.peak_pending && segment_peak == c.peak_one_segment &&
            direct == c.direct && direct == c.empty_probe + 16, "release-time cross-check failed");
}

void count(const fs::path &dir, const std::string &id, Prior prior) {
    std::ifstream f(dir/(id+".block"), std::ios::binary);
    std::array<unsigned char,4> p{};
    f.read(reinterpret_cast<char *>(p.data()), p.size());
    require(f.good() && p[3] == 0, "bad primary header");
    const U32 primary = p[0] | (p[1]<<8) | (p[2]<<16);
    Bytes decoded{std::istreambuf_iterator<char>(f), {}};
    Bytes ref = rle1(decoded);
    const auto coded = dir/(id+".coded");
    Recording rec = record(original_column(coded, primary, 900000), primary, ref, prior);
    const U32 n = ref.size(), m = rec.wire.size();
    // Uninitialized: every live byte is proved covered once by the segment cursors.
    std::unique_ptr<unsigned char[]> stage(new unsigned char[n]);
    Counts c = replay(rec, stage.get(), n);
    check_releases(rec,c);
    require(std::equal(ref.begin(), ref.end(), stage.get()), "pre-RLE1 bytes differ");
    const Bytes output = expand_rle(stage.get(), n);
    require(output == decoded, "final bytes differ");
    std::ifstream src(coded, std::ios::binary);
    src.seekg(10); // BZh9, 6-byte block magic, then four big-endian CRC bytes.
    U32 stored_crc = 0;
    for (unsigned i = 0; i < 4; ++i) {
        int b = src.get();
        require(b >= 0, "short CRC");
        stored_crc = (stored_crc << 8) | static_cast<U32>(b);
    }
    require(block_crc(output) == stored_crc, "bzip2 block CRC disagrees");
    std::cout << id << '\t' << n << '\t' << output.size() << '\t' << m << '\t' << c.long_words
              << '\t' << c.direct << '\t' << c.stored << '\t' << c.peak_pending << '\t' << c.peak_one_segment
              << '\t' << c.occupied_probe << '\t' << c.empty_probe << '\t' << 8*m << "\t128"
              << '\t' << 4*m << '\t' << 4*c.stored << '\t' << 4*c.occupied_probe << '\t' << 4*c.empty_probe
              << '\t' << std::hex << std::setw(8) << std::setfill('0') << stored_crc << std::dec << '\n';
}

int main(int argc, char **argv) {
    require(argc == 3, "usage: native_slots open-word-counts.tsv blocks/");
    std::ifstream in(argv[1]);
    std::string line;
    require(bool(std::getline(in, line)) && line.find("block\tadmitted\tn\tm\twords\t") == 0,
            "invalid input ledger");
    std::map<std::string,Prior> rows;
    while (std::getline(in,line)) {
        std::istringstream fields(line);
        std::string id;
        U32 admitted;
        Prior p{};
        require(bool(fields >> id >> admitted >> p.n >> p.m >> p.words) && admitted == 1, "bad prior row");
        require(rows.emplace(id,p).second, "duplicate block id");
    }
    require(rows.size() == 233, "incomplete prior");
    std::cout << "block\tpre_rle1_B\tdecoded_B\ttokens\tlong_words\tdirect\tstored\tpeak_pending"
                 "\tpeak_one_segment\toccupied_probes\tempty_probes\tpayload_B\theader_B"
                 "\tslot_initialize_B\tslot_place_B\tslot_occupied_read_B\tslot_empty_read_B\tcrc32_bzip2\n";
    for (const auto &[id,p] : rows) count(argv[2], id, p);
}

// Independent dense-FL verifier. Reuse the pinned group-ranking recorder;
// hand only (m, mark, u, v, real spelling length) to the online checker.
// All u32 fields use little-endian encoding. Each file is one block in queued
// event order. Reindex by destination v to replay the retained-row order.
#include "record.hpp"

static void write_u32(std::ostream &out, U32 value) {
    for (unsigned shift = 0; shift != 32; shift += 8)
        out.put(static_cast<char>((value >> shift) & 255));
}

static void export_block(const fs::path &dir, const fs::path &traces,
                         const std::string &id, Prior prior) {
    std::ifstream ref(dir / (id + ".block"), std::ios::binary);
    std::array<U8, 4> header{};
    ref.read(reinterpret_cast<char *>(header.data()), 4);
    need(ref.good() && header[3] == 0, "bad block header");
    U32 primary = header[0] | (U32(header[1]) << 8) | (U32(header[2]) << 16);
    Bytes decoded{std::istreambuf_iterator<char>(ref), {}};
    Bytes stage = rle1(decoded);
    need(expand_rle(stage) == decoded, "reference RLE1 differs");

    fs::path coded = dir / (id + ".coded");
    auto recording = record(original_column(coded, primary, 900000), primary, stage, prior);
    std::ifstream input(coded, std::ios::binary);
    input.seekg(10);
    U32 crc = 0;
    for (unsigned i = 0; i < 4; ++i) {
        int byte = input.get();
        need(byte >= 0, "missing stored CRC");
        crc = (crc << 8) | U32(byte);
    }
    need(block_crc(decoded) == crc, "block CRC differs");

    std::ofstream out(traces / (id + ".wire"), std::ios::binary);
    write_u32(out, recording.m);
    write_u32(out, recording.mark);
    for (const Event &e : recording.events) {
        write_u32(out, e.src);
        write_u32(out, e.dst);
        write_u32(out, recording.words.at(e.code).size());
    }
    out.close();
    need(bool(out), "writing trace failed");
}

int main(int argc, char **argv) {
    try {
        need(argc == 4, "usage: extract_events OPEN_WORD_COUNTS BLOCK_DIR TRACE_DIR");
        std::ifstream in(argv[1]);
        std::string line;
        need(bool(std::getline(in, line)) && line.find("block\tadmitted\tn\tm\twords\t") == 0,
             "bad ledger");
        fs::create_directories(argv[3]);
        std::set<std::string> seen;
        while (std::getline(in, line)) {
            std::istringstream row(line);
            std::string id;
            U32 admitted;
            Prior p{};
            need(bool(row >> id >> admitted >> p.n >> p.m >> p.words) && admitted == 1,
                 "unexpected ledger row");
            need(seen.insert(id).second, "duplicate ledger block");
            export_block(argv[2], argv[3], id, p);
        }
        need(seen.size() == 233, "incomplete Open ledger");
    } catch (const std::exception &e) {
        std::cerr << "FAIL: " << e.what() << '\n';
        return 1;
    }
}

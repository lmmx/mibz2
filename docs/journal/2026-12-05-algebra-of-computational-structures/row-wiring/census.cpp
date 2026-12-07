// Offline oracle only. Reuse the frozen circular gap matcher and input reader
// verbatim, including their invariants. No decoder target includes this file.
// The build script extracts the prior translation unit up to its corpus
// driver. That preserves its exact matcher and ledger reader without importing main.
#include "prior_wire.hpp"
#include "terminal.hpp"
#include "propagation.hpp"

void print_terminal(const TerminalStats& s) {
    std::cout << '\t' << s.anchors_fit << '\t' << s.bad_windows << '\t' << s.linear_pieces
              << '\t' << s.old_windows << '\t' << s.old_windows_fit << '\t' << s.old_chains_fit;
}

void screen_block(const fs::path& dir, const std::string& id, const Prior& reference, bool propagate) {
    std::ifstream input(dir / (id + ".block"), std::ios::binary);
    std::array<unsigned char, 4> header{};
    input.read(reinterpret_cast<char*>(header.data()), header.size());
    insist(bool(input) && !header[3], "bad block header: " + id);
    const int primary = header[0] | (int(header[1]) << 8) | (int(header[2]) << 16);
    const Bytes decoded{std::istreambuf_iterator<char>(input), {}};
    const Bytes text = rle1(decoded);
    const Bytes last = original_column(dir / (id + ".coded"), primary, 900000);
    const int n = static_cast<int>(text.size());
    insist(n == reference.n && n == int(last.size()) && primary < n, "extent mismatch: " + id);

    // Rank only the same retained rows as Open<16>. A marked thick run
    // contributes the primary row and keeps its neighbours unretained.
    Ints rank(n, -1);
    Bytes row_byte;
    int records = 0, kept_pieces = 0;
    for (int begin = 0; begin < n;) {
        int end = begin + 1;
        while (end < n && last[end] == last[begin]) ++end;
        const int width = end - begin;
        records += (width + 126) / 127;
        const bool thin = width <= 16;
        kept_pieces += thin || (begin <= primary && primary < end);
        for (int i = begin; i < end; ++i) {
            if (thin || i == primary) {
                rank[i] = static_cast<int>(row_byte.size());
                row_byte.push_back(last[i]);
            }
        }
        begin = end;
    }
    const int m = static_cast<int>(row_byte.size());
    insist(m == reference.m && m >= 16, "retained mismatch: " + id);
    Bytes anchor(m, 0);
    for (int k = 0; k < 16; ++k) anchor[(rank[primary] + k * m / 16) % m] = 1;

    // Build the inverse LF independently from stable counting. The lap is a
    // verifier's coordinate map; the production order only reads the records.
    std::array<int, 256> count{}, cursor{};
    for (auto byte : last) ++count[byte];
    std::exclusive_scan(count.begin(), count.end(), cursor.begin(), 0);
    Ints next(n);
    for (int i = 0; i < n; ++i) next[cursor[last[i]]++] = i;

    std::map<std::string, int> ids;
    std::vector<std::string> spellings;
    Ints lap_word, row_word(m, -1), cuts{0};
    Bytes native(n + 1, 0);
    int start = 0, row = primary;
    for (int end = 1; end <= n; ++end) {
        row = next[row];
        insist(last[row] == text[end - 1] && ((row == primary) == (end == n)),
               "decoded reference or full marked lap mismatch: " + id);
        const int j = rank[row];
        if (j < 0) continue;
        const auto entry = ids.emplace(std::string(text.begin() + start, text.begin() + end),
                                       static_cast<int>(ids.size()));
        if (entry.second) spellings.push_back(entry.first->first);
        const int word = entry.first->second;
        insist(row_word[j] < 0 && row_byte[j] == static_cast<unsigned char>(spellings[word].back()),
               "destination rank or final byte mismatch: " + id);
        row_word[j] = word;
        lap_word.push_back(word);
        native[end] = 1;
        if (anchor[j]) cuts.push_back(end);
        start = end;
    }
    insist(int(lap_word.size()) == m && cuts.size() == 17 && cuts.back() == n &&
           start == n && int(spellings.size()) == reference.words, "prior word ledger mismatch: " + id);

    if (propagate) {
        const auto p = propagation_screen(text, spellings, row_word, lap_word);
        std::cout << id << '\t' << p.rounds << '\t' << p.types << '\t' << p.ends << '\t'
                  << p.windows << '\t' << p.bidirectional_windows << '\t' << p.first_begin
                  << '\t' << p.first_end << '\t' << p.first_byte << '\n';
        return;
    }

    const std::set<std::string> dictionary(spellings.begin(), spellings.end());
    const Bytes forced = EndMatches(dictionary).uncovered(text);
    std::vector<Bytes> demand(16);
    int compulsory = 0;
    for (int s = 0; s < 16; ++s) {
        for (int i = cuts[s] + 1; i <= cuts[s + 1]; ++i) {
            if (!forced[i]) continue;
            insist(native[i], "compulsory end absent from native parse: " + id);
            demand[s].push_back(text[i - 1]);
            ++compulsory;
        }
    }
    Bytes bucket_byte = row_byte;
    std::sort(bucket_byte.begin(), bucket_byte.end());  // offline control only
    const auto bucket = terminal_screen(bucket_byte, demand);
    const auto arrival = terminal_screen(row_byte, demand);
    const auto saturated = saturated_screen(text, spellings, row_word, lap_word);
    insist(bucket.old_windows == arrival.old_windows && !bucket.old_windows_fit &&
           !bucket.old_chains_fit, "ascending-bucket control failed: " + id);
    std::cout << id << '\t' << n << '\t' << m << '\t' << spellings.size() << '\t' << records
              << '\t' << kept_pieces << '\t' << compulsory;
    print_terminal(bucket);
    print_terminal(arrival);
    std::cout << '\t' << saturated.types << '\t' << saturated.ends << '\t' << saturated.windows
              << '\t' << saturated.max_bucket_windows << '\t' << saturated.bidirectional_windows
              << '\t' << saturated.first_begin << '\t' << saturated.first_end
              << '\t' << saturated.first_byte << '\n';
}

int main(int argc, char** argv) {
    if (argc != 3 && argc != 4) {
        std::cerr << "usage: census open-word-counts.tsv BLOCKS_DIR [first-ledger.tsv]\n";
        return 2;
    }
    const auto prior = load_prior(argv[1]);
    insist(prior.size() == 233, "incomplete Open word ledger");
    if (argc == 4) {
        // Exactly the follow-up rule in propagation-registration.md.
        std::ifstream ledger(argv[3]);
        std::string line;
        insist(bool(std::getline(ledger, line)), "missing first ledger");
        auto split_row = [](const std::string& line) {
            std::istringstream fields(line);
            std::vector<std::string> values;
            for (std::string value; std::getline(fields, value, '\t');) values.push_back(value);
            return values;
        };
        const auto names = split_row(line);
        const auto col = std::find(names.begin(), names.end(), "oriented_bad_windows");
        insist(col != names.end() && names.front() == "block", "wrong first ledger");
        std::set<std::string> seen, selected;
        while (std::getline(ledger, line)) {
            const auto values = split_row(line);
            insist(values.size() == names.size() && prior.count(values.front()) &&
                   seen.insert(values.front()).second, "invalid block ledger row");
            if (std::stoi(values[col - names.begin()]) <= 16) selected.insert(values.front());
        }
        insist(seen.size() == prior.size(), "incomplete first ledger");
        std::cout << "block\trounds\tforced_types\tforced_ends\tstable_bad_windows"
                     "\toriented_bad_windows\tfirst_begin\tfirst_end\tfirst_byte\n";
        for (const auto& id : selected) screen_block(argv[2], id, prior.at(id), true);
        return 0;
    }
    std::cout << "block\tn\tm\twords\trecords\tkept_pieces\tcompulsory";
    for (const auto* order : {"bucket", "arrival"})
        for (const auto* field : {"anchors_fit", "bad_windows", "linear_pieces", "old_windows",
                                   "old_windows_fit", "old_chains_fit"})
            std::cout << '\t' << order << '_' << field;
    std::cout << "\tsaturated_types\tsaturated_ends\tstable_bad_windows\tmax_single_bucket_windows"
                 "\toriented_bad_windows\tfirst_begin\tfirst_end\tfirst_byte\n";
    for (const auto& [id, reference] : prior) screen_block(argv[2], id, reference, false);
}

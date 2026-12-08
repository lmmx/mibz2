#include "encountered.hpp"
#include "pair_windows.hpp"

Bytes combined(const Bytes &first, const Bytes &second) {
    Bytes holes = first;
    for (size_t i = 0; i < holes.size(); ++i) holes[i] &= second[i];
    return holes;
}

Bytes holes_for(const Bytes &text, const Dictionary &words) {
    return words.empty() ? Bytes(text.size() + 1, 1) : EndMatches(words).uncovered(text);
}

using Window = std::pair<int,int>;  // terminal positions (first, last]
std::vector<Window> single_windows(const Lap &lap, const Bytes &holes) {
    std::vector<Window> windows;
    for (size_t seg = 1; seg < lap.cuts.size(); ++seg) {
        int begin = lap.cuts[seg - 1];
        SegmentStats segment;
        for (int g = begin + 1; g <= lap.cuts[seg]; ++g) {
            if (!holes[g]) continue;
            int before = segment.witnesses16;
            segment.push(lap.text[g - 1]);
            if (segment.witnesses16 > before) {
                windows.emplace_back(begin, g);
                begin = g;
            }
        }
    }
    return windows;
}

int remains_in(const Lap &lap, const Bytes &holes, Window window) {
    Decreasing chain;
    for (int g = window.first + 1; g <= window.second; ++g)
        if (holes[g] && chain.push(lap.text[g - 1]) >= 17) return 1;
    return 0;
}

void report(const std::string &id, const std::string &arm, const Lap &lap,
            const Bytes &old, const std::vector<Window> &baseline,
            const Bytes &holes, const Bytes &pair_basis, const Dictionary &offered,
            const fs::path &dump) {
    const auto windows = single_windows(lap, holes);
    const int old_count = std::accumulate(old.begin() + 1, old.end(), 0);
    const int count = std::accumulate(holes.begin() + 1, holes.end(), 0);
    int pairs = 0, intact = 0, robust = 0, added = 0, payload = 0;
    for (size_t s = 1; s < lap.cuts.size(); ++s)
        pairs += count_pair_windows(lap.text, pair_basis, lap.cuts[s - 1], lap.cuts[s]);
    for (Window window : baseline) {
        intact += remains_in(lap, holes, window);
        robust += count_pair_windows(lap.text, pair_basis, window.first, window.second) > 0;
    }
    for (const auto &word : offered) {
        if (word.size() == 1 || lap.native.count(word)) continue;
        ++added;
        payload += int(word.size());
    }
    if (!dump.empty()) {
        // One byte for gap g following byte g-1, including g=n. 1 = compulsory.
        std::ofstream out(dump / (id + "." + arm + ".gaps"), std::ios::binary);
        out.write(reinterpret_cast<const char *>(holes.data() + 1), holes.size() - 1);
        insist(bool(out), "gap dump failed");
    }
    std::cout << id << '\t' << arm << '\t' << lap.text.size() << '\t' << lap.returns
        << '\t' << old_count << '\t' << old_count - count << '\t' << count
        << '\t' << baseline.size() << '\t' << baseline.size() - intact << '\t' << windows.size()
        << '\t' << robust << '\t' << pairs << '\t' << std::max(0, pairs - 16)
        << '\t' << added << '\t' << payload << '\t' << 4 * added << '\n';
}

int main(int argc, char **argv) {
    insist(argc == 4 || argc == 5, "usage: census open-word-counts.tsv blocks producer [gap-dir]");
    selfcheck();
    const Ledger ledger = load_prior(argv[1]);
    insist(ledger.size() == 233, "incomplete admission ledger");
    const fs::path dump = argc == 5 ? argv[4] : "";
    if (!dump.empty()) fs::create_directories(dump);
    std::cout << "block\tarm\tlap\treturns\told_ends\tbridged\tends\told_windows"
                 "\told_windows_lost\twindows\told_windows_with_pair_witness\tpair_windows"
                 "\tpair_windows_after_16_cuts\tadded_words\tadded_payload_B\tadded_offsets_B\n";
    for (const auto &[id, prior] : ledger) {
        const Lap lap = recover(argv[2], argv[3], id, prior);
        const Bytes old = holes_for(lap.text, lap.native);
        const Bytes g = combined(old, holes_for(lap.text, lap.rules));
        const Bytes x = combined(old, holes_for(lap.text, lap.extended));
        const Bytes b = combined(old, holes_for(lap.text, lap.pairs));
        const Bytes all = combined(combined(g, x), b);
        const auto baseline = single_windows(lap, old);
        auto emit = [&](const std::string &arm, const Bytes &holes, const Bytes &basis,
                        const Dictionary &offered) {
            report(id, arm, lap, old, baseline, holes, basis, offered, dump);
        };
        emit("native", old, old, {});
        emit("rules", g, g, lap.rules);
        emit("source", x, old, lap.extended);
        emit("bigrams", b, old, lap.pairs);
        auto united = lap.extended;
        united.insert(lap.pairs.begin(), lap.pairs.end());
        united.insert(lap.rules.begin(), lap.rules.end());
        emit("union", all, g, united);
    }
}

// Registered secondary diagnostic. Columns w00..w31 follow primary text order.
#include "encountered.hpp"
#include "parse_windows.hpp"
#include <bitset>
#include <iomanip>

int main(int argc, char **argv) {
    insist(argc == 4, "usage: parse_census open-word-counts.tsv blocks producer");
    const Ledger ledger = load_prior(argv[1]);
    insist(ledger.size() == 233, "incomplete admission ledger");
    std::cout << "block\tlap\tmax_word\tcertified\tafter_16_cuts";
    for (int j = 0; j < 32; ++j)
        std::cout << "\tw" << std::setw(2) << std::setfill('0') << j;
    std::cout << '\n';
    for (const auto &[id, prior] : ledger) {
        const Lap lap = recover(argv[2], argv[3], id, prior);
        auto words = lap.native;
        for (const auto *dictionary : {&lap.extended, &lap.pairs, &lap.rules})
            words.insert(dictionary->begin(), dictionary->end());
        size_t longest = 1;
        for (const auto &word : words) longest = std::max(longest, word.size());
        const ParseWindows checker(words, int(lap.text.size()));
        const std::bitset<32> success(checker.screen(lap.text));
        const int count = int(success.count());
        std::cout << id << '\t' << lap.text.size() << '\t' << longest << '\t' << count
                  << '\t' << std::max(0, count - 16);
        for (int j = 0; j < 32; ++j) std::cout << '\t' << success[j];
        std::cout << '\n';
    }
}

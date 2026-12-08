#include "encountered.hpp"
#include "parse_windows.hpp"

int main(int argc, char **argv) {
    insist(argc == 4, "usage: greedy_census open-word-counts.tsv blocks producer");
    const Ledger ledger = load_prior(argv[1]);
    insist(ledger.size() == 233, "incomplete admission ledger");
    std::cout << "block\tlap\tcertified\tafter_16_cuts\twindow_end_gaps\n";
    for (const auto &[id, prior] : ledger) {
        const Lap lap = recover(argv[2], argv[3], id, prior);
        const Dictionary words = lap.all_words();
        const ParseWindows checker(words, int(lap.text.size()));
        const auto ends = checker.greedy(lap.text, 17);
        std::cout << id << '\t' << prior.n << '\t' << ends.size()
                  << '\t' << std::max(0, int(ends.size()) - 16) << '\t';
        bool first = true;
        for (int end : ends) {
            if (!first) std::cout << ',';
            std::cout << end;
            first = false;
        }
        std::cout << '\n';
    }
}

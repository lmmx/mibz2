#ifndef MIBZ2_JOURNAL_ROW_WIRING_PROPAGATION_HPP
#define MIBZ2_JOURNAL_ROW_WIRING_PROPAGATION_HPP

#include "saturated.hpp"

struct PropagationStats : SaturatedStats {
    int rounds = 0;  // productive simultaneous rounds, including initial saturation
};

namespace row_wiring_propagation {

struct Closure {
    std::vector<bool> forced;
    int rounds = 0;
};

inline Closure closure(const std::vector<unsigned char>& text,
                       const row_wiring_saturation::Inventory& inv) {
    Closure result{std::vector<bool>(inv.words.size())};
    std::vector<bool> occupied(text.size(), false);
    for (;;) {
        const auto free_count = row_wiring_saturation::circular_counts(text, inv.words, &occupied);
        bool changed = false;
        for (std::size_t w = 0; w < inv.words.size(); ++w) {
            if (result.forced[w]) continue;
            if (free_count[w] < inv.supply[w])
                throw std::logic_error("forced placements excluded an unforced native site");
            if (free_count[w] == inv.supply[w]) {
                // All remaining tokens of this type must use distinct free
                // sites. Equality identifies every such site simultaneously.
                changed = true;
                result.forced[w] = true;
            }
        }
        if (!changed) break;
        ++result.rounds;
        std::size_t offset = 0;
        for (int w : inv.lap) {
            const auto end = offset + inv.words[w].size();
            if (result.forced[w])
                std::fill(occupied.begin() + offset, occupied.begin() + end, true);
            offset = end;
        }
    }
    return result;
}

}  // namespace row_wiring_propagation

inline PropagationStats propagation_screen(const std::vector<unsigned char>& text,
                                           const std::vector<std::string>& spellings,
                                           const std::vector<int>& row_word,
                                           const std::vector<int>& lap_word) {
    const auto inv = row_wiring_saturation::inventory(text, spellings, row_word, lap_word);
    const auto closed = row_wiring_propagation::closure(text, inv);
    return {row_wiring_saturation::score(inv, closed.forced), closed.rounds};
}
#endif

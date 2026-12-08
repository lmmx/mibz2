#include "propagation.hpp"

#include <iostream>
#include <set>

using Bytes = std::vector<unsigned char>;
using Tape = std::vector<int>;
using row_wiring_saturation::Inventory;

static void require(bool value) {
    if (!value) throw std::runtime_error("propagation check failed");
}

static int free_starts(const Bytes& text, const std::string& word,
                       const std::vector<bool>& blocked) {
    int count = 0;
    for (std::size_t start = 0; start < text.size(); ++start) {
        std::size_t i = 0;
        while (i < word.size()) {
            const auto position = (start + i) % text.size();
            if (blocked[position] || text[position] != static_cast<unsigned char>(word[i])) break;
            ++i;
        }
        count += i == word.size();
    }
    return count;
}

// Independently list all cyclic placements of the whole physical inventory.
static void check_every_parse(const Bytes& text, const Inventory& inv,
                              const std::vector<bool>& forced, long& parses) {
    std::set<std::pair<int,int>> claimed;
    int start = 0;
    for (int w : inv.lap) {
        if (forced[w]) claimed.emplace(start, w);
        start += static_cast<int>(inv.words[w].size());
    }
    Tape arrangement = inv.lap;
    std::sort(arrangement.begin(), arrangement.end());
    do {
        for (size_t origin = 0; origin < text.size(); ++origin) {
            std::set<std::pair<int,int>> used;
            size_t index = origin;
            bool matches = true;
            for (int w : arrangement) {
                used.emplace(static_cast<int>(index % text.size()), w);
                for (unsigned char c : inv.words[w]) {
                    if (c != text[index % text.size()]) matches = false;
                    ++index;
                }
            }
            if (!matches) continue;
            ++parses;
            require(std::includes(used.begin(), used.end(), claimed.begin(), claimed.end()));
        }
    } while (std::next_permutation(arrangement.begin(), arrangement.end()));
}

// The naive round scanner tests every start and character of every unsolved
// spelling. Mutate occupancy only after testing all types in the round.
static int independent_closure(const Bytes& text, const Inventory& inv,
                               std::vector<bool>& forced) {
    int rounds = 0;
    for (;;) {
        std::vector<bool> blocked(text.size());
        size_t offset = 0;
        for (int w : inv.lap) {
            for (size_t i = 0; i < inv.words[w].size(); ++i)
                blocked[offset++] = forced[w];
        }
        auto next = forced;
        for (size_t w = 0; w < inv.words.size(); ++w)
            if (!forced[w]) next[w] = free_starts(text, inv.words[w], blocked) == inv.supply[w];
        if (forced == next) return rounds;
        ++rounds;
        forced = std::move(next);
    }
}

int main() {
    long counts = 0, inventories = 0, parses = 0, grew = 0;
    int deepest = 0;
    for (int n = 1; n <= 6; ++n) {
        std::vector<std::string> patterns;
        for (int len = 1; len <= n; ++len) {
            for (int bits = 0; bits < (1 << len); ++bits) {
                std::string word(len, 0);
                for (int k = 0; k < len; ++k) if (bits & (1 << k)) word[k] = char(231);
                patterns.push_back(word);
            }
        }
        for (int bits = 0; bits < (1 << n); ++bits) {
            Bytes text(n);
            for (int i = 0; i < n; ++i) text[i] = (bits & (1 << i)) ? 231 : 0;
            for (int mask = 0; mask < (1 << n); ++mask) {
                std::vector<bool> occupied(n);
                for (int i = 0; i < n; ++i) occupied[i] = (mask & (1 << i)) != 0;
                const auto found = row_wiring_saturation::circular_counts(text, patterns, &occupied);
                for (size_t k = 0; k < patterns.size(); ++k) {
                    require(found[k] == free_starts(text, patterns[k], occupied));
                    ++counts;
                }
            }
            for (int cuts = 0; cuts < (1 << (n-1)); ++cuts) {
                // Give every native token its own ID, including equal spellings.
                std::vector<std::string> words;
                Tape lap;
                int start = 0;
                for (int i = 1; i <= n; ++i) {
                    if (i < n && !(cuts & (1 << (i-1)))) continue;
                    lap.push_back(static_cast<int>(words.size()));
                    words.emplace_back(text.begin() + start, text.begin() + i);
                    start = i;
                }
                const Tape reverse(lap.rbegin(), lap.rend());
                const auto inv = row_wiring_saturation::inventory(text, words, reverse, lap);
                const auto result = row_wiring_propagation::closure(text, inv);
                std::vector<bool> forced(inv.words.size());
                require(result.rounds == independent_closure(text, inv, forced));
                require(result.forced == forced);
                require(result.rounds <= static_cast<int>(inv.words.size()));
                check_every_parse(text, inv, forced, parses);
                const auto scored = propagation_screen(text, words, reverse, lap);
                const auto want = row_wiring_saturation::score(inv, forced);
                require(scored.rounds == result.rounds && scored.ends == want.ends &&
                        scored.types == want.types && scored.windows == want.windows &&
                        scored.bidirectional_windows == want.bidirectional_windows);
                ++inventories;
                if (result.rounds > 1) ++grew;
                deepest = std::max(deepest, result.rounds);
            }
        }
    }
    require(grew > 0 && deepest >= 3);
    std::cout << counts << " circular free-site counts, " << inventories
              << " inventories, " << parses << " exact cyclic parses, "
              << grew << " inventories propagated, max productive rounds " << deepest << '\n';
}

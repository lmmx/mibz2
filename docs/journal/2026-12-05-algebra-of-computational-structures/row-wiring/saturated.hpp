#ifndef MIBZ2_JOURNAL_ROW_WIRING_SATURATED_HPP
#define MIBZ2_JOURNAL_ROW_WIRING_SATURATED_HPP

#include <algorithm>
#include <array>
#include <cstring>
#include <map>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

struct SaturatedStats {
    int types = 0;    // distinct supplied spellings with no unused circular occurrence
    int ends = 0;     // their native occurrences
    int windows = 0;  // disjoint bad windows, tested against all buckets separately
    int bidirectional_windows = 0; // each bucket may choose either direction per fragment
    int first_begin = 0;   // 1-based native token ordinals of the first such failure
    int first_end = 0;
    int first_byte = -1;   // bucket with neither direction left
    int max_bucket_windows = 0;  // maximum disjoint bad windows on any single byte
};

namespace row_wiring_saturation {

struct Node {
    std::map<unsigned char, int> children;
    int failure = 0;
    int visits = 0;
};

inline int advance(const std::vector<Node>& nodes, int state, unsigned char byte) {
    for (;;) {
        const auto next = nodes[state].children.find(byte);
        if (next != nodes[state].children.end()) return next->second;
        if (state == 0) return 0;
        state = nodes[state].failure;
    }
}

// Count overlapping ending positions of every pattern, including seam matches.
// Scan a suffix to warm the automaton, count exactly n endpoints, and propagate
// state visits up the failure tree so all suffix patterns see a hit.
inline std::vector<int> circular_counts(const std::vector<unsigned char>& text,
                                        const std::vector<std::string>& words,
                                        const std::vector<bool>* occupied = nullptr) {
    if (occupied && occupied->size() != text.size())
        throw std::invalid_argument("occupied bytes do not index the lap");
    std::vector<Node> nodes(1);
    std::vector<int> terminal;
    std::size_t longest = 0;
    for (const auto& word : words) {
        if (word.empty() || word.size() > text.size())
            throw std::invalid_argument("a wired word must fit on the lap");
        longest = std::max(longest, word.size());
        int state = 0;
        for (unsigned char c : word) {
            auto it = nodes[state].children.find(c);
            if (it == nodes[state].children.end()) {
                const int child = static_cast<int>(nodes.size());
                nodes[state].children.emplace(c, child);
                nodes.emplace_back();
                state = child;
            } else {
                state = it->second;
            }
        }
        terminal.push_back(state);
    }
    std::vector<int> breadth;
    for (const auto& edge : nodes[0].children) breadth.push_back(edge.second);
    for (std::size_t i = 0; i < breadth.size(); ++i) {
        const int parent = breadth[i];
        for (const auto& edge : nodes[parent].children) {
            nodes[edge.second].failure = advance(nodes, nodes[parent].failure, edge.first);
            breadth.push_back(edge.second);
        }
    }
    int state = 0;
    auto step = [&](std::size_t i) {
        state = occupied && (*occupied)[i] ? 0 : advance(nodes, state, text[i]);
    };
    if (longest > 1) {
        for (auto i = text.size() - (longest - 1); i < text.size(); ++i) step(i);
    }
    for (std::size_t i = 0; i < text.size(); ++i) {
        step(i);
        ++nodes[state].visits;
    }
    for (auto it = breadth.rbegin(); it != breadth.rend(); ++it)
        nodes[nodes[*it].failure].visits += nodes[*it].visits;
    std::vector<int> counts;
    for (int t : terminal) counts.push_back(nodes[t].visits);
    return counts;
}

inline bool take(const std::vector<int>& positions, int& cursor) {
    const auto found = std::upper_bound(positions.begin(), positions.end(), cursor);
    if (found == positions.end()) return false;
    cursor = *found;
    return true;
}

inline bool take_reverse(const std::vector<int>& positions, int& cursor) {
    const auto after = std::lower_bound(positions.begin(), positions.end(), cursor);
    if (after == positions.begin()) return false;
    cursor = *(after - 1);
    return true;
}

struct Inventory {
    std::vector<std::string> words;
    std::vector<int> lap, supply;
    std::vector<std::vector<int>> positions;
};

inline Inventory inventory(const std::vector<unsigned char>& text,
                           const std::vector<std::string>& spellings,
                           const std::vector<int>& row_word,
                           const std::vector<int>& lap_word) {
    if (text.empty() || row_word.size() != lap_word.size())
        throw std::invalid_argument("expected a nonempty full marked lap");

    // Merge spelling aliases before counting supply. An unreferenced
    // expansion-table entry is not a physical event.
    std::vector<int> canonical(spellings.size(), -1);
    std::map<std::string, int> names;
    std::vector<std::string> words;
    auto name = [&](int id) {
        int& cached = canonical.at(id);
        if (cached == -1) {
            const auto entry = names.emplace(spellings[id], static_cast<int>(words.size()));
            if (entry.second) words.push_back(spellings[id]);
            cached = entry.first->second;
        }
        return cached;
    };
    std::vector<int> row, lap;
    row.reserve(row_word.size());
    lap.reserve(lap_word.size());
    for (int id : row_word) row.push_back(name(id));
    std::size_t offset = 0;
    for (int id : lap_word) {
        const int w = name(id);
        const auto& bytes = words[w];
        if (bytes.empty() || bytes.size() > text.size() - offset ||
            std::memcmp(text.data() + offset, bytes.data(), bytes.size()) != 0)
            throw std::invalid_argument("native spelling differs from marked lap");
        offset += bytes.size();
        lap.push_back(w);
    }
    if (offset != text.size()) throw std::invalid_argument("native lap is incomplete");

    std::vector<std::vector<int>> positions(words.size());
    for (int i = 0; i < static_cast<int>(row.size()); ++i) positions[row[i]].push_back(i);
    std::vector<int> supply(words.size());
    for (int w : lap) ++supply[w];
    for (std::size_t w = 0; w < words.size(); ++w)
        if (supply[w] != static_cast<int>(positions[w].size()))
            throw std::invalid_argument("physical inventory differs from lap");
    return {std::move(words), std::move(lap), std::move(supply), std::move(positions)};
}

// Score any sound set of types whose occurrences are fixed to their native sites.
inline SaturatedStats score(const Inventory& inventory, const std::vector<bool>& saturated) {
    const auto& words = inventory.words;
    const auto& lap = inventory.lap;
    const auto& positions = inventory.positions;
    SaturatedStats result;
    for (std::size_t w = 0; w < words.size(); ++w) {
        if (saturated[w]) {
            ++result.types;
            result.ends += inventory.supply[w];
        }
    }
    std::array<int, 256> cursor, one_cursor, one_windows{};
    cursor.fill(-1);
    one_cursor.fill(-1);
    // An exhausted ascending cursor has value m; an exhausted descending
    // cursor is -1. Either sentinel continues to fail until a window closes.
    const int m = static_cast<int>(lap.size());
    std::array<int, 256> ascending, descending;
    ascending.fill(-1);
    descending.fill(m);
    int window_begin = 0;
    for (int index = 0; index < m; ++index) {
        const int w = lap[index];
        if (!saturated[w]) continue;
        const auto a = static_cast<unsigned char>(words[w].back());
        if (!take(positions[w], cursor[a])) {
            // The failed demand belongs to the window just closed. Its
            // successor is the first possible member of a disjoint witness.
            ++result.windows;
            cursor.fill(-1);
        }
        if (window_begin == 0) window_begin = index + 1;
        if (!take(positions[w], ascending[a])) ascending[a] = m;
        if (!row_wiring_saturation::take_reverse(positions[w], descending[a]))
            descending[a] = -1;
        if (ascending[a] == m && descending[a] == -1) {
            if (result.bidirectional_windows == 0) {
                result.first_begin = window_begin;
                result.first_end = index + 1;
                result.first_byte = a;
            }
            ++result.bidirectional_windows;
            ascending.fill(-1);
            descending.fill(m);
            window_begin = 0;
        }
        if (!take(positions[w], one_cursor[a])) {
            ++one_windows[a];
            one_cursor[a] = -1;
        }
    }
    result.max_bucket_windows = *std::max_element(one_windows.begin(), one_windows.end());
    return result;
}

}  // namespace row_wiring_saturation

// A producer event is consumed once and emits its entire spelling. row_word
// gives the incoming word at each retained row in increasing destination rank.
// The test grants free interleaving between bytes and a fresh copy of every
// bucket stream to each fragment. A fragment still pops one forward FIFO.
inline SaturatedStats saturated_screen(const std::vector<unsigned char>& text,
                                       const std::vector<std::string>& spellings,
                                       const std::vector<int>& row_word,
                                       const std::vector<int>& lap_word) {
    const auto inv = row_wiring_saturation::inventory(text, spellings, row_word, lap_word);
    const auto occurs = row_wiring_saturation::circular_counts(text, inv.words);
    std::vector<bool> saturated(inv.words.size());
    for (std::size_t w = 0; w < inv.words.size(); ++w) {
        if (inv.supply[w] > occurs[w]) throw std::invalid_argument("missing native occurrence");
        saturated[w] = inv.supply[w] > 0 && inv.supply[w] == occurs[w];
    }
    return row_wiring_saturation::score(inv, saturated);
}
#endif

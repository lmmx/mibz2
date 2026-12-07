#include "saturated.hpp"

#include <iostream>
#include <set>

using Bytes = std::vector<unsigned char>;
using Tape = std::vector<int>;

static void require(bool test) {
    if (!test) throw std::runtime_error("saturation test failed");
}

// Independent brute-force overlapping circular occurrence count.
static int occurrences(const Bytes& text, const std::string& word) {
    int count = 0;
    for (size_t start = 0; start < text.size(); ++start) {
        size_t i = 0;
        while (i < word.size() && text[(start + i) % text.size()] ==
                                       static_cast<unsigned char>(word[i])) ++i;
        count += i == word.size();
    }
    return count;
}

// Test all subsets of ONE bucket stream as potential retained events. Used
// only on tiny tapes and independent of the checker's next-occurrence search.
static bool embeddable(const Tape& demand, const Tape& row,
                       const std::vector<std::string>& words, bool either = false) {
    std::set<char> alphabet;
    for (int w : demand) alphabet.insert(words[w].back());
    for (char a : alphabet) {
        Tape wanted, source;
        for (int w : demand) if (words[w].back() == a) wanted.push_back(w);
        for (int w : row) if (words[w].back() == a) source.push_back(w);
        bool possible = false;
        for (int mask = 0; mask < (1 << source.size()); ++mask) {
            Tape subset;
            for (size_t j = 0; j < source.size(); ++j)
                if (mask & (1 << j)) subset.push_back(source[j]);
            if (subset == wanted) { possible = true; break; }
            if (either && std::equal(subset.begin(), subset.end(),
                                     wanted.rbegin(), wanted.rend())) {
                possible = true;
                break;
            }
        }
        if (!possible) return false;
    }
    return true;
}

// A maximum collection of disjoint bad intervals by all starts and ends.
static int disjoint(const Tape& demand, const Tape& row,
                    const std::vector<std::string>& words, bool either = false) {
    std::vector<int> best(demand.size() + 1);
    for (size_t i = 0; i < demand.size(); ++i) {
        best[i + 1] = std::max(best[i + 1], best[i]);
        Tape window;
        for (size_t j = i; j < demand.size(); ++j) {
            window.push_back(demand[j]);
            if (!embeddable(window, row, words, either))
                best[j + 1] = std::max(best[j + 1], best[i] + 1);
        }
    }
    return best.back();
}

static void check_placements(const Bytes& text, const Tape& lap,
                             const std::vector<std::string>& words,
                             const std::vector<bool>& saturated, long& parses) {
    std::set<std::pair<size_t, int>> required;
    size_t start = 0;
    for (int w : lap) {
        if (saturated[w]) required.emplace(start, w);
        start += words[w].size();
    }
    Tape candidate = lap;
    std::sort(candidate.begin(), candidate.end());
    do {
        for (size_t origin = 0; origin < text.size(); ++origin) {
            std::set<std::pair<size_t, int>> placed;
            size_t index = origin;
            bool match = true;
            for (int w : candidate) {
                placed.emplace(index % text.size(), w);
                for (unsigned char c : words[w]) {
                    if (c != text[index % text.size()]) match = false;
                    ++index;
                }
            }
            if (!match) continue;
            ++parses;
            for (const auto& p : required) require(placed.count(p) != 0);
        }
    } while (std::next_permutation(candidate.begin(), candidate.end()));
}

int main() {
    long counts = 0, parses = 0, tapes = 0;
    for (int n = 1; n <= 7; ++n) {
        for (int mask = 0; mask < (1 << n); ++mask) {
            Bytes text(n);
            // NUL and high-bit bytes exercise the binary spelling paths.
            for (int i = 0; i < n; ++i) text[i] = (mask & (1 << i)) ? 231 : 0;
            std::vector<std::string> patterns;
            for (int len = 1; len <= n; ++len) {
                for (int bits = 0; bits < (1 << len); ++bits) {
                    std::string word(len, 0);
                    for (int k = 0; k < len; ++k) if (bits & (1 << k)) word[k] = char(231);
                    patterns.push_back(word);
                }
            }
            const auto found = row_wiring_saturation::circular_counts(text, patterns);
            for (size_t k = 0; k < patterns.size(); ++k) {
                require(found[k] == occurrences(text, patterns[k]));
                ++counts;
            }
            if (n > 5) continue;
            for (int cuts = 0; cuts < (1 << (n - 1)); ++cuts) {
                Tape lap;
                std::vector<std::string> words;
                int start = 0;
                for (int i = 1; i <= n; ++i) {
                    if (i < n && !(cuts & (1 << (i - 1)))) continue;
                    std::string word(text.begin() + start, text.begin() + i);
                    auto position = std::find(words.begin(), words.end(), word);
                    int id = static_cast<int>(position - words.begin());
                    if (position == words.end()) words.push_back(word);
                    lap.push_back(id);
                    start = i;
                }
                std::vector<bool> saturated;
                for (int w = 0; w < static_cast<int>(words.size()); ++w)
                    saturated.push_back(std::count(lap.begin(), lap.end(), w) ==
                                        occurrences(text, words[w]));
                check_placements(text, lap, words, saturated, parses);
                Tape fixed;
                for (int w : lap) if (saturated[w]) fixed.push_back(w);
                Tape row = lap;
                std::sort(row.begin(), row.end());
                do {
                    const auto s = saturated_screen(text, words, row, lap);
                    require(s.types == std::count(saturated.begin(), saturated.end(), true));
                    require(s.ends == static_cast<int>(fixed.size()));
                    require(s.windows == disjoint(fixed, row, words));
                    require(s.bidirectional_windows == disjoint(fixed, row, words, true));
                    if (s.bidirectional_windows > 0) {
                        require(s.first_begin > 0 && s.first_begin <= s.first_end);
                        require(s.first_end <= static_cast<int>(lap.size()));
                        Tape window;
                        for (int i = s.first_begin - 1; i < s.first_end; ++i) {
                            int w = lap[i];
                            if (saturated[w] && static_cast<unsigned char>(words[w].back()) ==
                                                    s.first_byte) window.push_back(w);
                        }
                        require(!embeddable(window, row, words, true));
                        window.pop_back();
                        require(embeddable(window, row, words, true));
                    } else {
                        require(s.first_begin == 0 && s.first_end == 0 && s.first_byte < 0);
                    }
                    int worst = 0;
                    for (unsigned char a : {0, 231}) {
                        Tape projection;
                        for (int w : fixed)
                            if (static_cast<unsigned char>(words[w].back()) == a)
                                projection.push_back(w);
                        worst = std::max(worst, disjoint(projection, row, words));
                    }
                    require(s.max_bucket_windows == worst);
                    ++tapes;
                } while (std::next_permutation(row.begin(), row.end()));
            }
        }
    }
    // Two different IDs for the same spelling must not force token identity.
    const auto alias = saturated_screen({'a','a'}, {"a","a","unused"}, {1,0}, {0,0});
    require(alias.types == 1 && alias.ends == 2 && !alias.windows);
    // All words end in a; each occurs only at its own position in the text.
    // The row order 0,2,1 disagrees with 0,1,2 in both orientations.
    const std::vector<std::string> three{"xa","ya","za"};
    const auto neither = saturated_screen({'x','a','y','a','z','a'}, three,
                                           {0,2,1}, {0,1,2});
    require(neither.bidirectional_windows == 1 && neither.first_begin == 1 &&
            neither.first_end == 3 && neither.first_byte == 'a');
    const auto reverse = saturated_screen({'x','a','y','a','z','a'}, three,
                                           {2,1,0}, {0,1,2});
    require(reverse.windows == 1 && reverse.bidirectional_windows == 0);
    std::cout << counts << " circular counts, " << parses << " native-or-refactored "
              << "cyclic parses, " << tapes << " producer tapes checked\n";
}

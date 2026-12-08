// C++17. Enumerate global circular parses independently of the DAG/trie.
#include "parse_windows.hpp"

#include <iostream>

using Text = std::vector<unsigned char>;

static void check(bool ok, const char* message) {
    if (!ok) throw std::runtime_error(message);
}

// Mask bit i selects the cut before text[i]. All literals are always legal.
static bool legal(const Text& text, int mask, const std::set<std::string>& words) {
    const int n = static_cast<int>(text.size());
    for (int start = 0; start < n; ++start) {
        if (!(mask & (1 << start))) continue;
        int p = start;
        std::string word;
        do {
            word.push_back(static_cast<char>(text[p]));
            p = (p + 1) % n;
        } while (!(mask & (1 << p)));
        if (word.size() > 1 && !words.count(word)) return false;
    }
    return true;
}

// Directly try every subset of the terminal keys inside this window, in order.
static int longest(const Text& text, int cut_mask, int a, int b) {
    int best = 0;
    const int n = static_cast<int>(text.size());
    for (int choice = 1; choice < (1 << (b - a)); ++choice) {
        int previous = 256, length = 0;
        bool decreasing = true;
        for (int e = a + 1; e <= b; ++e) {
            if (!(choice & (1 << (e - a - 1)))) continue;
            if (!(cut_mask & (1 << (e % n))) || text[e - 1] >= previous) {
                decreasing = false;
                break;
            }
            previous = text[e - 1];
            ++length;
        }
        if (decreasing) best = std::max(best, length);
    }
    return best;
}

// Direct reference for the unpartitioned recurrence. Compare literal strings
// at each possible start; try every unproved start and every word that could
// cross the proposed closing cut, without a trie, ring or reach maximum.
static std::vector<int> direct_closures(const Text& text, const std::set<std::string>& dict, int k) {
    const int n = static_cast<int>(text.size());
    auto word = [&](int start, int length) {
        if (length == 1) return true;
        std::string bytes;
        for (int j = 0; j < length; ++j) bytes.push_back(static_cast<char>(text[(n + start + j) % n]));
        return dict.count(bytes) != 0;
    };
    std::vector<std::vector<int>> tails(n + 1, std::vector<int>(k + 1, -1));
    std::vector<int> result;
    int a = 0;
    for (int g = 1; g <= n; ++g) {
        std::vector<int> common(k + 1, 256);
        for (int s = g - n; s < g; ++s) {
            if (!word(s, g - s)) continue;
            for (int d = 1; d <= k; ++d) common[d] = std::min(common[d], s <= a ? -1 : tails[s][d]);
        }
        for (int d = 1; d <= k; ++d) {
            const int key = text[g - 1];
            tails[g][d] = std::max(common[d], common[d - 1] > key ? key : -1);
        }
        bool closed = true;
        for (int s = g - n + 1; closed && s <= g; ++s) {
            if (s > a && tails[s][k] >= 0) continue;
            for (int len = g + 1 - s; len <= n; ++len) {
                if (word(s, len)) {
                    closed = false;
                    break;
                }
            }
        }
        if (closed) {
            result.push_back(g);
            a = g;
        }
    }
    return result;
}

int main() {
    unsigned long certificates = 0, comparisons = 0;
    unsigned long greedy_cases = 0, greedy_parse_checks = 0;
    for (int n = 1, power = 3; n <= 5; ++n, power *= 3) {
        for (int value = 0; value < power; ++value) {
            Text text(n);
            int rest = value;
            for (auto& c : text) {
                c = std::array<unsigned char, 3>{0, 128, 255}[rest % 3];
                rest /= 3;
            }
            std::set<std::string> seen;
            for (int start = 0; start < n; ++start) {
                seen.insert(std::string{static_cast<char>(text[start]),
                                        static_cast<char>(text[(start + 1) % n])});
            }
            std::vector<std::string> bigrams(seen.begin(), seen.end());
            for (int dict = 0; dict < (1 << bigrams.size()); ++dict) {
                std::set<std::string> words;
                for (std::size_t i = 0; i < bigrams.size(); ++i) {
                    if (dict & (1 << i)) words.insert(bigrams[i]);
                }
                // Over-lap entries must not increase H.
                words.insert(std::string(n + 1, static_cast<char>(255)));
                ParseWindows screen(words, n);
                std::vector<int> parses;
                for (int m = 1; m < (1 << n); ++m) {
                    if (legal(text, m, words)) parses.push_back(m);
                }
                for (int k = 1; k <= 3; ++k) {
                    const auto closures = screen.greedy(text, k);
                    check(closures == direct_closures(text, words, k), "unpartitioned closure disagreement");
                    ++greedy_cases;
                    int a = 0;
                    for (int g : closures) {
                        for (int m : parses) {
                            check(longest(text, m, a, g) >= k, "false greedy circular certificate");
                            ++greedy_parse_checks;
                        }
                        a = g;
                    }
                }
                for (int a = 0; a <= n; ++a) {
                    for (int b = a; b <= n; ++b) {
                        int forced_width = n;
                        for (int m : parses) forced_width = std::min(forced_width, longest(text, m, a, b));
                        for (int k = 1; k <= 3; ++k) {
                            const bool certified = screen.certifies(text, a, b, k);
                            check(!certified || forced_width >= k, "false circular parse certificate");
                            certificates += certified;
                            ++comparisons;
                        }
                    }
                }
            }
        }
    }
    Text blocks;
    for (int w = 0; w < 32; ++w) {
        for (int key = 250; key >= 234; --key) blocks.insert(blocks.end(), 8, key);
    }
    const int n = static_cast<int>(blocks.size());
    std::set<std::string> factors;
    for (int i = 0; i < n; ++i) {
        std::string word;
        for (int len = 1; len <= 3; ++len) {
            word.push_back(static_cast<char>(blocks[(i + len - 1) % n]));
            factors.insert(word);
        }
    }
    check(ParseWindows(factors, n).screen(blocks) == UINT32_MAX, "32 positive windows");
    check(ParseWindows(factors, n).greedy(blocks).size() >= 32, "unpartitioned 17-key witnesses");
    factors.insert(std::string(blocks.begin(), blocks.end()));
    check(ParseWindows(factors, n).screen(blocks) == 0, "one full-lap word");
    check(ParseWindows(factors, n).greedy(blocks).empty(), "one full-lap word spoils closure");
    std::cout << comparisons << " window/width comparisons against all legal circular parses; "
              << certificates << " certificates checked\n32 positive 17-key windows, full-lap negative checked\n";
    std::cout << greedy_cases << " comparisons to direct unpartitioned closures; "
              << greedy_parse_checks << " legal-parse checks in the returned windows\n";
}

// Standalone exhaustive checks for the two-gap certificate; C++17.
#include "pair_windows.hpp"

#include <cstddef>
#include <iostream>
#include <set>
#include <string>

using Bytes = std::vector<unsigned char>;

static void require(bool ok, const char* what) {
    if (!ok) throw std::runtime_error(what);
}

// Enumerate every choice of exactly k compulsory gaps and every packing of
// their closed witness intervals, without the production recurrence.
static int brute_windows(const Bytes& t, const Bytes& holes, int a, int b, int k) {
    std::vector<std::vector<int>> starts(b + 1);
    for (int mask = 1; mask < (1 << (b - a)); ++mask) {
        int first = -1, last = -1, count = 0, upper = 256;
        bool valid = true;
        for (int g = a + 1; g <= b; ++g) {
            if (!(mask & (1 << (g - a - 1)))) continue;
            if (g < a + 2 || !holes[g] || std::max(t[g - 2], t[g - 1]) >= upper) {
                valid = false;
                break;
            }
            upper = std::min(t[g - 2], t[g - 1]);
            if (first < 0) first = g - 1;
            last = g;
            ++count;
        }
        if (valid && count == k) starts[last].push_back(first);
    }
    std::vector<int> optimum(b + 1);
    for (int g = a + 1; g <= b; ++g) {
        optimum[g] = optimum[g - 1];
        for (int first : starts[g]) optimum[g] = std::max(optimum[g], optimum[first - 1] + 1);
    }
    return optimum[b];
}

// All circular parses, including single tokens of exactly one lap.
// Bit s indicates a word starting at text[s], hence a gap before byte s.
static std::vector<std::string> parse(const std::string& t, int mask) {
    std::vector<std::string> words;
    const int n = static_cast<int>(t.size());
    for (int s = 0; s < n; ++s) {
        if (!(mask & (1 << s))) continue;
        std::string word;
        int i = s;
        do {
            word.push_back(t[i]);
            i = (i + 1) % n;
        } while (!(mask & (1 << i)));
        words.push_back(word);
    }
    return words;
}

static bool legal(const std::vector<std::string>& parse, const std::set<std::string>& dict) {
    for (const auto& word : parse) if (!dict.count(word)) return false;
    return true;
}

static unsigned long verify_parse_law(const std::string& t, int alphabet) {
    const int n = static_cast<int>(t.size());
    const int all = (1 << n) - 1;
    std::vector<std::vector<std::string>> parses(all + 1);
    for (int i = 1; i <= all; ++i) parses[i] = parse(t, i);
    unsigned long cases = 0;
    for (int native = 1; native <= all; ++native) {
        std::set<std::string> dict;
        for (int c = 0; c < alphabet; ++c) dict.insert(std::string(1, static_cast<char>(c)));
        dict.insert(parses[native].begin(), parses[native].end());
        int compulsory = all;
        for (int p = 1; p <= all; ++p) if (legal(parses[p], dict)) compulsory &= p;
        auto wider = dict;
        for (const auto& w : dict) {
            for (int c = 0; c < alphabet; ++c) wider.insert(static_cast<char>(c) + w);
        }
        // Even granting every possible prepended byte, each old gap g is
        // itself an end or follows an end. Rotation covers g=0 as well.
        for (int p = 1; p <= all; ++p) {
            if (!legal(parses[p], wider)) continue;
            const int ends_or_one_later = p | ((p << 1) & all) | (p >> (n - 1));
            require((compulsory & ~ends_or_one_later) == 0, "pair law failed");
            ++cases;
        }
    }
    return cases;
}

int main() {
    unsigned long parse_cases = 0, window_cases = 0;
    for (int n = 1, power = 3; n <= 5; ++n, power *= 3) {
        for (int value = 0; value < power; ++value) {
            std::string t(n, 0);
            int rest = value;
            for (char& c : t) {
                c = static_cast<char>(rest % 3);
                rest /= 3;
            }
            parse_cases += verify_parse_law(t, 3);
            const Bytes text(t.begin(), t.end());
            for (int mask = 0; mask < (1 << n); ++mask) {
                Bytes holes(n + 1);
                for (int g = 1; g <= n; ++g) holes[g] = (mask >> (g - 1)) & 1;
                holes[0] = holes[n];
                for (int a = 0; a <= n; ++a) {
                    for (int b = a; b <= n; ++b) {
                        for (int k = 1; k <= 3; ++k) {
                            require(brute_windows(text, holes, a, b, k) ==
                                    count_pair_windows(text, holes, a, b, k), "packing mismatch");
                            ++window_cases;
                        }
                    }
                }
            }
        }
    }
    // Each equal-byte pair forces its repeated key with a literal base
    // vocabulary. Seventeen descending pairs supply one strict witness.
    Bytes descending;
    for (int copy = 0; copy < 17; ++copy) {
        for (int key = 17; key > 0; --key) descending.insert(descending.end(), 2, key);
    }
    const int n = static_cast<int>(descending.size());
    require(count_pair_windows(descending, Bytes(n + 1, 1), 0, n) == 17, "17-key witness");
    std::cout << "legal widened circular parses: " << parse_cases
              << "\nexhaustive interval packing comparisons: " << window_cases
              << "\n17 disjoint 17-key witnesses: checked\n";
}

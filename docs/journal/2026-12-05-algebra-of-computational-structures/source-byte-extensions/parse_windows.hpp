#pragma once

#include <algorithm>
#include <array>
#include <cstdint>
#include <set>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

// Every cut carries a lower bound on the best last key at each descent length
// for every parse reaching the cut. Only H+1 cut states need to be live.
class ParseWindows {
    struct Node {
        std::vector<std::pair<unsigned char, int>> children;
        bool complete = false;
    };
    using Tails = std::array<std::int16_t, 18>;
    std::vector<Node> trie{1};
    int longest = 1;
    int lap_length;

    int child(int node, unsigned char c) const {
        const auto& children = trie[node].children;
        auto found = std::lower_bound(children.begin(), children.end(), c,
            [](const auto& edge, unsigned char byte) { return edge.first < byte; });
        return found != children.end() && found->first == c ? found->second : -1;
    }

public:
    ParseWindows(const std::set<std::string>& words, int n) : lap_length(n) {
        if (n <= 0) throw std::invalid_argument("empty lap");
        for (const auto& word : words) {
            if (word.empty()) throw std::invalid_argument("empty token");
            if (word.size() < 2 || word.size() > static_cast<std::size_t>(n)) continue;
            longest = std::max(longest, static_cast<int>(word.size()));
            int node = 0;
            for (auto it = word.rbegin(); it != word.rend(); ++it) {
                const auto c = static_cast<unsigned char>(*it);
                auto& children = trie[node].children;
                auto found = std::find_if(children.begin(), children.end(),
                    [c](const auto& edge) { return edge.first == c; });
                if (found != children.end()) {
                    node = found->second;
                } else {
                    const int next = static_cast<int>(trie.size());
                    children.emplace_back(c, next);
                    trie.emplace_back();
                    node = next;
                }
            }
            trie[node].complete = true;
        }
        for (auto& node : trie) std::sort(node.children.begin(), node.children.end());
    }

    bool certifies(const std::vector<unsigned char>& text, int a, int b,
                   int required = 17) const {
        if (static_cast<int>(text.size()) != lap_length || a < 0 || a > b ||
            b > lap_length || required < 1 || required > 17) {
            throw std::invalid_argument("invalid parse window");
        }
        if (b - a < 2 * longest - 1) return false;
        Tails empty;
        empty.fill(-1);
        empty[0] = 256;
        const int capacity = longest + 1;
        std::vector<Tails> history(capacity, empty);
        int consecutive = 0;
        for (int e = a + longest; e <= b; ++e) {
            const auto key = static_cast<std::int16_t>(text[e - 1]);
            // All literals are free. Enumerate every additional exact suffix
            // match by traversing the block's reverse dictionary trie.
            Tails minimum = history[(e - 1) % capacity];
            int node = child(0, text[e - 1]);
            for (int length = 2; node >= 0 && length <= longest; ++length) {
                node = child(node, text[e - length]);
                if (node < 0 || !trie[node].complete) continue;
                const auto& prior = history[(e - length) % capacity];
                for (int k = 1; k <= required; ++k) minimum[k] = std::min(minimum[k], prior[k]);
            }
            auto& result = history[e % capacity];
            for (int k = 1; k <= required; ++k) {
                result[k] = minimum[k - 1] > key ? std::max(minimum[k], key) : minimum[k];
            }
            consecutive = result[required] >= 0 ? consecutive + 1 : 0;
            if (consecutive == longest) return true;
        }
        return false;
    }

    std::uint32_t screen(const std::vector<unsigned char>& text) const {
        std::uint32_t successes = 0;
        for (int j = 0; j < 32; ++j) {
            const int a = static_cast<int>(std::int64_t(j) * lap_length / 32);
            const int b = static_cast<int>(std::int64_t(j + 1) * lap_length / 32);
            if (certifies(text, a, b)) successes |= std::uint32_t(1) << j;
        }
        return successes;
    }
};

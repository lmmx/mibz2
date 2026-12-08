#ifndef MIBZ2_ROW_WIRING_TERMINAL_HPP
#define MIBZ2_ROW_WIRING_TERMINAL_HPP

#include <algorithm>
#include <array>
#include <cstddef>
#include <stdexcept>
#include <vector>

struct TerminalStats {
    std::size_t anchors_fit = 0, bad_windows = 0, linear_pieces = 0;
    std::size_t old_windows = 0, old_windows_fit = 0, old_chains_fit = 0;
};

namespace terminal_detail {

using Bytes = std::vector<unsigned char>;

class Tape {
    std::array<std::vector<std::size_t>, 256> positions;

public:
    explicit Tape(const Bytes &bytes) {
        for (std::size_t i = 0; i < bytes.size(); ++i)
            positions[bytes[i]].push_back(i);
    }

    // The earliest feasible match leaves the longest available suffix.
    bool take(unsigned char byte, std::size_t &next) const {
        const auto &p = positions[byte];
        auto it = std::lower_bound(p.begin(), p.end(), next);
        if (it == p.end()) return false;
        next = *it + 1;
        return true;
    }

    template <typename Iterator>
    bool accepts(Iterator first, Iterator last) const {
        std::size_t next = 0;
        for (; first != last; ++first)
            if (!take(*first, next)) return false;
        return true;
    }
};

// Close the old window on its first prefix of strict decreasing width Limit.
// For each length, keep the greatest terminal byte, preferring the latest index
// on ties. Predecessors reconstruct one deterministic chain in the window.
template <std::size_t Limit>
void old_windows(const Tape &tape, const Bytes &anchor, TerminalStats &stats) {
    static_assert(Limit >= 1 && Limit <= 256, "byte chain width");
    std::array<int, Limit> tail{};
    std::array<std::size_t, Limit> tail_index{};
    std::vector<std::size_t> previous(anchor.size());
    std::size_t width = 0, begin = 0;
    for (std::size_t i = 0; i < anchor.size(); ++i) {
        int key = -int(anchor[i]);
        auto slot = std::lower_bound(tail.begin(), tail.begin() + width, key);
        auto level = static_cast<std::size_t>(slot - tail.begin());
        if (level) previous[i] = tail_index[level - 1];
        tail[level] = key;
        tail_index[level] = i;
        if (level == width) ++width;
        if (width != Limit) continue;

        std::array<unsigned char, Limit> chain;
        std::size_t index = i;
        for (std::size_t length = Limit; length > 0; --length) {
            chain[length - 1] = anchor[index];
            if (length > 1) index = previous[index];
        }
        ++stats.old_windows;
        stats.old_windows_fit += tape.accepts(anchor.begin() + begin, anchor.begin() + i + 1);
        stats.old_chains_fit += tape.accepts(chain.begin(), chain.end());
        width = 0;
        begin = i + 1;
    }
}

template <std::size_t Limit>
TerminalStats screen(const Bytes &bytes, const std::vector<Bytes> &anchors) {
    const Tape tape(bytes);
    TerminalStats stats;
    std::size_t piece_cursor = 0, window_cursor = 0;
    for (const auto &anchor : anchors) {
        stats.anchors_fit += tape.accepts(anchor.begin(), anchor.end());
        old_windows<Limit>(tape, anchor, stats);
        for (auto byte : anchor) {
            if (!tape.take(byte, window_cursor)) {
                ++stats.bad_windows;
                window_cursor = 0;  // Failed symbol belongs to the closed window.
            }
            if (!stats.linear_pieces) ++stats.linear_pieces;
            if (!tape.take(byte, piece_cursor)) {
                ++stats.linear_pieces;
                piece_cursor = 0;  // The next piece starts at the failed symbol.
                if (!tape.take(byte, piece_cursor))
                    throw std::invalid_argument("compulsory byte absent from wiring tape");
            }
        }
    }
    return stats;
}
}  // namespace terminal_detail

inline TerminalStats terminal_screen(const std::vector<unsigned char> &tape,
                                     const std::vector<std::vector<unsigned char>> &anchors) {
    return terminal_detail::screen<17>(tape, anchors);
}
#endif

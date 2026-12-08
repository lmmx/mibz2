#pragma once

#include <algorithm>
#include <stdexcept>
#include <vector>

// An old circularly compulsory gap g now forces an end in {g-1,g}.
// Gap g follows byte text[g-1]. Only use pairs wholly within (begin,end],
// the terminal positions of a forward fragment text[begin:end]. Old gaps
// are numbered 1..n with n the seam, as in wiring-order/forced_cut_census.cpp.
inline int count_pair_windows(const std::vector<unsigned char>& text,
                             const std::vector<unsigned char>& old_holes,
                             int begin, int end, int required = 17) {
    if (begin < 0 || begin > end || end > static_cast<int>(text.size()) ||
        old_holes.size() != text.size() + 1 || required < 1 || required > 256) {
        throw std::invalid_argument("invalid two-gap screen");
    }
    // best[k] is the largest achievable lower key of the final pair of
    // a chain of k strictly descending key ranges. Unreachable is -1.
    std::vector<int> best(required + 1, -1);
    best[0] = 256;
    int width = 0;
    int windows = 0;
    for (int g = begin + 2; g <= end; ++g) {
        if (!old_holes[g]) continue;
        const auto [low, high] = std::minmax(text[g - 2], text[g - 1]);
        int length = width;
        while (best[length] <= high) --length;
        // Shorter chains already end above high; only length+1 can improve.
        ++length;
        best[length] = std::max(best[length], static_cast<int>(low));
        width = std::max(width, length);
        if (width == required) {
            ++windows;
            std::fill(best.begin() + 1, best.end(), -1);
            width = 0;
            // A pair at g+1 also includes g. Leave that terminal exclusively
            // in the closed window so one fresh cut hits at most one witness.
            ++g;
        }
    }
    return windows;
}

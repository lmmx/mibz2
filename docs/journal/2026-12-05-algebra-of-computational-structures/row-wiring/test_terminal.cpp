// Independent small checks for terminal.hpp. Build with c++ -std=c++17 -O2.
#include "terminal.hpp"

#include <iostream>
#include <set>

namespace {
using Bytes = std::vector<unsigned char>;
using Counts = std::vector<unsigned>;

void check(bool ok) {
    if (!ok) throw std::logic_error("terminal-screen check failed");
}

Bytes digits(unsigned value, unsigned n, unsigned base) {
    Bytes out(n);
    for (auto &b : out) {
        b = value % base;
        value /= base;
    }
    return out;
}

std::set<Bytes> all_subsequences(const Bytes &tape) {
    std::set<Bytes> out;
    for (unsigned mask = 0; mask < (1u << tape.size()); ++mask) {
        Bytes sequence;
        for (unsigned i = 0; i < tape.size(); ++i)
            if ((mask >> i) & 1) sequence.push_back(tape[i]);
        out.insert(sequence);
    }
    return out;
}

void compare(const Bytes &tape, const std::set<Bytes> &language, const Bytes &text, unsigned cut) {
    std::vector<Bytes> anchors{{text.begin(), text.begin() + cut}, {text.begin() + cut, text.end()}};
    auto actual = terminal_detail::screen<2>(tape, anchors);
    check(actual.anchors_fit == language.count(anchors[0]) + language.count(anchors[1]));

    // Enumerate every interval ending here and extend optimal solutions on
    // disjoint prefixes. A bad interval may leave earlier terminals unused.
    Counts pieces(text.size() + 1, text.size() + 1), bad(text.size() + 1, 0);
    pieces[0] = 0;
    for (unsigned end = 1; end <= text.size(); ++end) {
        bad[end] = bad[end - 1];
        for (unsigned begin = 0; begin < end; ++begin) {
            Bytes interval(text.begin() + begin, text.begin() + end);
            if (language.count(interval))
                pieces[end] = std::min(pieces[end], pieces[begin] + 1);
            else
                bad[end] = std::max(bad[end], bad[begin] + 1);
        }
    }
    check(actual.linear_pieces == pieces.back() && actual.bad_windows == bad.back());

    unsigned windows = 0, windows_fit = 0, chains_fit = 0;
    for (const auto &segment : anchors) {
        unsigned begin = 0;
        for (unsigned i = 0; i < segment.size(); ++i) {
            bool chain = false;
            for (unsigned j = begin; j < i; ++j)
                if (segment[j] > segment[i]) chain = true;
            if (!chain) continue;
            ++windows;
            windows_fit += language.count(Bytes(segment.begin() + begin, segment.begin() + i + 1));
            // The binary alphabet has only one strictly decreasing pair.
            chains_fit += language.count(Bytes{1, 0});
            begin = i + 1;
        }
    }
    check(actual.old_windows == windows && actual.old_windows_fit == windows_fit &&
          actual.old_chains_fit == chains_fit);
}
}

int main() {
    unsigned trials = 0;
    for (unsigned k = 2; k <= 5; ++k) {
        for (unsigned t = 1; t + 1 < (1u << k); ++t) {
            Bytes tape = digits(t, k, 2);
            auto language = all_subsequences(tape);
            for (unsigned n = 0; n <= 7; ++n)
                for (unsigned x = 0; x < (1u << n); ++x)
                    for (unsigned cut = 0; cut <= n; ++cut, ++trials)
                        compare(tape, language, digits(x, n, 2), cut);
        }
    }
    // Competing chains of production width 17. The tail update chooses
    // 18,17,15,...,1 even though 17,16,15,...,1 is another valid chain.
    Bytes anchor{17, 16, 18, 17}, tape{16, 18, 17};
    for (int b = 15; b >= 1; --b) {
        anchor.push_back(b);
        tape.push_back(b);
    }
    auto chosen = terminal_screen(tape, {anchor});
    check(chosen.old_windows == 1 && chosen.old_windows_fit == 0 && chosen.old_chains_fit == 1);
    auto misses = terminal_screen(Bytes(tape.rbegin(), tape.rend()), {anchor});
    check(misses.old_windows == 1 && misses.old_chains_fit == 0);

    bool missing = false;
    try { (void)terminal_screen({}, {{0}}); }
    catch (const std::invalid_argument &) { missing = true; }
    check(missing);
    std::cout << trials << " exhaustive binary tape/text/cut cases; width-17 tie and missing supply passed\n";
}

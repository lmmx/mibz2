#ifndef MIBZ2_WIRE_ENDPOINTS_CACHE_HPP
#define MIBZ2_WIRE_ENDPOINTS_CACHE_HPP

#include <array>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <stdexcept>
#include <vector>

// Isolated F/T/W line-transfer models, all arrays cold at block entry. Each
// final dirty residency costs one 64 B writeback; charge it on the transition
// to dirty, so querying a total includes the final flush without changing state.
// No result is a decoder IMC reading. One block replay = one block decode.
class CacheModel {
    static constexpr std::size_t line_bytes = 64;
    static constexpr std::size_t words_per_line = line_bytes / sizeof(std::uint32_t);
    static constexpr std::size_t small_lines = 256 * 1024 / line_bytes;

    struct DirectSlot {
        std::size_t line = std::numeric_limits<std::size_t>::max();
        bool dirty = false;
    };

    struct Stream {
        explicit Stream(std::size_t lines) : resident(lines, 0) {}
        // 0 = cold, 1 = clean, 2 = dirty. In the unlimited-capacity model
        // each touched line has one fill and each written line one writeback.
        std::vector<unsigned char> resident;
        std::array<DirectSlot, small_lines> direct{};
        std::uint64_t resident_bytes = 0;
        std::uint64_t direct_bytes = 0;

        void touch(std::size_t line, bool write) {
            auto &state = resident[line];
            if (state == 0) {
                resident_bytes += line_bytes;
                state = 1;
            }
            if (write && state == 1) {
                resident_bytes += line_bytes;
                state = 2;
            }

            auto &slot = direct[line % small_lines];
            if (slot.line != line) {
                direct_bytes += line_bytes;
                slot.line = line;
                slot.dirty = false;
            }
            if (write && !slot.dirty) {
                direct_bytes += line_bytes;
                slot.dirty = true;
            }
        }
    };

    const std::size_t m_;
    const std::size_t lines_per_array_;
    Stream baseline_;
    Stream candidate_;

public:
    explicit CacheModel(std::size_t m)
        : m_(m), lines_per_array_(m / words_per_line + (m % words_per_line != 0)),
          baseline_(lines_per_array_), candidate_(3 * lines_per_array_) {}

    void baseline_write(std::size_t u) {
        if (u >= m_) throw std::out_of_range("baseline F index");
        baseline_.touch(u / words_per_line, true);
    }

    // 0=F, 1=T, 2=W. The next array starts at the first whole line after its
    // predecessor. Small-cache conflict counts depend on this specified layout.
    void access(unsigned array, std::size_t index, bool write) {
        if (array >= 3 || index >= m_) throw std::out_of_range("candidate F/T/W index");
        candidate_.touch(array * lines_per_array_ + index / words_per_line, write);
    }

    std::uint64_t baseline_bytes() const { return baseline_.resident_bytes; }
    std::uint64_t candidate_bytes() const { return candidate_.resident_bytes; }
    std::uint64_t baseline_small_bytes() const { return baseline_.direct_bytes; }
    std::uint64_t candidate_small_bytes() const { return candidate_.direct_bytes; }
};

#endif

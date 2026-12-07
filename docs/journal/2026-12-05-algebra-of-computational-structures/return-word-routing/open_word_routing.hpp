// Reference image for forward Open first returns. All persistent state is in image.
// Construction scratch is for the census. Nothing here runs in the decoder.
#pragma once

#include <algorithm>
#include <cstdint>
#include <limits>
#include <numeric>
#include <stdexcept>
#include <string>
#include <vector>

namespace open_word_routing {

using U32 = std::uint32_t;
using Image = std::vector<std::uint8_t>;
enum Header { Rows, RankBits, Nodes, MasksAt, RanksAt, PostsAt, HeaderFields };
enum Field { SiblingEnd, FirstChild, Children, MaskOffset, RankOffset, PostStart, EmitId, NodeFields };

inline void require(bool value, const char* message) {
    if (!value) throw std::logic_error(message);
}

inline U32 narrow(std::size_t value) {
    require(value <= std::numeric_limits<U32>::max(), "image too large");
    return static_cast<U32>(value);
}

inline void write32(Image& img, std::size_t offset, U32 v) {
    for (unsigned k = 0; k < 4; ++k) img.at(offset + k) = (v >> (8 * k)) & 255;
}

inline U32 read32(const Image& img, std::size_t offset) {
    U32 v = 0;
    for (unsigned k = 0; k < 4; ++k) v |= U32(img.at(offset + k)) << (8 * k);
    return v;
}

inline std::size_t field_at(U32 node, Field field) {
    return 4 * (HeaderFields + std::size_t(node) * NodeFields + field);
}

inline unsigned ones(unsigned byte) {
    unsigned count = 0;
    while (byte) {
        byte &= byte - 1;
        ++count;
    }
    return count;
}

inline std::vector<bool> anchor_rows(U32 rows, U32 mark) {
    std::vector<bool> anchor(rows);
    if (rows >= 16) {
        for (U32 k = 0; k < 16; ++k) anchor[(mark + k * rows / 16) % rows] = true;
    }
    return anchor;
}

struct Node {
    std::vector<U32> children;
    U32 parent = 0, exact = 0, mass = 0, mask = 0, checkpoint = 0, posting = 0, end = 0;
};

inline Image build(const std::vector<std::string>& words, const std::vector<int>& outgoing,
                   const std::vector<int>& incoming, U32 mark) {
    const U32 m = narrow(outgoing.size()), sigma = narrow(words.size()), root = sigma;
    require(m && m <= 900000 && mark < m && incoming.size() == m && sigma, "Open block bounds");
    std::vector<Node> tree(sigma + 1);
    std::vector<U32> sorted(sigma), ancestors{root};
    std::iota(sorted.begin(), sorted.end(), 0);
    std::sort(sorted.begin(), sorted.end(), [&](U32 a, U32 b) { return words[a] < words[b]; });
    for (U32 w : sorted) {
        require(!words[w].empty(), "empty Open word");
        while (ancestors.back() != root) {
            const auto& q = words[ancestors.back()];
            if (words[w].compare(0, q.size(), q) == 0) {
                require(words[w].size() > q.size(), "repeated word ID");
                break;
            }
            ancestors.pop_back();
        }
        tree[w].parent = ancestors.back();
        tree[ancestors.back()].children.push_back(w);
        ancestors.push_back(w);
    }

    for (int w : outgoing) ++tree.at(w).exact;
    for (auto it = sorted.rbegin(); it != sorted.rend(); ++it) {
        auto& node = tree[*it];
        require(node.exact, "unused word ID");
        node.mass += node.exact;
        tree[node.parent].mass += node.mass;
    }

    std::vector<U32> breadth{root}, number(sigma + 1);
    for (std::size_t i = 0; i < breadth.size(); ++i) {
        U32 sum = 0;
        for (U32 child : tree[breadth[i]].children) {
            sum += tree[child].mass;
            tree[child].end = sum;
            number[child] = narrow(breadth.size());
            breadth.push_back(child);
        }
    }

    U32 mask_bytes = 0, checkpoints = 0, entries = 0, bits = 0;
    while ((U32(1) << bits) < m) ++bits;
    for (U32 w : sorted) {
        auto& node = tree[w];
        node.posting = entries;
        entries += node.exact;
        if (!node.children.empty()) {
            node.mask = mask_bytes;
            node.checkpoint = checkpoints;
            mask_bytes += (node.mass + 7) / 8;
            checkpoints += (node.mass + 255) / 256;
        }
    }
    const U32 masks = narrow(field_at(sigma + 1, SiblingEnd));
    const U32 ranks = masks + mask_bytes;
    const U32 posts = ranks + 4 * checkpoints;
    // Read the final packed posting through a safe 32-bit window.
    Image img(posts + (std::size_t(m) * (bits + 1) + 7) / 8 + 3);
    write32(img, 4 * Rows, m);
    write32(img, 4 * RankBits, bits);
    write32(img, 4 * Nodes, sigma + 1);
    write32(img, 4 * MasksAt, masks);
    write32(img, 4 * RanksAt, ranks);
    write32(img, 4 * PostsAt, posts);
    for (U32 w : breadth) {
        const auto& node = tree[w];
        const U32 j = number[w];
        write32(img, field_at(j, SiblingEnd), node.end);
        write32(img, field_at(j, FirstChild), node.children.empty() ? 0 : number[node.children.front()]);
        write32(img, field_at(j, Children), narrow(node.children.size()));
        write32(img, field_at(j, MaskOffset), node.mask);
        write32(img, field_at(j, RankOffset), node.checkpoint);
        write32(img, field_at(j, PostStart), node.posting);
        write32(img, field_at(j, EmitId), w);
    }

    std::vector<U32> seen(sigma), stops(sigma);
    for (int label : outgoing) {
        for (U32 w = label; w != root; w = tree[w].parent) {
            if (tree[w].children.empty()) continue;
            const U32 pos = seen[w]++;
            if (pos % 256 == 0)
                write32(img, ranks + 4 * (tree[w].checkpoint + pos / 256), stops[w]);
            if (w == U32(label)) {
                img.at(masks + tree[w].mask + pos / 8) |= 1u << (pos % 8);
                ++stops[w];
            }
        }
    }

    const auto anchor = anchor_rows(m, mark);
    std::fill(seen.begin(), seen.end(), 0);
    for (U32 dest = 0; dest < m; ++dest) {
        const int w = incoming[dest];
        const U32 occurrence = seen.at(w)++;
        require(occurrence < tree[w].exact, "incoming multiplicity mismatch");
        const U32 val = dest | (U32(anchor[dest]) << bits);
        const std::size_t bit = std::size_t(tree[w].posting + occurrence) * (bits + 1);
        const std::size_t offset = posts + bit / 8;
        write32(img, offset, read32(img, offset) | (val << (bit % 8)));
    }
    return img;
}

struct Exit { U32 code, row; bool anchor; };

// Logical probes made by this reference query, including possible cache hits.
struct ProbeCounts {
    std::uint64_t child_search_probes = 0;
    std::uint64_t rank_probes = 0;
    std::uint64_t preceding_mask_bytes = 0;
};

inline Exit advance(const Image& img, U32 row, ProbeCounts* counts = nullptr) {
    U32 node = 0, pos = row;
    while (true) {
        const U32 first = read32(img, field_at(node, FirstChild));
        const U32 children = read32(img, field_at(node, Children));
        if (!children) break;
        if (node != 0) {
            const U32 mask = read32(img, 4 * MasksAt) + read32(img, field_at(node, MaskOffset));
            const U32 rank = read32(img, 4 * RanksAt) +
                             4 * (read32(img, field_at(node, RankOffset)) + pos / 256);
            if (counts) {
                ++counts->rank_probes;
                counts->preceding_mask_bytes += (pos % 256) / 8;
            }
            U32 before = read32(img, rank);
            for (U32 j = (pos / 256) * 32; j < pos / 8; ++j) before += ones(img.at(mask + j));
            const unsigned byte = img.at(mask + pos / 8), flag = 1u << (pos % 8);
            before += ones(byte & (flag - 1));
            if (byte & flag) {
                pos = before;
                break;
            }
            pos -= before;
        }
        U32 lo = first, hi = first + children;
        while (lo < hi) {
            if (counts) ++counts->child_search_probes;
            const U32 mid = lo + (hi - lo) / 2;
            if (read32(img, field_at(mid, SiblingEnd)) <= pos) lo = mid + 1;
            else hi = mid;
        }
        require(lo < first + children, "child mass mismatch");
        if (lo != first) pos -= read32(img, field_at(lo - 1, SiblingEnd));
        node = lo;
    }
    const U32 bits = read32(img, 4 * RankBits);
    const std::size_t bit = std::size_t(read32(img, field_at(node, PostStart)) + pos) * (bits + 1);
    const U32 val = read32(img, read32(img, 4 * PostsAt) + bit / 8) >> (bit % 8);
    return {read32(img, field_at(node, EmitId)), val & ((1u << bits) - 1),
            bool((val >> bits) & 1u)};
}

} // namespace open_word_routing

inline std::size_t check_packed_word_routing(const std::vector<std::string>& names,
                                            const std::vector<int>& outgoing,
                                            const std::vector<int>& successor, int mark = 0,
                                            open_word_routing::ProbeCounts* counts = nullptr) {
    using namespace open_word_routing;
    const U32 rows = narrow(outgoing.size());
    require(successor.size() == rows, "missing original edges");
    std::vector<int> incoming(rows, -1);
    for (U32 i = 0; i < rows; ++i) {
        int& target = incoming.at(successor[i]);
        require(target == -1, "successors must form a permutation");
        target = outgoing[i];
    }
    const auto img = build(names, outgoing, incoming, mark);
    const auto anchors = anchor_rows(rows, mark);
    for (U32 i = 0; i < rows; ++i) {
        const auto e = advance(img, i, counts);
        require(e.code == U32(outgoing[i]) && e.row == U32(successor[i]) &&
                e.anchor == anchors[e.row], "packed image lost a word, row or anchor");
    }
    return img.size();
}

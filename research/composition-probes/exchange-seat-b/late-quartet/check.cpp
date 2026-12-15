#include "test.hpp"

#include <algorithm>
#include <cassert>
#include <iostream>
#include <vector>

using diag::Bytes;

static int paired_next(const Bytes& bits, int row) {
    const int m = int(bits.size());
    const int i = row % m;
    return 2 * i + (row >= m ? bits[i] : 1 - bits[i]);
}

static bool single_cycle(const Bytes& bits) {
    int rows = 0;
    int row = 0;
    do {
        row = paired_next(bits, row);
        ++rows;
    } while (row != 0);
    return rows == 2 * int(bits.size());
}

static Bytes column(const Bytes& bits, int j) {
    const int m = int(bits.size());
    Bytes last(3 * m, 3);
    for (auto bit : bits) {
        last.push_back(bit ? 2 : 3);
        last.push_back(bit ? 3 : 2);
    }
    last.insert(last.end(), m + j, 0);
    last.push_back(3);
    last.insert(last.end(), m - j - 1, 1);
    last.push_back(3);
    last.push_back(0);
    return last;
}

static void check(const Bytes& bits, int j, bool expect_primitive) {
    const int m = int(bits.size());
    const int n = 7 * m + 2;
    const int fourth = 3 * m + 2 * j + bits[j];
    const int count_row = fourth - 3 * m;
    const auto last = column(bits, j);
    const auto c = diag::from(last, 2 * m);
    const auto cuts = diag::counts(c);
    const diag::Dense dense(c);
    assert(c.n == n && (dense.period == n) == expect_primitive);
    assert(cuts[1] == m + j + 1 && cuts[2] == 2 * m && cuts[3] == 3 * m);

    // Check the suggested sparse reread's three backward extensions against
    // the explicit path. This uses plain rank counts, without timing an index.
    for (int byte = 0; byte < 4; ++byte) {
        int lo = cuts[byte];
        int hi = cuts[byte + 1];
        for (int length = 1; length < 4 && lo < hi; ++length) {
            lo = cuts[byte] + int(std::count(last.begin(), last.begin() + lo, byte));
            hi = cuts[byte] + int(std::count(last.begin(), last.begin() + hi, byte));
        }
        if (byte == 3) {
            assert(lo == n - 1 && hi == n);
        } else {
            assert(lo == hi);
        }
    }

    // Delete the head and tail and recover the original permutation on pair rows.
    for (int x = 0; x < 2 * m; ++x) {
        int y = dense.psi[3 * m + x];
        int steps = 1;
        while (y < 3 * m || y >= 5 * m) {
            y = dense.psi[y];
            ++steps;
            assert(steps <= 5);
        }
        assert(y == 3 * m + paired_next(bits, x));
    }

    // Enumerate all rows and all three equal-letter edges independently.
    int starts = 0;
    for (int x = 0; x < n; ++x) {
        const int y = dense.psi[x], z = dense.psi[y], q = dense.psi[z];
        if (dense.f[x] == dense.f[y] && dense.f[y] == dense.f[z] && dense.f[z] == dense.f[q]) {
            ++starts;
            assert(x == n - 1 && y == n - 2 && z == 6 * m + j && q == fourth);
            assert(dense.psi[q] == count_row);
        }
    }
    assert(starts == 1);
    const auto plan = diag::project(c, cuts);
    assert(plan.stats.fourths == 1 && plan.stats.hits == 1 && !plan.unfinished);
    assert(plan.edits.size() == 1 && plan.edits[0].row == count_row);
    assert(plan.edits[0].value == 3 && plan.edits[0].copies == 0);
    if (expect_primitive) {
        std::vector<diag::Patch> edits;
        const auto output = dense.scalar(c.primary, &edits);
        assert(output && int(output->size()) == n - 1 && edits.size() == 1);
        assert(edits[0].row == count_row && edits[0].copies == 0);
        Bytes projected;
        int row = c.primary;
        for (int i = 0; i < n; ++i, row = dense.psi[row]) {
            if (row != count_row) projected.push_back(dense.f[row]);
        }
        assert(projected == *output);
    }
}

static Bytes prefer_one(int m) {
    Bytes bits(m, 0);
    std::vector<bool> used(2 * m, false);
    int row = 0;
    used[row] = true;
    for (int step = 0; step < 2 * m; ++step) {
        const int i = row % m;
        const int digit = !used[2 * i + 1];
        bits[i] = row >= m ? digit : 1 - digit;
        const int next = 2 * i + digit;
        assert(!used[next] || (step == 2 * m - 1 && next == 0));
        used[next] = true;
        row = next;
    }
    assert(row == 0 && single_cycle(bits));
    return bits;
}

int main() {
    std::cout << "order m rows primitive_prefixes primitive_columns_checked\n";
    for (int k = 2; k <= 5; ++k) {
        const int m = 1 << (k - 1);
        int valid = 0, checked = 0;
        for (int word = 0; word < (1 << m); ++word) {
            Bytes bits(m);
            for (int i = 0; i < m; ++i) bits[i] = (word >> i) & 1;
            const bool primitive = single_cycle(bits);
            // All selectors for every primitive prefix. The two smallest orders
            // also exercise the if-and-only-if on every multi-cycle prefix.
            if (!primitive && k > 3) continue;
            for (int j = 0; j < m; ++j) {
                check(bits, j, primitive);
                checked += primitive;
            }
            valid += primitive;
        }
        assert(valid == (1 << (m - k)));
        std::cout << k << ' ' << m << ' ' << 7 * m + 2 << ' ' << valid << ' ' << checked << '\n';
    }
    std::cout << "large order m rows tested_selectors\n";
    for (int k : {8, 12, 17}) {
        const int m = 1 << (k - 1);
        auto bits = prefer_one(m);
        for (int j : {0, 1, m / 4, m / 2, 3 * m / 4, m - 2, m - 1}) {
            check(bits, j, true);
        }
        std::cout << k << ' ' << m << ' ' << 7 * m + 2 << " 7\n";
    }
}

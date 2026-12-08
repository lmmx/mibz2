// Included inside patch_census.cpp for the independent -DVERIFY_SWEEP
// run. Reuse its corpus reader and compulsory-end matcher, reimplement the
// per-bucket optimization by directly scanning and sorting circular runs.
class DirectRuns {
    std::vector<bool> arrived;
    bool changed = true;
public:
    explicit DirectRuns(int n) : arrived(n) {}

    void arrive(int pos) {
        insist(!arrived.at(pos), "duplicate arrival");
        arrived[pos] = true;
        changed = true;
    }

    void accumulate(int key, Limits &result) {
        if (!changed) return; // Identical cut, keep the earliest witness byte.
        changed = false;
        const int n = int(arrived.size());
        const auto barrier = std::find(arrived.begin(), arrived.end(), false);
        Ints sizes;
        if (barrier == arrived.end()) {
            sizes.push_back(n);
        } else {
            // Start immediately AFTER a high terminal. Finish AT that same
            // high terminal, so this counts seam-crossing runs exactly once.
            int i = int(barrier - arrived.begin());
            int current = 0;
            for (int step = 0; step < n; ++step) {
                if (++i == n) i = 0;
                if (arrived[i]) {
                    ++current;
                } else if (current > 0) {
                    sizes.push_back(current);
                    current = 0;
                }
            }
        }
        std::sort(sizes.begin(), sizes.end(), std::greater<int>());
        Ints prefix{0};
        for (int length : sizes) prefix.push_back(prefix.back() + length);
        const int total = prefix.back();
        for (unsigned j = 0; j < fragments.size(); ++j) {
            const int covered = prefix[std::min(int(sizes.size()), fragments[j])];
            const int pending = total - covered;
            if (fragments[j] == 16 && (result.witness < 0 || result.pending[j] < pending)) {
                result.witness = key;
                result.low = total;
                result.covered = covered;
            }
            result.pending[j] = std::max(result.pending[j], pending);
        }
        for (unsigned j = 0; j < windows.size(); ++j) {
            const auto it = std::lower_bound(prefix.begin(), prefix.end(), total - windows[j]);
            result.pieces[j] = std::max(result.pieces[j], int(it - prefix.begin()));
        }
    }
};

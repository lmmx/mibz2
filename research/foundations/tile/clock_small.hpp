#pragma once
// Fixed bit windows. States are proper code prefixes, output boundary and optionally EOB.
#include "phase.hpp"
using namespace phase;
struct Small {
    int bits;
    V q;
    vector<array<int, 2>> edge;
    int start;
    explicit Small(const Table &t, bool eob) : bits(t.width), q(2 << bits, -1) {
        assert(t.complete());
        for (int j = 0; j < int(t.lengths.size()); ++j) {
            int p = (1 << t.lengths[j]) + t.codes[j];
            q[p] = (eob && j + 1 == int(t.lengths.size())) ? -3 : -2;
            while ((p >>= 1))
                q[p] = 0;
        }
        map<pair<int, int>, int> id;
        for (int i = int(q.size()) - 1; i >= 1; i--)
            if (q[i] == 0) {
                int x = q[2 * i], y = q[2 * i + 1];
                assert(x != -1 && y != -1);
                auto [v, ok] = id.emplace(pair{x, y}, edge.size());
                if (ok)
                    edge.push_back({x, y});
                q[i] = v->second;
            }
        start = q[1];
        assert(start == int(edge.size()) - 1);
    }
    // Window prior input k and lookup ahead h. Output the set of possible
    // (count, state) responses on the following h inputs.
    int advance(int s, int b) const {
        int w = edge[s][b];
        return w >= 0 ? w : start;
    }
    int pre(int k) const {
        int high = 0;
        for (int j = 0; j < (1 << k); j++) {
            set<int> r;
            for (int z = 0; z <= start; z++) {
                int s = z;
                for (int h = k - 1; h >= 0; h--)
                    s = advance(s, (j >> h) & 1);
                r.insert(s);
            }
            high = max(high, int(r.size()));
        }
        return high;
    }
};

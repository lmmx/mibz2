#pragma once
#include "../choices/circulation.hpp"
namespace checkpoints {
using namespace circulation;
struct Hit {
    Slot row;
    int path, offset; // negative path means ~phase-zero rank of a closed orbit
};
struct Mask {
    Bits b;
    V v;
    explicit Mask(int n) : b(n) {}
    int seal() {
        int k = 0;
        for (int j = 0; j < b.word_count(); j++) {
            v.push_back(k);
            k += popcount(b.w[j]);
        }
        return k;
    }
    int rank(int j) const {
        assert(j >= 0 && j < b.n && b.at(j));
        return v[j / 64] + popcount(b.w[j / 64] & mask(j % 64));
    }
};
struct Batch {
    int a, q, first, last;
    vector<Passage> paths;
    V birth;
    vector<Hit> hits;
    Cost work;
    Mask need;
    vector<pair<int, int>> account;
    long long entries = 0, observed = 0;
    Batch(const vector<Phase> &v, const vector<Bits> &watch)
        : a(v.at(0).n), q(v.size()), need(a) {
        assert(v.size() == watch.size());
        int d = 0;
        for (auto &p : v) {
            work.rows += p.n;
            d += p.death.count();
        }
        work.faults = d;
        work.phases = q;
        Live s(a, d, work);
        Mask holes(a);
        vector<pair<int, Slot>> death;
        paths.reserve(d);
        birth.reserve(d);
        for (int t = 0; t < q; t++) {
            assert(s.cnt == v[t].n && s.cnt == watch[t].n);
            int row = 0;
            for (int j = s.l / 64; j < (s.r + 63) / 64; j++) {
                U x = s.bits.w[j], y = put(watch[t].get(row), x);
                observed++;
                for (; y; y &= y - 1) {
                    int u = j * 64 + countr_zero(y), id = s.id(u);
                    int k = row + popcount(x & mask(u % 64));
                    if (id < 0)
                        need.b.set(~id);
                    hits.push_back({{t, k}, id, id < 0 ? t : t - birth[id]});
                }
                row += popcount(x);
            }
            assert(row == v[t].n);
            s.step(v[t].death, 0, [&](int id, int k) {
                if (id < 0) {
                    holes.b.set(~id);
                    death.push_back({~id, {t, k}});
                } else
                    settle(id, {t, k}, t + 1 - birth[id]);
            });
            int next = (t + 1) % q, l = v[next].left, w = s.cnt;
            auto add = [&](int j, bool left) {
                s.add(left, int(paths.size()));
                paths.push_back({{next, j}, {-1, -1}, 0});
                birth.push_back(t + 1);
            };
            assert(0 <= l && l + w <= v[next].n);
            for (int j = l; j--;)
                add(j, true);
            for (int j = l + w; j < v[next].n; j++)
                add(j, false);
        }
        assert(d == int(paths.size()) && s.cnt == a);
        V left, right;
        s.remains([&](int i) {
            auto h = paths[i].from;
            (h.pos < v[h.phase].left ? left : right).push_back(i);
        });
        reverse(right.begin(), right.end());
        int b = holes.seal();
        assert(b == int(death.size()) && int(left.size() + right.size()) == b);
        vector<Slot> ends(b);
        for (auto [k, y] : death)
            ends[holes.rank(k)] = y;
        V positions;
        holes.b.ones([&](int i) { positions.push_back(i); });
        first = left.empty() ? 0 : positions[left.size() - 1] + 1;
        last = right.empty() ? a : positions[left.size()];
        assert(first <= last);
        work.cycles = last - first;
        account.resize(need.seal(), {-1, -1});
        close(false, first, left, positions, ends);
        close(true, a - last, right, positions, ends);
        for (auto &h : hits) {
            if (h.path < 0) {
                int i = ~h.path;
                if (first <= i && i < last)
                    continue;
                auto [id, step] = account[need.rank(i)];
                assert(id >= 0 && step >= 0);
                h.path = id;
                h.offset += step;
            }
            assert(0 <= h.offset && h.offset < paths[h.path].steps);
        }
        for (auto &h : paths)
            assert(h.steps > 0);
    }
    void settle(int id, Slot y, int steps) {
        assert(steps > 0 && !paths[id].steps);
        paths[id].to = y;
        paths[id].steps = steps;
    }
    void close(bool rev, int len, V names, const V &pos, const vector<Slot> &ends) {
        if (!len)
            return;
        int k = names.size();
        assert(k > 0);
        Bits gone(len), asked(len);
        auto loc = [&](int x) { return rev ? a - 1 - x : x; };
        for (int i = 0; i < k; i++)
            gone.set(loc(pos[rev ? pos.size() - 1 - i : i]));
        need.b.ones([&](int i) {
            if (loc(i) < len)
                asked.set(loc(i));
        });
        V events;
        for (int j = 0; j < gone.word_count(); j++)
            for (U t = gone.w[j] | asked.w[j]; t; t &= t - 1)
                events.push_back(j * 64 + countr_zero(t));
        entries += events.size();
        int step = 0, base = 0, d = 0, z = 0;
        Bits live(k);
        live.fill(0, k);
        while (z < k) {
            int left = k - z, skip = (events.at(d) - base) / left;
            assert(skip >= 0);
            base += skip * left;
            step += skip;
            work.skipped += skip;
            assert(base + left <= len);
            int used = 0;
            work.rounds++;
            for (int j = 0; j < live.word_count(); j++) {
                U t = live.w[j], end = put(gone.get(base + used), t),
                  see = put(asked.get(base + used), t);
                work.closed_words++;
                live.w[j] ^= end;
                for (U y = see | end; y; y &= y - 1) {
                    int u = countr_zero(y), i = names[j * 64 + u];
                    int prior = q - birth[i] + step * q;
                    int ord = events[d++];
                    assert(ord == base + used + popcount(t & mask(u)));
                    if ((see >> u) & 1)
                        account[need.rank(loc(ord))] = {i, prior};
                    if ((end >> u) & 1) {
                        auto h = ends[rev ? ends.size() - 1 - z : z];
                        settle(i, h, prior + h.phase + 1);
                        z++;
                    }
                }
                used += popcount(t);
            }
            assert(used == left);
            base += left;
            step++;
            if (live.n > 2 * (k - z)) {
                V keep;
                keep.reserve(k - z);
                live.ones([&](int j) { keep.push_back(names[j]); });
                names.swap(keep);
                live = Bits(k - z);
                live.fill(0, k - z);
                work.compact++;
                work.labels += k - z;
            }
        }
        assert(base == len && d == int(events.size()));
    }
};
} // namespace checkpoints

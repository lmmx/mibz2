#pragma once
#include "history.hpp"
namespace history {
// Dense rank/select and tag arrays are used only for semantic tests.
struct Set {
    vector<int> id, pos;
    explicit Set(int n = 0) : id(n, -1) {}
    void insert(int i) {
        assert(0 <= i && i < int(id.size()) && id[i] < 0 && (pos.empty() || pos.back() < i));
        id[i] = pos.size();
        pos.push_back(i);
    }
    int n() const { return pos.size(); }
    int apply(int i, const Set &to) const {
        assert(n() == to.n() && id.at(i) >= 0);
        return to.pos.at(id[i]);
    }
};
struct Marks {
    Set in, out;
    explicit Marks(int n = 0) : in(n), out(n) {}
    void add(Action e, int t) {
        if (e.r >= 0)
            in.insert(t);
        if (e.push)
            out.insert(t);
    }
};
// Label disjointly supported masks by their index. The same constructor
// applies to nested masks after taking successive differences.
struct Tags {
    int n, r;
    vector<Window> groups;
    Tags(int n, int r) : n(n), r(r) {
        groups.assign(r + 1, Window(n));
        fill(groups[r].a.begin(), groups[r].a.end(), ~U(0));
        groups[r].a.back() &= low(n - 64 * (groups[r].a.size() - 1));
    }
    void put(int x, int d) {
        assert(0 <= d && d < r && x >= 0 && x < n);
        U b = bit(x % 64);
        assert(groups[r].a[x / 64] & b);
        groups[r].a[x / 64] ^= b;
        groups[d].a[x / 64] |= b;
    }
    void finish(span<int> dst) {
        vector<Window> planes;
        int size = r + 1;
        while (size > 1) {
            auto &a = planes.emplace_back(n);
            for (int j = 0; j < size; j += 2) {
                if (j + 1 < size)
                    for (int i = 0; i < int(a.a.size()); i++) {
                        a.a[i] |= groups[j + 1].a[i];
                        groups[j / 2].a[i] = groups[j].a[i] | groups[j + 1].a[i];
                    }
                else if (j > 0)
                    groups[j / 2] = groups[j];
            }
            size = (size + 1) / 2;
        }
        for (int i = 0; i < int(dst.size()); i++) {
            int k = 0;
            for (int j = 0; j < int(planes.size()); j++)
                k |= int((planes[j].a[i / 64] >> (i % 64)) & 1) << j;
            dst[i] = k;
        }
    }
};
struct Round {
    int n, W, K, B;
    Marks top, here;
    vector<Window> state;
    vector<Program> code;
    vector<int> tag;
    long long used = 0, local = 0, escapes = 0, aged = 0, joint = 0;
    Round(int S, int w, int k, span<const Action> e, Marks map, Marks &young,
          vector<Action> &next)
        : n(e.size()), W(w), K(k), B(w / k), top(move(map)), here(n), tag(n) {
        assert(W >= K && W % K == 0);
        Window m(W);
        for (int i = 0; i < n; i++)
            here.add(e[i], i);
        assert(here.in.n() == top.in.n() && here.out.n() == top.out.n());
        vector<Tags> phases;
        for (int j = 0; j < n; j += W)
            phases.emplace_back(W, 2 * B);
        auto note = [&](int p, int l) {
            int frame = p / W;
            phases[frame].put(p % W, l - B * frame);
        };
        for (int i = 0; i < n; i += K) {
            auto span = e.subspan(i, min(K, n - i));
            int len = span.size();
            state.push_back(m);
            Program &p = code.emplace_back(span, S);
            Boundary z(span, m.rank(W - len), m.slice(W - len), next);
            auto served = m.advance(p, z);
            for (int j = 0; j < int(served.a.size()); j++)
                for (U a = served.a[j]; a; a &= a - 1) {
                    int pos = i - 1 - (j * 64 + countr_zero(a));
                    assert(pos >= 0);
                    note(pos, i / K);
                    used++;
                }
            for (U a = p.taken(); a; a &= a - 1) {
                note(i + countr_zero(a), i / K);
                local++;
            }
            for (U a = z.misses; a; a &= a - 1) {
                int t = i + countr_zero(a);
                young.in.insert(here.in.apply(t, top.in));
                escapes++;
            }
            for (U a = z.evictions; a; a &= a - 1) {
                int t = i + countr_zero(a) - W;
                young.out.insert(here.out.apply(t, top.out));
                aged++;
            }
            joint += popcount(z.evictions & z.misses);
        }
        for (int j = 0; j < int(phases.size()); j++)
            phases[j].finish(span<int>(tag).subspan(j * W, min(W, n - j * W)));
        assert(escapes <= aged && escapes + aged - joint == int(next.size()));
        assert(aged * W <= 1LL * S * n);
        assert(local + used + escapes == here.in.n());
    }
    int take(int t) const {
        int j = top.in.apply(t, here.in), l = j / K, s = l * K, x = code[l].at[j - s];
        int i = x >= 0 ? s + x : s - 1 - state[l].select(~x);
        assert(i >= 0 && j > i && j - i <= W);
        return here.out.apply(i, top.out);
    }
    int future(int t) const {
        int i = top.out.apply(t, here.out);
        if (tag[i] >= 2 * B)
            return -1;
        int l = i / W * B + tag[i], s = l * K;
        int j = i >= s ? code[l].back[i - s] : code[l].initial[state[l].rank(s - 1 - i)];
        assert(j >= 0 && s + j > i && s + j - i <= W);
        return here.in.apply(s + j, top.in);
    }
};
struct Plain {
    vector<int> from, to;
    explicit Plain(int n) : from(n, -1), to(n, -1) {}
    void run(span<const Action> a, const Marks &map) {
        vector<int> order;
        int i = 0, o = 0;
        for (auto e : a) {
            if (e.r >= 0) {
                assert(e.r < int(order.size()));
                int x = order[e.r], y = map.in.pos[i++];
                assert(x < y);
                from[y] = x;
                to[x] = y;
                order.erase(order.begin() + e.r);
            }
            if (e.push)
                order.insert(order.begin(), map.out.pos[o++]);
        }
        assert(i == map.in.n() && o == map.out.n());
    }
};
struct Index {
    int n;
    vector<int> up, down;
    vector<Round> levels;
    Plain rest;
    Index(int S, int W, int K, vector<Action> a, int limit = 100000, int small = 0)
        : n(a.size()), up(n, -1), down(n, -1), rest(n) {
        Marks m(n);
        for (int i = 0; i < n; i++)
            m.add(a[i], i);
        int d = 0;
        auto index = [&]() {
            for (int i : m.in.pos)
                up[i] = d;
            for (int i : m.out.pos)
                down[i] = d;
        };
        index();
        while (int(a.size()) > small && d < limit) {
            vector<Action> next;
            Marks young(n);
            auto &z = levels.emplace_back(S, W, K, a, move(m), young, next);
            d++;
            m = move(young);
            index();
            a.swap(next);
            if (int(a.size()) * 8 >= z.n * 7)
                break;
        }
        rest.run(a, m);
    }
    int from(int t) const {
        assert(t >= 0 && t < n);
        int j = up[t];
        return j < 0 ? -1 : j < int(levels.size()) ? levels[j].take(t) : rest.from[t];
    }
    int to(int t) const {
        assert(t >= 0 && t < n);
        int j = down[t];
        return j < 0 ? -1 : j < int(levels.size()) ? levels[j].future(t) : rest.to[t];
    }
};
} // namespace history

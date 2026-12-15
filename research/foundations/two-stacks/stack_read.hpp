#pragma once
#include "stacks.hpp"
namespace stacks {
// Reference for a byte alphabet. H is the number of byte lanes (1 through 8).
template <int H = 8> struct Reader {
    using U = uint64_t;
    using Pair = __uint128_t;
    static_assert(endian::native == endian::little && H <= 8 && H > 0);
    const Book &p;
    struct View {
        U word = 0;
        int ends = 0, to = -1;
    };
    struct Skip {
        Pair first = 0, last = 0;
        int left = 0, right = 0, next = -1;
    };
    vector<U> prefix, upbytes;
    vector<Skip> skip;
    vector<View> front, back;
    long long large = 0, calls = 0, writes = 0, steps = 0, unary = 0, combined = 0,
              fromback = 0, cyclic = 0, links = 0;
    int height = 0;
    U mask(int n) const { return n >= 8 ? ~U(0) : (U(1) << (8 * n)) - 1; }
    U join(U a, int n, U b) const {
        if (n >= H)
            return a & mask(H);
        return ((a & mask(n)) | (b << (8 * n))) & mask(H);
    }
    U top(U a, int n) const { return n ? (a >> (8 * (H - n))) : 0; }
    void prefix_up(Stage s) {
        int v = s.wires, n = s.n;
        vector<int> head(n, -1), link(s.last - s.first, -1);
        bool any = false;
        for (int i = s.first; i < s.last; i++) {
            auto u = p.r[i].up;
            if (!u.count)
                continue;
            any = true;
            int j = u.start - v;
            assert(j >= 0 && j < n);
            link[i - s.first] = head[j];
            head[j] = i;
        }
        if (!any)
            return;
        vector<int> degree(n), child(n, -1), sibling(n, -1), order, start;
        auto next = [&](int i) {
            int z = p.a[i + v].prev;
            return z < 0 ? -1 : z - v;
        };
        for (int i = 0; i < n; i++) {
            int t = next(i);
            if (t >= 0)
                degree[t]++;
        }
        for (int i = 0; i < n; i++)
            if (!degree[i])
                order.push_back(i);
        for (int j = 0; j < int(order.size()); j++) {
            int i = order[j], t = next(i);
            if (t < 0) {
                start.push_back(i);
                continue;
            }
            sibling[i] = child[t];
            child[t] = i;
            if (!--degree[t])
                order.push_back(t);
        }
        vector<Byte> buf(size_t(n) * H + 8);
        vector<int> pos(n + 1);
        vector<U> rot;
        auto fetch = [&](int x) {
            U a;
            memcpy(&a, buf.data() + x, 8);
            return a;
        };
        auto query = [&](int i, int d, int len, int c) {
            for (int j = head[i]; j >= 0; j = link[j - s.first]) {
                auto u = p.r[j].up;
                U w;
                if (d >= u.count)
                    w = fetch(pos[d - u.count]);
                else {
                    assert(c >= 0 && !rot.empty() && len < u.len);
                    int k = u.count - d, first = (c + k - 1) % int(rot.size());
                    w = join(rot[first], u.len - len, fetch(0));
                    cyclic++;
                }
                upbytes[j] = w & mask(min(H, u.len));
            }
        };
        auto tree = [&](int root, int c) {
            int x = root, d = 0, len = 0;
            while (true) {
                int name = p.a[v + x].word, size = p.length(name);
                // A zero label can be a sink or outside every requested span.
                memcpy(buf.data() + pos[d], &prefix[name], 8);
                pos[d + 1] = pos[d] + min(size, H);
                len += size;
                d++;
                query(x, d, len, c);
                if (child[x] >= 0) {
                    x = child[x];
                    continue;
                }
                while (true) {
                    d--;
                    len -= p.length(p.a[v + x].word);
                    if (x == root)
                        return;
                    if (sibling[x] >= 0) {
                        x = sibling[x];
                        break;
                    }
                    x = next(x);
                }
            }
        };
        for (int i : start)
            tree(i, -1);
        vector<int> cycle;
        for (int i = 0; i < n; i++)
            if (degree[i]) {
                cycle.clear();
                int x = i;
                do {
                    cycle.push_back(x);
                    degree[x] = 0;
                    x = next(x);
                } while (x != i);
                int k = cycle.size();
                auto push = [&](int j, U a) {
                    int id = p.a[v + cycle[j]].word;
                    assert(id > 0);
                    return join(prefix[id], p.length(id), a);
                };
                U w = 0;
                for (int j = H; j > 0; j--)
                    w = push((k - j % k) % k, w);
                rot.resize(k);
                for (int j = 0; j < k; j++)
                    rot[j] = w = push(j, w);
                for (int j = 0; j < k; j++) {
                    x = cycle[j];
                    query(x, 0, 0, j);
                    for (int y = child[x]; y >= 0; y = sibling[y])
                        tree(y, j);
                }
            }
    }
    template <bool reverse> void views(Stage s, vector<View> &a) {
        vector<char> state(s.n);
        vector<int> path;
        auto next = [&](int j) { return reverse ? p.a[j].prev : p.a[j].next; };
        auto apply = [&](int j, View prev) {
            View z;
            int id = p.a[j].word, d = p.length(id);
            if (!id)
                return z;
            if constexpr (reverse) {
                if (d <= H)
                    z.word =
                        ((d == 8 ? 0 : prev.word >> (8 * d)) | (prefix[id] << (8 * (H - d)))) &
                        mask(H);
            } else
                z.word = join(prefix[id], d, prev.word);
            if (d <= H)
                z.ends = ((prev.ends << d) | (1 << (d - 1))) & ((1 << H) - 1);
            return z;
        };
        int v = s.wires;
        for (int i = v; i < v + s.n; i++) {
            if (state[i - v])
                continue;
            path.clear();
            int j = i;
            while (j >= 0 && !state[j - v]) {
                state[j - v] = 1;
                path.push_back(j);
                j = next(j);
            }
            View tail;
            if (j >= 0 && state[j - v] == 1) {
                int q = j, visit[H];
                for (int t = 0; t < H; t++) {
                    visit[t] = q;
                    q = next(q);
                }
                for (int t = H - 1; t >= 0; t--)
                    tail = apply(visit[t], tail);
            } else if (j >= 0)
                tail = a[j];
            for (auto it = path.rbegin(); it != path.rend(); ++it) {
                state[*it - v] = 2;
                a[*it] = tail = apply(*it, tail);
            }
        }
        for (int i = v; i < v + s.n; i++) {
            int j = i;
            for (int k = popcount(unsigned(a[j].ends)); k; k--) {
                assert(j >= 0);
                j = next(j);
            }
            a[i].to = j;
        }
    }
    void prepare(int i) {
        auto [f, b] = p.r[i];
        int len = f.len + b.len;
        prefix[i] = join(front[f.start].word, f.len, upbytes[i]) & mask(len);
        if (len <= H)
            return;
        large++;
        bool up = b.len > H && f.len < H;
        if (!up && !(f.len > H && b.len < H))
            return;
        auto z = up ? back[b.start] : front[f.start];
        if (z.to < 0)
            return;
        int id = p.a[z.to].word, d = p.length(id);
        if (d <= H || len - d >= H)
            return;
        int a = bit_width(unsigned(z.ends)), r = up ? a : len - d - a, l = len - r - d;
        assert(l >= 0 && r >= 0 && l + r < H);
        Skip &s = skip[i];
        unary++;
        s.left = l;
        s.right = r;
        s.first = prefix[i] & mask(l);
        if (up) {
            s.last = top(z.word, r);
            fromback++;
        } else {
            int k = r - b.len, at = p.a[z.to].next;
            assert(k >= 0 && (!k || at >= 0));
            s.last = join(k ? front[at].word : 0, k, upbytes[i]) & mask(r);
        }
        auto child = skip[id];
        if (child.next >= 0 && child.left + child.right < H) {
            combined++;
            s.first |= child.first << (8 * s.left);
            s.left += child.left;
            s.last = (s.last << (8 * child.right)) | child.last;
            s.right += child.right;
            s.next = child.next;
        } else
            s.next = id;
        assert(s.left + s.right < 2 * H && p.length(s.next) + s.left + s.right == len);
    }
    explicit Reader(const Book &p)
        : p(p), prefix(p.r.size()), upbytes(p.r.size()), skip(p.r.size()), front(p.a.size()),
          back(p.a.size()) {
        for (int i = 1; i <= 256; i++)
            prefix[i] = i - 1;
        for (auto s : p.stages) {
            views<false>(s, front);
            views<true>(s, back);
            prefix_up(s);
            for (int i = s.first; i < s.last; i++)
                prepare(i);
        }
    }
    void store(Byte *dst, Pair w, int n) {
        assert(n >= 0 && n <= 16);
        if (n) {
            writes += (n + H - 1) / H;
            memcpy(dst, &w, n);
        }
    }
    template <bool rev> void path(Path h, Byte *dst, int level) {
        int j = h.start, k = h.len;
        while (k > 0) {
            steps++;
            assert(j >= 0);
            const auto z = rev ? back[j] : front[j];
            int d = k <= H ? k : bit_width(unsigned(z.ends));
            if (d) {
                auto w = rev ? top(z.word, d) : z.word;
                store(rev ? dst + k - d : dst, w, d);
                if (!rev)
                    dst += d;
                k -= d;
                j = z.to;
            } else {
                int id = p.a[j].word, len = p.length(id);
                assert(len > H && k >= len);
                visit(id, rev ? dst + k - len : dst, level + 1);
                if (!rev)
                    dst += len;
                k -= len;
                j = rev ? p.a[j].prev : p.a[j].next;
            }
        }
    }
    void visit(int id, Byte *dst, int level = 1) {
        int len = p.length(id);
        height = max(height, level);
        calls++;
        if (len <= H) {
            store(dst, prefix[id], len);
            return;
        }
        const auto &s = skip[id];
        if (s.next >= 0) {
            links++;
            store(dst, s.first, s.left);
            visit(s.next, dst + s.left, level + 1);
            store(dst + len - s.right, s.last, s.right);
        } else {
            auto rule = p.r[id];
            path<false>(rule.down, dst, level);
            path<true>(rule.up, dst + rule.down.len, level);
        }
    }
    vector<Byte> expand(int id) {
        vector<Byte> w(p.length(id));
        visit(id, w.data());
        return w;
    }
};
} // namespace stacks

#pragma once
// Trusted research data from entropy.rs. No production parser or malformed-input claim.
#include <bits/stdc++.h>
using namespace std;
using Byte = uint8_t;
struct Run {
    int a, w;
};
struct Block {
    int id = -1, p, n;
    uint32_t crc;
    array<Byte, 256> alphabet;
    vector<uint16_t> entropy;
    vector<Run> runs;
    bool read(istream &in) {
        uint32_t h[4];
        in.read((char *)h, 16);
        if (!in.gcount())
            return false;
        assert(in && h[2] >= 2 && h[2] <= 257 && h[3] <= 900100);
        id++;
        p = h[1];
        crc = h[0];
        in.read((char *)alphabet.data(), 256);
        entropy.resize(h[3]);
        in.read((char *)entropy.data(), entropy.size() * 2);
        assert(in && entropy.back() == h[2]);
        n = 0;
        runs.clear();
        auto m = alphabet;
        int z = 1, w = 0;
        for (auto v : entropy) {
            assert(v <= h[2]);
            if (v < 2) {
                w += (1 + v) * z;
                z *= 2;
                continue;
            }
            if (w) {
                runs.push_back({m[0], w});
                n += w;
            }
            if (v == h[2])
                break;
            rotate(m.begin(), m.begin() + v - 1, m.begin() + v);
            w = 1;
            z = 1;
        }
        assert(p < n && n <= 900000);
        return true;
    }
    vector<Byte> last() const {
        vector<Byte> l;
        l.reserve(n);
        for (auto [a, w] : runs)
            l.insert(l.end(), w, a);
        return l;
    }
};
template <class V> vector<int> standard(const V &l) {
    array<int, 257> c = {};
    for (auto a : l)
        c[a + 1]++;
    partial_sum(c.begin(), c.end(), c.begin());
    vector<int> f(l.size());
    int i = 0;
    for (auto a : l)
        f[i++] = c[a]++;
    return f;
}
vector<Byte> oracle(const vector<Byte> &l, int p) {
    auto f = standard(l);
    vector<Byte> text(l.size());
    for (int j = int(l.size()); j;) {
        text[--j] = l[p];
        p = f[p];
    }
    return text;
}
vector<Byte> finish(const vector<Byte> &text) {
    vector<Byte> v;
    int last = -1, k = 0;
    for (int a : text) {
        if (k == 4) {
            v.insert(v.end(), a, last);
            k = 0;
            last = -1;
        } else {
            v.push_back(a);
            k = a == last ? k + 1 : 1;
            last = a;
        }
    }
    assert(k != 4);
    return v;
}
// A strand in top order [x,x+w) points by LF to [y,y+w). Its word is read
// forward on the return from y to x, across each of its w occurrences.
namespace mono {
struct Arc {
    int x, y, w, label;
};
struct Order {
    vector<Arc> a;
    vector<int> X, Y;
    int n = 0;
    void verify() const {
        int s = 0, t = 0;
        assert(X.size() == a.size() && Y.size() == a.size());
        for (int j : X) {
            assert(s == a.at(j).x && a[j].w > 0);
            s += a[j].w;
        }
        for (int j : Y) {
            assert(t == a.at(j).y);
            t += a[j].w;
        }
        assert(s == n && t == n);
    }
    static Order initial(const vector<Run> &input) {
        Order o;
        array<int, 257> mass{}, pieces{};
        for (auto [a, w] : input) {
            mass[a + 1] += w;
            pieces[a + 1]++;
        }
        for (int a = 1; a <= 256; a++) {
            mass[a] += mass[a - 1];
            pieces[a] += pieces[a - 1];
        }
        o.Y.resize(input.size());
        for (auto [c, w] : input) {
            int id = o.a.size();
            o.a.push_back({o.n, mass[c], w, c + 1});
            o.X.push_back(id);
            o.Y[pieces[c]++] = id;
            mass[c] += w;
            o.n += w;
        }
        return o;
    }
};
struct Mark {
    int row, offset;
};
// With a non-BWT or a power, a marked short orbit can be isolated before the others.
// Dropping fixed points compacts both orders in exactly the same coordinates.
inline int prune(Order &o, Mark &m) {
    int omit = 0;
    for (auto a : o.a)
        if (a.x == a.y) {
            if (a.x <= m.row && m.row < a.x + a.w)
                return a.label;
            omit += a.w;
        }
    if (!omit)
        return 0;
    Order k;
    vector<int> ren(o.a.size(), -1);
    int p = 0, q = 0;
    for (int i : o.X) {
        auto a = o.a[i];
        if (a.x == a.y)
            continue;
        if (a.x <= m.row && m.row < a.x + a.w)
            p = k.n + m.row - a.x;
        ren[i] = k.a.size();
        k.X.push_back(ren[i]);
        a.x = k.n;
        k.n += a.w;
        k.a.push_back(a);
    }
    for (int i : o.Y)
        if (ren[i] >= 0) {
            int j = ren[i];
            k.Y.push_back(j);
            k.a[j].y = q;
            q += k.a[j].w;
        }
    assert(q == k.n && k.n == o.n - omit);
    m.row = p;
    o = move(k);
    return 0;
}
} // namespace mono
namespace linear {
using namespace mono;
inline void rotate_mark(Order &o, int p) {
    if (!p)
        return;
    auto cut = [&](bool low) {
        for (int id = 0; id < int(o.a.size()); id++) {
            auto a = o.a[id];
            int i = p - (low ? a.x : a.y);
            if (i <= 0 || i >= a.w)
                continue;
            int j = o.a.size();
            o.a[id].w = i;
            o.a.push_back({a.x + i, a.y + i, a.w - i, a.label});
            for (auto seq : {&o.X, &o.Y}) {
                auto it = find(seq->begin(), seq->end(), id);
                assert(it != seq->end());
                seq->insert(it + 1, j);
            }
            return;
        }
    };
    cut(true);
    cut(false);
    auto move = [&](int x) { return x - p + (x < p ? o.n : 0); };
    for (auto &a : o.a) {
        a.x = move(a.x);
        a.y = move(a.y);
    }
    rotate(o.X.begin(), find_if(o.X.begin(), o.X.end(), [&](int i) { return !o.a[i].x; }),
           o.X.end());
    rotate(o.Y.begin(), find_if(o.Y.begin(), o.Y.end(), [&](int i) { return !o.a[i].y; }),
           o.Y.end());
}
} // namespace linear
namespace seams {
using namespace mono;
inline int nontrivial(const Order &in) {
    int i = 0, j = 0, d = 0;
    for (int id : in.X) {
        int x = in.a[id].x;
        while (j + 1 < int(in.Y.size()) && x >= in.a[in.Y[j + 1]].y)
            ++j;
        d += x != in.a[in.Y[j]].y;
        i++;
    }
    return d;
}
struct Pass {
    int mass = 0, before = 0, retired = 0, common = 0, paths = 0, protected0 = 0;
    int wires = 0, bypassed = 0, bypassmass = 0, degree1 = 0, longest = 0;
    int after = 0, retained = 0, next = 0, paths2 = 0, products = 0;
    int waits = 0, splits = 0, sends = 0, tree = 0, tags = 0;
};
// Equal X and Y intervals can be removed as wires. Source zero stays marked.
// Retained X in path order starts each chain. The Y order is that of its last edge.
template <class G> Order contract(const Order &o, G &g, Pass &info) {
    const int r = o.a.size();
    vector<int> next(r, -1), gone(r), last(r, -1);
    int d = 0, j = 0;
    for (int id : o.X) {
        auto a = o.a[id];
        while (j + 1 < r && a.x >= o.a[o.Y[j + 1]].y)
            j++;
        int v = o.Y[j];
        auto e = o.a[v];
        if (a.x != e.y) {
            d++;
            continue;
        }
        if (a.w != e.w)
            continue;
        if (!a.x) {
            info.protected0++;
            continue;
        }
        next[v] = id;
        gone[id] = 1;
        info.wires++;
        info.bypassmass += a.w;
    }
    info.common = r - d;
    info.paths = d;
    Order h;
    h.a.reserve(r - info.wires);
    h.X.reserve(r - info.wires);
    h.Y.reserve(r - info.wires);
    for (int i : o.X)
        if (!gone[i]) {
            auto a = o.a[i];
            a.x = h.n;
            a.y = -1;
            int p = i, z = 0;
            while (next[p] >= 0) {
                p = next[p];
                assert(o.a[p].w == a.w && z < r);
                a.label = g.prod(o.a[p].label, a.label);
                z++;
                info.bypassed++;
            }
            info.longest = max(info.longest, z);
            info.degree1 += a.w == 1;
            last[p] = h.a.size();
            h.X.push_back(h.a.size());
            h.a.push_back(a);
            h.n += a.w;
        }
    int t = 0;
    for (int i : o.Y)
        if (last[i] >= 0) {
            auto &a = h.a[last[i]];
            a.y = t;
            t += a.w;
            h.Y.push_back(last[i]);
        }
    assert(t == h.n && t == o.n - info.bypassmass && h.a.size() == o.a.size() - info.wires);
    assert(int(h.a.size()) <= 3 * d + 1 && nontrivial(h) == d);
    h.verify();
    return h;
}
} // namespace seams
namespace bounded {
using namespace mono;
// Negative second operand is a power. Product order is chronological.
struct Rules {
    struct Rule {
        int left, right, length;
    };
    vector<Rule> a;
    int powers = 0, products = 0;
    Rules() : a(257, {0, 0, 1}) { a[0].length = 0; }
    int len(int i) const { return a[i].length; }
    int prod(int u, int v) {
        if (!u || !v)
            return u + v;
        int i = a.size();
        a.push_back({u, v, len(u) + len(v)});
        products++;
        return i;
    }
    int power(int u, int k) {
        assert(k > 0);
        if (k == 1)
            return u;
        int i = a.size();
        a.push_back({u, -k, len(u) * k});
        powers++;
        return i;
    }
    int count() const { return a.size() - 257; }
    vector<Byte> emit(int root, int n) const {
        vector<Byte> out;
        out.reserve(n);
        vector<int> at(a.size(), -1);
        vector<pair<int, int>> stack{{root, 0}};
        auto copy = [&](int pos, int w) {
            int x = out.size();
            assert(pos >= 0 && pos + w <= x && w > 0 && x + w <= n);
            out.resize(x + w);
            memcpy(out.data() + x, out.data() + pos, w);
        };
        while (!stack.empty()) {
            auto [u, b] = stack.back();
            stack.pop_back();
            if (u < 0) {
                u = -u;
                if (a[u].right < 0)
                    while (int(out.size()) < b + len(u)) {
                        int w = out.size() - b;
                        copy(b, min(w, len(u) - w));
                    }
                assert(int(out.size()) == b + len(u));
                at[u] = b;
                continue;
            }
            if (u <= 256) {
                assert(u > 0);
                out.push_back(Byte(u - 1));
                continue;
            }
            if (at[u] >= 0) {
                copy(at[u], len(u));
                continue;
            }
            stack.emplace_back(-u, out.size());
            if (a[u].right > 0)
                stack.emplace_back(a[u].right, 0);
            stack.emplace_back(a[u].left, 0);
        }
        assert(int(out.size()) == len(root) && !out.empty());
        for (int j = 0; int(out.size()) < n; j++) {
            Byte b = out[j];
            out.push_back(b);
        }
        return out;
    }
};
// Keep only the first edge of each maximal repetition. An overlapping strip
// has h starting points and two possible return lengths. The images rotate.
inline Order powers(const Order &o, Rules &g) {
    Order k;
    vector<pair<int, int>> ids(o.a.size());
    for (int i : o.X) {
        auto [x, y, w, label] = o.a[i];
        int h = abs(x - y);
        assert(h);
        auto add = [&](int s, int q) {
            int j = k.a.size();
            k.X.push_back(j);
            k.a.push_back({k.n, -1, s, g.power(label, q)});
            k.n += s;
            return j;
        };
        if (h >= w)
            ids[i] = {add(w, 1), -1};
        else if (w % h == 0)
            ids[i] = {add(h, w / h), -1};
        else {
            int q = w / h, r = w % h;
            int u = x < y ? add(r, q + 1) : add(h - r, q);
            int v = x < y ? add(h - r, q) : add(r, q + 1);
            ids[i] = {v, u};
        }
    }
    int s = 0;
    for (int i : o.Y)
        for (int j : {ids[i].first, ids[i].second})
            if (j >= 0) {
                k.Y.push_back(j);
                k.a[j].y = s;
                s += k.a[j].w;
            }
    assert(s == k.n);
    for (auto e : k.a)
        assert(abs(e.x - e.y) >= e.w);
    k.verify();
    return k;
}
struct Mask {
    struct Slice {
        int lo, hi, rank;
    };
    vector<Slice> keep;
    int n = 0;
    void add(int l, int r) {
        assert(l < r);
        int m = n;
        n += r - l;
        if (!keep.empty() && l == keep.back().hi)
            keep.back().hi = r;
        else
            keep.push_back({l, r, m});
    }
};
struct Atom {
    int lo, hi, incoming, outgoing;
};
inline vector<Atom> atoms(const Order &o) {
    vector<Atom> z;
    int i = 0, j = 0;
    for (int u = 0; u < o.n;) {
        int x = o.X[i], y = o.Y[j];
        auto f = o.a[x], g = o.a[y];
        int v = min(f.x + f.w, g.y + g.w);
        assert(v > u);
        z.push_back({u, v, y, x});
        u = v;
        i += f.x + f.w == u;
        j += g.y + g.w == u;
    }
    assert(i == j && i == int(o.a.size()));
    return z;
}
inline vector<int> colour(const Order &o, const vector<Atom> &z) {
    int r = o.a.size();
    vector<int> count(r), order, stack;
    for (auto [l, h, u, v] : z) {
        assert(u != v);
        count[u]++;
        count[v]++;
    }
    vector<int> idx(r + 1);
    partial_sum(count.begin(), count.end(), idx.begin() + 1);
    vector<int> p = idx, adj(idx.back());
    for (auto [l, h, u, v] : z) {
        adj[p[u]++] = v;
        adj[p[v]++] = u;
    }
    for (int i = 0; i < r; i++)
        if (count[i] <= 3)
            stack.push_back(i);
    while (!stack.empty()) {
        int i = stack.back();
        stack.pop_back();
        assert(count[i] >= 0 && count[i] <= 3);
        order.push_back(i);
        count[i] = -1;
        for (int j = idx[i]; j < idx[i + 1]; j++) {
            int t = adj[j];
            if (count[t] >= 0 && --count[t] == 3)
                stack.push_back(t);
        }
    }
    assert(int(order.size()) == r);
    vector<int> c(r, 4);
    for (auto it = order.rbegin(); it != order.rend(); it++) {
        int i = *it;
        unsigned mask = 15;
        for (int j = idx[i]; j < idx[i + 1]; j++)
            mask &= ~(1u << c[adj[j]]);
        assert(mask);
        c[i] = int(countr_zero(mask));
    }
    int shift = c[o.X[0]];
    for (int &x : c)
        x = (x + 4 - shift) % 4;
    for (auto [l, h, u, v] : z)
        assert(c[u] != c[v]);
    return c;
}

struct Charge {
    int advances = 0, decisions = 0, batches = 0, arcs = 0, max_length = 0;
};
// Propagate the selected starting intervals in parallel. Each advance uses
// one X-order intersection and one Y-ordered discharge. Swapping both would
// change the spelling convention. The count of advances is bounded a priori.
struct FirstReturn {
    struct Range {
        int x, y, w, id, word;
    };
    struct Slot {
        int next, out;
    };
    vector<Slot> list;
    vector<int> depth;
    Order result;
    Charge charge;
    Range cut(Range &p, int w) {
        assert(0 < w && w <= p.w);
        Range q = p;
        q.w = w;
        if (p.w > w) {
            int j = list.size(), after = list[p.id].next;
            list.push_back({after, -1});
            list[p.id].next = j;
            p.id = j;
        }
        p.x += w;
        p.y += w;
        p.w -= w;
        return q;
    }
    FirstReturn(const Order &o, const Mask &mask, int cap, Rules &rules) {
        assert(mask.n > 0 && mask.keep.front().lo == 0 && cap <= 4);
        vector<Range> v, tmp;
        for (auto [l, h, x] : mask.keep) {
            int j = list.size();
            v.push_back({x, l, h - l, j, 0});
            list.push_back({j + 1, -1});
        }
        list.back().next = -1;
        result.n = mask.n;
        vector<pair<int, int>> bin(o.a.size());
        array<int, 4> cursor{}, limit{};
        for (int step = 0; !v.empty(); step++) {
            if (step >= cap)
                throw logic_error("return-time bound violated");
            charge.batches++;
            tmp.clear();
            int t = 0;
            // Edges of f point in the order opposite the desired word.
            for (auto p : v)
                while (p.w) {
                    while (o.a[o.X[t]].x + o.a[o.X[t]].w <= p.y)
                        t++;
                    int i = o.X[t];
                    auto a = o.a[i];
                    Range q = cut(p, min(p.w, a.x + a.w - p.y));
                    q.y += a.y - a.x;
                    q.word = rules.prod(a.label, q.word);
                    if (!bin[i].second)
                        bin[i].first = tmp.size();
                    tmp.push_back(q);
                    bin[i].second = tmp.size();
                    charge.advances++;
                }
            v.clear();
            cursor[step] = result.a.size();
            int j = 0;
            for (int i : o.Y) {
                auto [lo, hi] = exchange(bin[i], {0, 0});
                for (int t = lo; t < hi; t++) {
                    auto p = tmp[t];
                    while (p.w) {
                        ++charge.decisions;
                        while (j < int(mask.keep.size()) && mask.keep[j].hi <= p.y)
                            j++;
                        if (j == int(mask.keep.size()) || p.y < mask.keep[j].lo) {
                            int end = j == int(mask.keep.size()) ? o.n : mask.keep[j].lo;
                            v.push_back(cut(p, min(p.w, end - p.y)));
                        } else {
                            auto s = mask.keep[j];
                            auto q = cut(p, min(p.w, s.hi - p.y));
                            list[q.id].out = result.a.size();
                            result.a.push_back({q.x, s.rank + q.y - s.lo, q.w, q.word});
                            depth.push_back(step + 1);
                        }
                    }
                }
            }
            limit[step] = result.a.size();
        }
        charge.arcs = result.a.size();
        charge.max_length = charge.batches;
        for (int i = 0; i != -1; i = list[i].next) {
            assert(list[i].out >= 0);
            result.X.push_back(list[i].out);
        }
        for (int y = 0; y < mask.n;) {
            int chosen = -1;
            for (int i = 0; i < cap; i++)
                if (cursor[i] < limit[i] && result.a[cursor[i]].y == y) {
                    assert(chosen < 0);
                    chosen = i;
                }
            assert(chosen >= 0);
            int id = cursor[chosen]++;
            result.Y.push_back(id);
            y += result.a[id].w;
        }
        assert(result.a.size() == list.size());
        result.verify();
    }
};
struct Round {
    int n = 0, r = 0, d = 0, exact = 0, wires = 0, pow = 0, atoms = 0, colours = 0;
    int rises = 0, n2 = 0, r2 = 0, d2 = 0, joins = 0, exp = 0, advance = 0, steps = 0;
};
struct NoAudit {
    void begin(const Order &) {}
    void filtered(const Order &, const Order &, int) {}
    void section(const Order &, const Order &, const Mask &) {}
    void done(const Order &) {}
};
template <class Audit = NoAudit> struct Program {
    Rules g;
    vector<Round> stats;
    int n, answer = 0;
    Program(Order o, int p, Audit audit = {}) : n(o.n) {
        linear::rotate_mark(o, p);
        Mark m{0, 0};
        while (true) {
            o.verify();
            audit.begin(o);
            Round s;
            s.n = o.n;
            s.r = o.a.size();
            s.d = seams::nontrivial(o);
            int p0 = g.powers, j0 = g.products;
            if ((answer = prune(o, m))) {
                stats.push_back(s);
                break;
            }
            audit.filtered(o, o, 0); // post-prune checkpoint
            seams::Pass a;
            auto h = seams::contract(o, g, a);
            s.exact = h.a.size();
            s.wires = a.bypassed;
            audit.filtered(o, h, 1);
            if ((answer = prune(h, m))) {
                s.joins = g.products - j0;
                stats.push_back(s);
                break;
            }
            audit.filtered(h, h, 0);
            auto k = powers(h, g);
            audit.filtered(h, k, 2);
            s.pow = k.a.size();
            auto z = atoms(k);
            s.atoms = z.size();
            auto c = colour(k, z);
            s.colours = *max_element(c.begin(), c.end()) + 1;
            Mask up;
            for (auto [l, u, i, j] : z)
                if (c[i] > c[j])
                    up.add(l, u);
            FirstReturn runs(k, up, 4, g);
            audit.section(k, runs.result, up);
            s.rises = runs.result.a.size();
            Mask large;
            for (int i : runs.result.X)
                if (runs.depth[i] >= 2) {
                    auto x = runs.result.a[i];
                    large.add(x.x, x.x + x.w);
                }
            FirstReturn minima(runs.result, large, 3, g);
            audit.section(runs.result, minima.result, large);
            s.n2 = minima.result.n;
            s.r2 = minima.result.a.size();
            s.d2 = seams::nontrivial(minima.result);
            assert(2 * s.n2 <= s.n && s.d2 <= s.d && s.d > 0);
            s.advance = runs.charge.advances + minima.charge.advances;
            s.steps = runs.charge.batches + minima.charge.batches;
            s.joins = g.products - j0;
            s.exp = g.powers - p0;
            o = move(minima.result);
            audit.done(o);
            stats.push_back(s);
        }
    }
    vector<Byte> emit() const { return g.emit(answer, n); }
};
} // namespace bounded

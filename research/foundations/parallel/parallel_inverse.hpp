#pragma once
// Serial execution of the constructions on finite trusted columns.
// Assertions must be enabled. No time or parallel implementation claim.
#include "bands.hpp"
#include "pass_tail.hpp"
#include <unordered_map>
#include <span>
namespace integrated {
using namespace measure;
using V = vector<int>;
using Key = __uint128_t;
struct Hash {
    size_t operator()(Key x) const {
        U v = U(x) ^ rotl(U(x >> 64), 17);
        v = (v ^ (v >> 28)) * 0x8114c69402a06ef9ULL;
        v = (v ^ (v >> 23)) * 0x9624c06d295c9c1dULL;
        return v ^ (v >> 30);
    }
};
struct Interval {
    int l, n;
    int end() const { return l + n; }
};
struct Info {
    long long cases = 0, rows = 0, runs = 0, asked = 0, ctx = 0, roots = 0, start = 0,
              ordinary = 0, tape = 0, vertices = 0, initial = 0, stops = 0, switches = 0,
              slices = 0, copywords = 0, loops = 0, periodic = 0, silent = 0, deaths = 0,
              closedq = 0, openq = 0, pieces = 0, listed = 0, words = 0, joins = 0,
              delivered = 0;
    int maxdepth = 0, maxstage = 0;
    bands::Stats fold;
    pass_tail::Stats tail;
};
struct Index {
    const Column &col;
    int b, n;
    array<int, 256> base{};
    explicit Index(const Column &a) : col(a), b(a.b), n(a.n) {
        for (int c : a.alphabet) {
            int p = 0;
            for (int j = 0; j < b; j++)
                p = a.level[j].follow(p, (c >> j) & 1);
            base[c] = a.c[c] - p;
        }
    }
    Interval extend(int c, Interval r) const {
        int x = col.prefix(c, r.l);
        return {x, col.prefix(c, r.end()) - x};
    }
    int symbol(int i) const {
        int c = 0;
        for (int j = 0; j < b; j++)
            c |= int(bit(col.plane[j], i)) << j;
        return c;
    }
    template <class F> void branch(Interval r, F f) const {
        // Enumerate only present intervals by following the bit-level rank indexes.
        auto walk = [&](auto &&self, int j, int c, int x, int y) -> void {
            if (j == b) {
                f(c, Interval{base[c] + x, y - x});
                return;
            }
            auto &l = col.level[j];
            int s = l.dir.ones(l.mask, x), t = l.dir.ones(l.mask, y);
            if (x - s < y - t)
                self(self, j + 1, c, x - s, y - t);
            if (s < t)
                self(self, j + 1, c + (1 << j), l.z + s, l.z + t);
        };
        walk(walk, 0, 0, r.l, r.end());
    }
};
struct Selection {
    const Index &ix;
    Info &stats;
    int k, b, h;
    struct Prefix {
        Key key;
        Interval span;
        int q;
    };
    vector<Prefix> names;
    vector<Interval> roots;
    unordered_map<Key, int, Hash> uid;
    Bits periodic, start;
    Selection(const Index &i, int k, Info &stats)
        : ix(i), stats(stats), k(k), b(i.b), h(3 * k), periodic(blank(i.n)), start(blank(i.n)) {
        assert(k >= 1 && 4 * k * b <= 128);
        vector<Prefix> a{{0, {0, ix.n}, 0}}, r;
        for (int j = 0; j < 4 * k; j++) {
            r.clear();
            for (auto z : a)
                ix.branch(z.span, [&](int c, Interval v) {
                    r.push_back({z.key | (Key(c) << (b * j)), v, 0});
                });
            a.swap(r);
            stats.ctx += a.size();
            if (j + 1 == h) {
                uid.reserve(a.size());
                for (auto z : a) {
                    for (int p = 1; p <= k; p++) {
                        if (((z.key ^ (z.key >> (p * b))) & ((Key(1) << ((h - p) * b)) - 1)) ==
                            0) {
                            z.q = p;
                            set_range(periodic, z.span.l, z.span.end());
                            stats.periodic += z.span.n;
                            break;
                        }
                    }
                    uid.emplace(z.key, int(names.size()));
                    names.push_back(z);
                }
            }
        }
        choose(a);
    }
    int digit(Key x, int p) const { return (x >> ((h - 1 - p) * b)) & low(b); }
    Key prev(Key x, int q) const { return (x >> b) | (Key(digit(x, q - 1)) << ((h - 1) * b)); }
    void choose(const vector<Prefix> &a) {
        // Finite alternative to enumerating all polynomials at the asymptotic cutoff.
        // Test eight deterministic seeds on the observed types. No worst-case size
        // guarantee for this sample. Every ordering separately guarantees coverage.
        using Scores = array<U, 8>;
        vector<Scores> rank(names.size());
        mt19937_64 g(26471932);
        constexpr U prime = (U(1) << 61) - 1;
        for (int j = 0; j < 8; j++) {
            U c[5];
            for (U &x : c)
                x = g() % prime;
            for (int i = 0; i < int(names.size()); i++) {
                U y = c[0];
                for (int t = 1; t <= 4; t++)
                    y = (Key(y) * i + c[t]) % prime;
                rank[i][j] = y;
            }
        }
        vector<Byte> best(a.size());
        array<int, 8> cost{};
        V type(k + 1);
        for (int j = 0; j < int(a.size()); j++) {
            auto &u = a[j];
            auto at = [&](int d) {
                return uid.at((u.key >> ((k - d) * b)) & ((Key(1) << (h * b)) - 1));
            };
            type[0] = at(0);
            if (names[type[0]].q)
                continue;
            if (names[at(1)].q || k <= 2) {
                best[j] = 255;
                continue;
            }
            int d = 1;
            for (; d < k; d++) {
                type[d] = at(d);
                if (names[type[d]].q)
                    break;
            }
            if (d != k)
                continue;
            for (int z = 0; z < 8; z++) {
                int winner = 0;
                for (d = 1; d < k; d++) {
                    int x = type[d], y = type[winner];
                    if (pair(rank[x][z], x) < pair(rank[y][z], y))
                        winner = d;
                }
                if (!winner || winner == k - 1) {
                    best[j] |= 1u << z;
                    cost[z] += u.span.n;
                }
            }
        }
        int z = min_element(cost.begin(), cost.end()) - cost.begin();
        for (int j = 0; j < int(a.size()); j++)
            if ((best[j] >> z) & 1) {
                auto v = a[j].span;
                roots.push_back(v);
                stats.roots++;
                stats.start += v.n;
                set_range(start, v.l, v.end());
            }
    }
};

struct Observation {
    int row, offset;
};
struct Segment {
    int from, to, len, q, exception;
    U word;
    vector<Observation> visits;
    int letter(int b, int j) const {
        assert(j >= 0 && j < len);
        if (q && j == len - 1 && exception >= 0)
            return exception;
        return int((word >> ((q ? j % q : j) * b)) & low(b));
    }
    void add(int x, int off) {
        assert(off >= 0 && off < len && (visits.empty() || visits.back().offset < off));
        visits.push_back({x, off});
    }
};
using Segments = vector<Segment>;

struct Ordinary {
    const Selection &sel;
    const Index &ix;
    const Bits &watch;
    Info &st;
    struct Atom {
        int c, n, query;
    };
    struct Group {
        int c, id, n;
        Bits unary;
    };
    struct Reply {
        int base, depth;
        U word;
        V stop;
    };
    vector<Reply> dest;
    bands::Tree tree;
    V meta;
    int node(int n, Bits split, array<int, 2> e, int reply = -1) {
        int u = tree.size();
        meta.push_back(reply);
        tree.emplace_back(0, n, move(split));
        tree.back().child = e;
        return u;
    }
    // Translate successive zero-ordinal intervals in a child's unary cells.
    static int after(const Group &a, int start, int mass) {
        assert(mass > 0);
        while (start < a.n) {
            int bits = min(64, a.n - start);
            U x = (~take(a.unary, start, bits)) & low(bits);
            int z = popcount(x);
            if (z >= mass)
                return start + 1 + countr_zero(deposit(U(1) << (mass - 1), x));
            start += bits;
            mass -= z;
        }
        throw logic_error("cell count");
    }
    Group combine(span<Group> v, const vector<Atom> &atoms, int depth) {
        int k = v.size();
        assert(k);
        if (k == 1 && atoms.size() == 1 && atoms[0].query < 0)
            return move(v[0]);
        Group child[2]{{-1, -1, 0, {}}, {-1, -1, 0, {}}};
        int cut = k == 1 ? 256 : v[k / 2].c;
        if (k == 1)
            child[0] = move(v[0]);
        else {
            vector<Atom> hits[2];
            for (auto a : atoms) {
                auto &p = hits[a.c >= cut];
                if (!p.empty() && p.back().c == a.c)
                    p.back().n += a.n;
                else
                    p.push_back({a.c, a.n, -1});
            }
            child[0] = combine(v.first(k / 2), hits[0], depth);
            child[1] = combine(v.subspan(k / 2), hits[1], depth);
        }
        int count = 0;
        for (auto x : atoms)
            count += x.query >= 0;
        int width = child[0].n + child[1].n;
        auto code = blank(width), stop = blank(width + count), data = blank(width + count);
        V query;
        int n = 0, m = 0, ptr[2]{};
        for (auto x : atoms) {
            int r = x.c >= cut;
            auto &a = child[r];
            if (x.query >= 0) {
                mark(stop, n);
                mark(data, n++);
                query.push_back(x.query);
                st.stops++;
            }
            int u = ptr[r], y = after(a, u, x.n);
            bands::transfer(data, n, a.unary, u, y - u, st.copywords);
            if (r)
                set_range(code, m, m + y - u);
            n += y - u;
            m += y - u;
            ptr[r] = y;
            st.slices++;
        }
        assert(m == width && n == width + count && ptr[0] == child[0].n &&
               ptr[1] == child[1].n);
        int id = child[0].id;
        if (k > 1)
            id = node(width, move(code), {child[0].id, child[1].id});
        if (count) {
            int q = node(count, {}, {-1, -1}, dest.size());
            dest.push_back({-1, depth, 0, move(query)});
            id = node(n, move(stop), {id, q});
        }
        return {-1, id, n, move(data)};
    }
    Group grow(Interval a, int depth, U word) {
        assert(depth <= 2 * sel.k);
        if (depth && (bit(sel.start, a.l) || bit(sel.periodic, a.l))) {
            int u = node(a.n, {}, {-1, -1}, dest.size());
            dest.push_back({a.l, depth, word, {}});
            return {-1, u, a.n, blank(a.n)};
        }
        st.ordinary += a.n;
        vector<Group> v;
        ix.branch(a, [&](int c, Interval r) {
            auto y = grow(r, depth + 1, word | (U(c) << (depth * ix.b)));
            y.c = c;
            v.push_back(move(y));
        });
        sort(v.begin(), v.end(), [](auto &x, auto &y) { return x.c < y.c; });
        // The finite program uses scalar scanning for literal runs on this interval.
        vector<Atom> atoms;
        for (int j = a.l; j < a.end(); j++) {
            int c = ix.symbol(j), u = bit(watch, j) ? j : -1;
            if (atoms.empty() || atoms.back().c != c || u >= 0)
                atoms.push_back({c, 1, u});
            else
                atoms.back().n++;
        }
        return combine(v, atoms, depth);
    }
    void run(Interval a, Segments &z) {
        dest.clear();
        tree.clear();
        meta.clear();
        auto root = grow(a, 0, 0);
        st.tape += root.n;
        assert(root.id == int(tree.size()) - 1);
        reverse(tree.begin(), tree.end());
        reverse(meta.begin(), meta.end());
        int h = 0;
        for (auto &v : tree) {
            h = max(h, v.depth);
            for (int &c : v.child)
                if (c >= 0) {
                    c = root.id - c;
                    tree[c].depth = v.depth + 1;
                }
        }
        st.maxdepth = max(st.maxdepth, h);
        st.vertices += tree.size();
        auto p = bands::Maps::initial(tree);
        st.initial += p.st.rec;
        auto limit = p.st.rec;
        for (int d : {2, 6, 18}) {
            if (p.b >= h)
                break;
            p = p.fold(tree, d);
            st.fold.add(p.st);
            assert(p.st.rec <= limit);
        }
        vector<Bits> msg(tree.size());
        for (int j = 0; j < int(tree.size()); j++)
            if (tree[j].leaf()) {
                for (int u = 0; u < tree[j].n; u++)
                    msg[j].push_back((U(meta[j]) << 32) | U(u));
            }
        st.switches += p.relay(tree, msg, 64, false);
        int at = a.l;
        vector<Observation> ask;
        for (U x : msg[0]) {
            auto &d = dest.at(x >> 32);
            int ord = unsigned(x);
            if (d.base < 0)
                ask.push_back({d.stop.at(ord), d.depth});
            else {
                z.push_back({at++, d.base + ord, d.depth, 0, -1, d.word, move(ask)});
                ask.clear();
            }
        }
        assert(ask.empty() && at == a.end());
    }
    Ordinary(const Selection &s, const Bits &w, Segments &v)
        : sel(s), ix(s.ix), watch(w), st(s.stats) {
        for (auto a : s.roots)
            run(a, v);
    }
};

// Open the cycle at a shortest phase and close it using two weighted queues.
struct Periodic {
    const Selection &s;
    const Index &ix;
    Info &st;
    const Bits &watch;
    Segments &out;
    int cap;
    struct Birth {
        int row, step;
    };
    struct End {
        int row, step;
    };
    struct Slice {
        int pos, t;
    };
    void cycle(vector<Interval> phase, V letters, int q) {
        int shift =
            min_element(phase.begin(), phase.end(), [](auto x, auto y) { return x.n < y.n; }) -
            phase.begin();
        rotate(phase.begin(), phase.begin() + shift, phase.end());
        rotate(letters.begin(), letters.begin() + shift, letters.end());
        V l(q), r(q);
        vector<Bits> gone(q);
        int D = 0;
        for (int t = 0; t < q; t++) {
            auto v = phase[t];
            int k = (t + 1) % q, c = letters[t];
            auto y = ix.extend(c, v);
            l[k] = y.n ? y.l - phase[k].l : 0;
            r[k] = phase[k].n - l[k] - y.n;
            assert(l[k] >= 0 && r[k] >= 0);
            D += l[k] + r[k];
            gone[t] = blank(v.n);
            for (int j = 0; j < v.n; j += 64) {
                int b = min(64, v.n - j);
                U diff = 0;
                for (int z = 0; z < ix.b; z++) {
                    U value = take(ix.col.plane[z], v.l + j, b);
                    diff |= ((c >> z) & 1) ? ~value : value;
                }
                gone[t][j / 64] = diff & low(b);
            }
        }
        st.loops++;
        st.deaths += D;
        int a = phase[0].n, span = a + 2 * D;
        Bits live = blank(span), questions = blank(span);
        int left = D, right = D + a;
        set_range(live, left, right);
        vector<Birth> born;
        vector<End> end(D);
        vector<pair<int, End>> holes;
        vector<vector<Slice>> by_phase(q);
        V name(2 * D, -1);
        auto old = [&](int i) { return i >= D && i < D + a; };
        auto loc = [&](int i) -> int & {
            assert(!old(i));
            return name.at(i < D ? i : i - a);
        };
        for (int t = 0; t < q; t++) {
            int used = 0;
            for (int j = 0; j < int(live.size()); j++) {
                U x = live[j];
                int cnt = popcount(x);
                U d = deposit(take(gone[t], used, cnt), x);
                U b = deposit(take(watch, phase[t].l + used, cnt), x);
                questions[j] |= b;
                for (U z = d | b; z; z &= z - 1) {
                    int bit = countr_zero(z), i = 64 * j + bit;
                    int row = phase[t].l + used + popcount(x & low(bit));
                    if ((b >> bit) & 1)
                        by_phase[t].push_back({i, row});
                    if ((d >> bit) & 1) {
                        if (old(i))
                            holes.emplace_back(i - D, End{row, t});
                        else
                            end[loc(i)] = {row, t};
                    }
                }
                live[j] ^= d;
                used += cnt;
            }
            assert(used == phase[t].n);
            int k = (t + 1) % q;
            left -= l[k];
            auto create = [&](int i, int row) {
                mark(live, i);
                loc(i) = born.size();
                born.push_back({row, t + 1});
                end[loc(i)] = {-1, -1};
            };
            for (int j = 0; j < l[k]; j++)
                create(left + j, phase[k].l + j);
            for (int j = 0; j < r[k]; j++)
                create(right + j, phase[k].end() - r[k] + j);
            right += r[k];
        }
        assert(int(born.size()) == D);
        Directory dir(questions);
        vector<vector<Observation>> local(dir.c.back());
        for (int t = 0; t < q; t++)
            for (auto [i, row] : by_phase[t])
                local[dir.ones(questions, i)].push_back({row, t});
        V slot(D);
        for (int i = 0; i < left; i++)
            assert(name[i] == -1);
        for (int i = left; i < D; i++)
            slot[loc(i)] = i;
        for (int i = D + a; i < right; i++)
            slot[loc(i)] = i;
        auto absorb = [&](Segment &path, int i, int base) {
            if (!bit(questions, i))
                return;
            for (auto hit : local.at(dir.ones(questions, i))) {
                path.add(hit.row, base + hit.offset);
                st.openq++;
            }
        };
        vector<U> pattern(q);
        for (int t = 0; t < q; t++)
            for (int j = 0; j < q; j++)
                pattern[t] |= U(letters[(t + j) % q]) << (ix.b * j);
        auto start = [&](int id, End death, int distance) {
            auto x = born[id];
            int c = ix.symbol(death.row);
            assert(c != letters[death.step]);
            Segment z{x.row, ix.col.prefix(c, death.row), distance, q,
                      c,     pattern[x.step % q],         {}};
            absorb(z, slot[id], -x.step);
            return z;
        };
        for (int i = 0; i < D; i++)
            if (end[i].step >= 0)
                out.push_back(start(i, end[i], end[i].step + 1 - born[i].step));
        V li, ri;
        each(live, [&](int j) {
            if (!old(j))
                (j < D ? li : ri).push_back(loc(j));
        });
        reverse(ri.begin(), ri.end());
        // Address holes by rank. There is no sort of interior questions.
        Bits missing = blank(a);
        for (auto z : holes)
            mark(missing, z.first);
        Directory hd(missing);
        V ids;
        vector<End> where(holes.size());
        for (auto [j, u] : holes)
            where[hd.ones(missing, j)] = u;
        each(missing, [&](int i) { ids.push_back(i); });
        int n = ids.size(), lo = li.empty() ? 0 : ids.at(li.size() - 1) + 1;
        int hi = ri.empty() ? a : ids.at(li.size());
        assert(n == int(li.size() + ri.size()) && lo <= hi);
        st.silent += int64_t(hi - lo) * q;
        each(questions, [&](int i) {
            if (i < D + lo || i >= D + hi)
                return;
            int x = phase[0].l + i - D;
            out.push_back({x, x, q, q, -1, pattern[0], local[dir.ones(questions, i)]});
            st.closedq += out.back().visits.size();
        });
        auto close = [&](bool rev, const V &labels, int length) {
            if (!length) {
                assert(labels.empty());
                return;
            }
            auto revpos = [&](int j) { return rev ? a - 1 - j : j; };
            auto pick = [&](int j) { return rev ? n - 1 - j : j; };
            Bits d = blank(length), ask = blank(length);
            for (int j = 0; j < int(labels.size()); j++)
                mark(d, revpos(ids[pick(j)]));
            each(questions, [&](int i) {
                if (old(i) && revpos(i - D) < length)
                    mark(ask, revpos(i - D));
            });
            auto y = pass_tail::solve(length, d, ask, cap);
            st.tail.add(y.st);
            assert(y.ends.size() == labels.size());
            for (int j = 0; j < int(labels.size()); j++) {
                int id = labels[j];
                auto [row, p] = y.ends[j];
                int at = revpos(row);
                assert(bit(missing, at));
                auto death = where[hd.ones(missing, at)];
                int elapsed = q - born[id].step;
                auto z = start(id, death, elapsed + p * q + death.step + 1);
                for (auto [position, pass] : y.hits[j])
                    absorb(z, D + revpos(position), elapsed + pass * q);
                out.push_back(move(z));
            }
        };
        close(false, li, lo);
        close(true, ri, a - hi);
    }
    Periodic(const Selection &s, const Bits &w, Segments &v, int cap)
        : s(s), ix(s.ix), st(s.stats), watch(w), out(v), cap(cap) {
        vector<Byte> seen(s.names.size());
        for (int i = 0; i < int(s.names.size()); i++)
            if (!seen[i] && s.names[i].q) {
                vector<Interval> p;
                V c;
                int q = s.names[i].q;
                Key x = s.names[i].key;
                for (int t = 0; t < q; t++) {
                    auto it = s.uid.find(x);
                    if (it != s.uid.end()) {
                        int j = it->second;
                        assert(!seen[j] && s.names[j].q == q);
                        seen[j] = 1;
                        p.push_back(s.names[j].span);
                    } else
                        p.push_back({0, 0});
                    c.push_back(s.digit(x, q - 1));
                    x = s.prev(x, q);
                }
                assert(x == s.names[i].key);
                cycle(move(p), move(c), q);
            }
    }
};

// Find the first marked piece including the departure, total distance
// to it, and lap length, starting at every piece on every cycle.
struct Arc {
    int to, dist, first, off;
};
struct Answer {
    int first, off, lap;
};
inline vector<Answer> inclusive(vector<Arc> a, Info &st, int level = 1) {
    int n = a.size();
    vector<Answer> y(n);
    if (!n)
        return y;
    st.maxstage = max(st.maxstage, level);
    st.listed += n;
    V color(n), prev(n, -1), ren(n, -1);
    vector<V> bucket(64);
    for (int i = 0; i < n; i++) {
        int j = a[i].to;
        assert(prev.at(j) < 0);
        prev[j] = i;
        if (i == j)
            continue;
        int b = countr_zero(unsigned(i ^ j));
        color[i] = 2 * b + ((i >> b) & 1);
        bucket[color[i]].push_back(i);
    }
    vector<Byte> cut(n);
    for (auto &v : bucket)
        for (int i : v) {
            assert(color[i] != color[a[i].to]);
            if (!cut[prev[i]] && !cut[a[i].to])
                cut[i] = 1;
        }
    int m = 0;
    for (int i = 0; i < n; i++)
        if (i != a[i].to && !cut[i])
            ren[i] = m++;
    assert(m <= 2LL * n / 3);
    vector<Arc> sub(m);
    for (int i = 0; i < n; i++)
        if (ren[i] >= 0) {
            auto f = a[i];
            if (cut[f.to]) {
                auto g = a[f.to];
                if (f.first < 0 && g.first >= 0) {
                    f.first = g.first;
                    f.off = f.dist + g.off;
                }
                f.to = g.to;
                f.dist += g.dist;
            }
            assert(ren[f.to] >= 0);
            f.to = ren[f.to];
            sub[ren[i]] = f;
        }
    auto z = inclusive(move(sub), st, level + 1);
    for (int i = 0; i < n; i++)
        if (!cut[i]) {
            auto f = a[i];
            if (f.to == i)
                y[i] = {f.first, f.off, f.dist};
            else
                y[i] = z[ren[i]];
        }
    for (int i = 0; i < n; i++)
        if (cut[i]) {
            auto f = a[i];
            assert(!cut[f.to]);
            auto b = y[f.to];
            y[i] = {f.first >= 0 ? f.first : b.first, f.first >= 0 ? f.off : f.dist + b.off,
                    b.lap};
        }
    return y;
}

struct Path {
    int to = -1, n = 0, lap = 0;
    vector<U> packed;
    int letter(int i, int b) const {
        int z = 64 / b;
        assert(0 <= i && i < n);
        return (packed.at(i / z) >> ((i % z) * b)) & low(b);
    }
};
struct AnswerSet {
    vector<Path> out;
    Directory rank;
    const Bits &watch;
    explicit AnswerSet(const Bits &m) : rank(m), watch(m) { out.resize(rank.c.back()); }
    const Path &at(int x) const {
        assert(bit(watch, x));
        return out.at(rank.ones(watch, x));
    }
    void assemble(const Index &ix, const Segments &z, Info &st) {
        struct Piece {
            int id, first, len, x, y;
        };
        vector<Piece> a;
        auto starts = blank(ix.n);
        int requests = 0;
        for (int j = 0; j < int(z.size()); j++) {
            auto &s = z[j];
            int x = s.from, t = 0;
            auto emit = [&](int y, int e) {
                assert(!bit(starts, x) && e > t);
                mark(starts, x);
                a.push_back({j, t, e - t, x, y});
                x = y;
                t = e;
            };
            for (auto v : s.visits) {
                assert(bit(watch, v.row));
                requests++;
                if (!v.offset)
                    assert(v.row == x && t == 0);
                else
                    emit(v.row, v.offset);
            }
            emit(s.to, s.len);
        }
        assert(requests == int(out.size()));
        int n = a.size();
        st.pieces += n;
        Directory tab(starts);
        auto slot = [&](int x) {
            assert(bit(starts, x));
            return tab.ones(starts, x);
        };
        V id(n), next(n), pr(n, -1);
        for (int i = 0; i < n; i++)
            id[slot(a[i].x)] = i;
        vector<Arc> f(n), g(n);
        for (int i = 0; i < n; i++) {
            auto u = a[i];
            int j = next[i] = id[slot(u.y)];
            assert(pr[j] < 0);
            pr[j] = i;
            f[i] = {j, u.len, bit(watch, u.x) ? i : -1, 0};
            g[j] = {i, u.len, bit(watch, u.y) ? j : -1, 0};
        }
        auto fw = inclusive(move(f), st), bw = inclusive(move(g), st);
        int b = ix.b, per = 64 / b;
        vector<vector<Byte>> filled(out.size());
        for (int i = 0; i < n; i++) {
            assert(fw[i].lap == bw[i].lap);
            auto u = a[i];
            if (!bit(watch, u.x))
                continue;
            auto t = fw[next[i]];
            int k = rank.ones(watch, u.x);
            auto &p = out.at(k);
            p.n = u.len + t.off;
            p.to = a.at(t.first).x;
            p.lap = t.lap;
            assert(p.n > 0 && p.n <= p.lap && bit(watch, p.to));
            p.packed.resize((p.n + per - 1) / per);
            filled[k].resize(p.packed.size());
            st.words += p.packed.size();
            st.delivered += p.n;
        }
        for (int i = 0; i < n; i++)
            if (bw[i].first >= 0) {
                int k = rank.ones(watch, a[bw[i].first].x);
                auto &p = out[k];
                int off = bw[i].off;
                assert(off + a[i].len <= p.n);
                for (int r = ((off + per - 1) / per) * per; r < off + a[i].len; r += per) {
                    int j = i, l = r - off, t = 0;
                    U word = 0;
                    while (t < per && r + t < p.n) {
                        auto u = a[j];
                        int d = min({u.len - l, per - t, p.n - r - t});
                        assert(d > 0);
                        auto &s = z[u.id];
                        for (int h = 0; h < d; h++)
                            word |= U(s.letter(b, u.first + l + h)) << ((t + h) * b);
                        t += d;
                        j = next[j];
                        l = 0;
                        st.joins++;
                    }
                    assert(!filled[k].at(r / per));
                    filled[k][r / per] = 1;
                    p.packed[r / per] = word;
                }
            }
        for (auto &f : filled)
            for (int x : f)
                assert(x == 1);
    }
};
inline AnswerSet solve(const vector<Byte> &l, int k, const Bits &watch, int cap, Info &st) {
    st.cases++;
    st.rows += l.size();
    for (int i = 0; i < int(l.size()); i++)
        st.runs += !i || l[i] != l[i - 1];
    AnswerSet a(watch);
    st.asked += a.out.size();
    Column c(l);
    Index ix(c);
    Selection choice(ix, k, st);
    Segments z;
    Ordinary first(choice, watch, z);
    Periodic last(choice, watch, z, cap);
    a.assemble(ix, z, st);
    return a;
}
} // namespace integrated

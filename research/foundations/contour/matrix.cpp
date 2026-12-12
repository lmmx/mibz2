#include "anchored.hpp"

using namespace stacks;
namespace trial {
using Time = uint64_t;
inline Time now() {
    timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return Time(t.tv_sec) * 1000000000 + t.tv_nsec;
}
struct Meter {
    Time construction, setup, emit, description, delivery;
};
struct Raw {
    size_t count, mark, n;
    const uint16_t *a;
};
inline Graph initial(Raw z) {
    Graph g;
    g.V = 1;
    g.a.reserve(z.count + 3);
    g.X.reserve(z.count + 3);
    g.Y.reserve(z.count + 3);
    int x = 0, c = int(z.a[0] >> 8);
    array<int, 257> freq{};
    int first = -1, primary = -1;
    auto emit = [&](int c, int w) {
        if (w) {
            g.X.push_back(g.add(0, 0, w, c + 1));
            freq[c + 1]++;
            x += w;
        }
    };
    for (size_t i = 0; i < z.count;) {
        c = z.a[i] >> 8;
        int w = 0;
        do {
            w += z.a[i] & 255;
            i++;
        } while (i < z.count && z.a[i] >> 8 == c);
        if (x <= int(z.mark) && z.mark < x + w) {
            int u = int(z.mark) - x;
            emit(c, u);
            primary = g.X.size();
            first = c;
            g.X.push_back(g.add(0, ~0, 1, 0));
            freq[c + 1]++;
            x++;
            emit(c, w - u - 1);
        } else
            emit(c, w);
    }
    if (x != int(z.n) || primary < 0)
        abort();
    g.Y.resize(g.X.size());
    partial_sum(freq.begin(), freq.end(), freq.begin());
    int q = g.add(~0, 0, 1, first + 1);
    for (int j : g.X) {
        int i = (j == primary ? q : j);
        g.Y[freq[g.a[i].label - 1]++] = i;
    }
    return g;
}
} // namespace trial

namespace trial {
pair<mono::Order, int> strips(const Raw &z) {
    vector<Run> v;
    v.reserve(z.count + 2);
    int primary = -1, x = 0;
    for (size_t i = 0; i < z.count;) {
        int c = z.a[i] >> 8, w = 0;
        do {
            w += z.a[i] & 255;
            i++;
        } while (i < z.count && z.a[i] >> 8 == c);
        if (x <= int(z.mark) && int(z.mark) < x + w) {
            int k = z.mark - x;
            if (k)
                v.push_back({c, k});
            primary = v.size();
            v.push_back({c, 1});
            if (k + 1 < w)
                v.push_back({c, w - k - 1});
        } else
            v.push_back({c, w});
        x += w;
    }
    if (primary < 0 || x != int(z.n))
        abort();
    return {mono::Order::initial(v), primary};
}
using Source = pair<mono::Order, int>;

using namespace live;
Reel sorted(const Reel &r) {
    auto s = r;
    vector<int> id(s.a.size());
    int j = s.first, u = 0;
    do {
        id[j] = u++;
        j = s.a[j].next();
    } while (j != s.first);
    int b = 0;
    do {
        auto x = r.a[j];
        int p = r.size(j);
        memcpy(s.raw.data() + b, r.raw.data() + x.begin(), p);
        auto &v = s.a[id[j]];
        v.data = Record::fields(b, id[x.next()], x.len());
        if (x.len())
            v.give(id[x.owner()], x.offset());
        b += p;
        j = x.next();
    } while (j != s.first);
    s.first = 0;
    return s;
}
struct Store {
    Supply given, chronological;
    literal::Plan p;
    explicit Store(Reel r) : given(r), chronological(sorted(r)), p(Reel::Fill(r).compile()) {}
};
template <int T> Reel acquire(const Source &u) {
    return Reel(stems::Pattern<T>(u.first, u.second));
}
struct Frame {
    Store a, b;
    explicit Frame(const Source &u) : a(acquire<8>(u)), b(acquire<16>(u)) {}
};
extern "C" Frame *oracle_store(const Raw *z) {
    return new Frame(strips(*z));
}
extern "C" void oracle_release(Frame *f) {
    delete f;
}
template <int T> void measure(int mode, const Store &f, const Raw *z, Byte *out, Meter *m) {
    auto t0 = now();
    optional<Supply> data;
    optional<Resolve<false>> h;
    if (mode == 1)
        data.emplace(acquire<T>(strips(*z)));
    auto t1 = now();
    if (mode != 4) {
        auto &a = data ? *data : (mode == 3 ? f.chronological : f.given);
        m->description = a.bytes();
        h.emplace(a.n, out);
        h->place(a);
        m->delivery = h->a.size() * sizeof(Cell);
    }
    auto t2 = now();
    if (h)
        h->run();
    else {
        m->delivery = f.p.bytes();
        f.p.emit(out);
    }
    m->construction = t1 - t0;
    m->setup = t2 - t1;
    m->emit = now() - t2;
}
extern "C" void trial_block(int mode, const Frame *f, const Raw *z, Byte *out, Meter *m) {
    if (mode >= 1 && mode <= 4)
        measure<8>(mode, f->a, z, out, m);
    else if (mode >= 5 && mode <= 8)
        measure<16>(mode - 4, f->b, z, out, m);
    else
        abort();
}
} // namespace trial

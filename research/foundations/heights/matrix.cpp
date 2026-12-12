#include "payload.hpp"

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
template <int T, bool Roll = false> Supply supply(const Source &f) {
    return Supply(direct::acquire<T>(f.first, f.second));
}
struct Frame {
    Supply a, b, c;
    explicit Frame(const Source &h) : a(supply<1>(h)), b(supply<8>(h)), c(supply<16>(h)) {}
};
extern "C" Frame *oracle_store(const Raw *z) {
    return new Frame(strips(*z));
}
extern "C" void oracle_release(Frame *f) {
    delete f;
}
template <int T, bool roll = false>
void measure(bool paid, const Supply &g, const Raw *z, Byte *out, Meter *m) {
    auto t0 = now();
    optional<Supply> data;
    if (paid)
        data.emplace(supply<T, roll>(strips(*z)));
    auto t1 = now();
    const auto &a = data ? *data : g;
    Resolve<false, true> h(a.n, out);
    h.place(a);
    auto t2 = now();
    auto w = resume::apply(h, (a.n + T - 1) / T);
    if (!w.fast)
        cerr << "general solver required\n";
    m->construction = t1 - t0;
    m->setup = t2 - t1;
    m->emit = now() - t2;
    m->description = a.bytes();
    m->delivery = h.a.size() * sizeof(Cell);
}
extern "C" void trial_block(int mode, const Frame *f, const Raw *z, Byte *out, Meter *m) {
    switch (mode) {
    case 1:
    case 2:
        return measure<1>(mode == 1, f->a, z, out, m);
    case 3:
    case 4:
        return measure<8>(mode == 3, f->b, z, out, m);
    case 5:
    case 6:
        return measure<16>(mode == 5, f->c, z, out, m);
    default:
        abort();
    }
}
} // namespace trial

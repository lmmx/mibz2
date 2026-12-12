#include "input.hpp"
#ifdef ORACLE_STUDY

namespace trial {
constexpr int K[] = {1, 4, 8, 16, 32, 64, 128, 256};
struct Frame {
    boundary::Data d;
    spans::Program p;
    vector<literal::Plan> a;
    explicit Frame(Raw z) : d(initial(z), z.n), p(move(boundary::Construction(d).z.p)) {
        auto bytes = p.emit();
        for (int k : K)
            a.emplace_back(p, bytes, k);
    }
};
size_t weight(const boundary::Data &d) {
    size_t n = d.letters.size();
    for (auto &x : d.layers)
        n += x.a.size() * sizeof(boundary::Cell) + x.t.size() * sizeof(boundary::Transfer);
    return n;
}
extern "C" Frame *oracle_store(const Raw *z) {
    return new Frame(*z);
}
extern "C" void oracle_release(Frame *x) {
    delete x;
}
extern "C" void trial_block(int mode, const Frame *f, const Raw *z, Byte *out, Meter *m) {
    auto t0 = now();
    optional<boundary::Data> d;
    optional<boundary::Construction> h;
    if (mode == 6)
        d.emplace(initial(*z), z->n);
    auto t1 = now();
    if (mode == 6 || mode == 7) {
        const auto &source = d ? *d : f->d;
        m->description = weight(source);
        h.emplace(source);
    }
    auto t2 = now();
    if (mode >= 6 && mode <= 8) {
        const auto &p = h ? h->z.p : f->p;
        m->delivery = p.bytes();
        p.write(out);
    } else if (mode >= 9 && mode <= 17) {
        auto &p = f->a[mode == 17 ? 3 : mode - 9];
        m->delivery = p.bytes();
        m->description = p.amount();
        p.emit(out, mode == 17);
    } else
        abort();
    m->construction = t1 - t0;
    m->setup = t2 - t1;
    m->emit = now() - t2;
}
} // namespace trial

#else

namespace trial {
template <int T> struct Store {
    tiles::Tape<T> h;
    literal::Plan p;
    explicit Store(Raw z) : h(move(tiles::Make<T>(initial(z), z.n).h)), p(h.compile()) {}
};
struct Frame {
    Store<8> small;
    Store<16> wide;
    explicit Frame(Raw z) : small(z), wide(z) {}
};
extern "C" Frame *oracle_store(const Raw *z) {
    return new Frame(*z);
}
extern "C" void oracle_release(Frame *x) {
    delete x;
}
template <int T> void measure(int mode, const Store<T> &f, const Raw *z, Byte *out, Meter *m) {
    auto t0 = now();
    optional<tiles::Make<T>> constructor;
    optional<literal::Plan> plan;
    if (mode == 1)
        constructor.emplace(initial(*z), z->n);
    auto t1 = now();
    if (mode <= 2) {
        auto &h = constructor ? constructor->h : f.h;
        m->description = h.weight();
        plan.emplace(h.compile());
    }
    auto t2 = now();
    auto &p = plan ? *plan : f.p;
    m->delivery = p.bytes();
    p.emit(out);
    m->construction = t1 - t0;
    m->setup = t2 - t1;
    m->emit = now() - t2;
}
extern "C" void trial_block(int mode, const Frame *f, const Raw *z, Byte *out, Meter *m) {
    if (mode >= 1 && mode <= 3)
        measure(mode, f->small, z, out, m);
    else if (mode >= 4 && mode <= 6)
        measure(mode - 3, f->wide, z, out, m);
    else
        abort();
}
} // namespace trial

#endif

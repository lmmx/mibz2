// Trusted fixture. Same marked order as III's levels.cpp, mode 0.
#include "levels.hpp"

using namespace levels;

int main(int argc, char** argv) {
    assert(argc == 2);
    Meter q;
    Encode env;
    Segments g;
    Weigh weights;
    Input in;
    const V<Pair> empty;
    each(argv[1], [&](u i, const Block& z, const Lap&, const Bytes&) {
        emit_runs(z.used, z.symbol, z.p, in);
        g.build(in);
        weights.build(in, g);
        assert(weights.valid);
        env.arrange(in, g, weights, empty, false);
        V<u> order;
        for (auto [x, k] : env.order) order.push_back(env.leaves[k]);
        q.run(env.p, order);
        assert(q.pos == weights.exact);
        std::cout << i << ' ' << q.pos << ' ' << q.refs.size() << '\n';
        for (const auto& r : q.refs) {
            const auto& v = q.state[r.id];
            assert(v.back + v.length <= r.start && r.start + v.length <= q.pos);
            std::cout << q.pos - r.start - v.length << ' ' << q.pos - v.back - v.length
                      << ' ' << v.length << ' ' << env.p[r.id].width << ' ' << r.layer << '\n';
        }
    });
    assert(std::cout.flush());
}

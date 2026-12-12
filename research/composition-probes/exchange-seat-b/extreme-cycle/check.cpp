#include "differences/demand.hpp"
#include "diagonal/test.hpp"

using namespace crossing;

struct Command { int lo, hi, shift; };
struct Program { vector<Command> commands; Bytes literals; };

Program make_program(const Column& c) {
    const auto plan = project(c, counts(c));
    assert(!plan.unfinished);
    crossing::Stats stats;
    Segments segments(c, plan, false, stats);
    Extremal trace(stats);
    assert(trace.run(segments));
    auto& items = trace.items;
    Program p{{}, Bytes(plan.output, 0xc7)};
    int pos = 0, head = stats.root;
    for (size_t i = 0; i < items.size(); ++i) {
        auto& item = items[head];
        item.offset = pos;
        pos += item.width;
        head = item.next;
        const auto& literal = items[head];
        std::fill_n(p.literals.begin() + pos, literal.height, literal.label);
        pos += literal.height;
    }
    assert(pos == plan.output && head == stats.root);
    for (size_t i = 0; i < items.size(); ++i) {
        const auto& item = items[head];
        if (item.width) {
            const int src = items.at(item.donor).offset + item.add;
            p.commands.push_back({item.offset, item.offset + item.width, src - item.offset});
        }
        head = item.next;
    }
    return p;
}

struct Work {
    long long whole = 0, extra = 0;
    int partials = 0, direct = 0, pair = 0, triple = 0;
};
struct Request {
    int cmd, lo, hi, seed_lo, seed_hi, stride, next, previous;
    bool whole;
};

// Commands come from the pinned gap constructor. First touches still demand a
// whole command. A cycle shortcut must cover each intermediate image of the
// entire periodic interior. The seed uses the ordinary dependency mechanism.
Work evaluate(const Program& p, int cycle_limit, const Bytes& expected) {
    const auto& q = p.commands;
    Bytes value = p.literals;
    vector<int> state(q.size(), 0), last(q.size(), -1);
    vector<Request> stack;
    Work w;
    auto enter = [&](int i, int lo, int hi) {
        const auto& cmd = q[i];
        const bool whole = state[i] == 0;
        if (whole) {
            lo = cmd.lo; hi = cmd.hi; state[i] = 1; w.whole += hi - lo;
        } else {
            ++w.partials; w.extra += hi - lo;
        }
        int stride = 0;
        if (cycle_limit >= 1 && std::abs(cmd.shift) < hi - lo) {
            stride = cmd.shift;
            ++w.direct;
        } else if (last[i] >= 0 && int(stack.size()) - last[i] <= cycle_limit) {
            int displacement = 0, interior_lo = lo, interior_hi = hi;
            for (int k = last[i]; k < int(stack.size()); ++k) {
                const auto& leg = q[stack[k].cmd];
                interior_lo = std::max(interior_lo, leg.lo - displacement);
                interior_hi = std::min(interior_hi, leg.hi - displacement);
                displacement += leg.shift;
            }
            const int need_lo = lo + std::max(0, -displacement);
            const int need_hi = hi - std::max(0, displacement);
            if (displacement && need_lo < need_hi &&
                interior_lo <= need_lo && need_hi <= interior_hi) {
                stride = displacement;
                if (int(stack.size()) - last[i] == 2) ++w.pair;
                else ++w.triple;
            }
        }
        const int seed_lo = stride > 0 ? hi - stride : lo;
        const int seed_hi = stride < 0 ? lo - stride : hi;
        assert(seed_lo < seed_hi);
        stack.push_back({i, lo, hi, seed_lo, seed_hi, stride, 0, last[i], whole});
        last[i] = int(stack.size()) - 1;
    };
    for (int root = 0; root < int(q.size()); ++root) {
        if (state[root]) continue;
        enter(root, q[root].lo, q[root].hi);
        while (!stack.empty()) {
            auto& f = stack.back();
            const int dx = q[f.cmd].shift;
            const int a = f.seed_lo + dx, b = f.seed_hi + dx;
            while (f.next < int(q.size()) && q[f.next].hi <= a) ++f.next;
            if (f.next < int(q.size()) && q[f.next].lo < b) {
                const int j = f.next++;
                if (state[j] != 2)
                    enter(j, std::max(a, q[j].lo), std::min(b, q[j].hi));
                continue;
            }
            std::memmove(value.data() + f.seed_lo, value.data() + a, b - a);
            if (f.stride > 0)
                for (int x = f.seed_lo - 1; x >= f.lo; --x) value[x] = value[x + f.stride];
            if (f.stride < 0)
                for (int x = f.seed_hi; x < f.hi; ++x) value[x] = value[x + f.stride];
            if (f.whole) state[f.cmd] = 2;
            last[f.cmd] = f.previous;
            stack.pop_back();
        }
    }
    assert(value == expected);
    return w;
}

void check_rotation(bool triple, int m, bool display) {
    const int s = triple ? 5*m + 3 : 2*m + 1;
    const int n = triple ? 15*m + 4 : 4*m + 4;
    const int mark = triple ? 10*m + 4 : s;
    Bytes last(s, 1);
    last.resize(n, 0);
    const auto c = from(last, mark);
    const Dense d(c);
    const auto text = d.scalar(mark);
    assert(c.runs.size() == 2 && d.period == n && text && int(text->size()) == n);
    const Program p = make_program(c);
    const vector<Command> want = triple ?
        vector<Command>{{0, 3*m-1, 3*m-1}, {3*m+1, 9*m+2, 6*m+1}, {9*m+3, n-1, -(9*m+3)}} :
        vector<Command>{{0, s-1, s+2}, {s, 2*s, -s}};
    assert(p.commands.size() == want.size());
    for (size_t i = 0; i < want.size(); ++i) {
        const auto& u = p.commands[i]; const auto& v = want[i];
        assert(u.lo == v.lo && u.hi == v.hi && u.shift == v.shift);
    }
    crossing::Stats stats; Requests req; Bytes pinned;
    assert(direct(c, pinned, stats, req) && pinned == *text);
    const Work one = evaluate(p, 1, *text), two = evaluate(p, 2, *text), three = evaluate(p, 3, *text);
    assert(!one.direct && one.extra == req.extra && one.partials == req.nested && one.whole == req.bytes);
    if (triple) {
        assert(one.extra == 9LL*m*m - 4*m + 1);
        assert(two.extra == one.extra && two.pair == 0);
        assert(three.extra == 15*m - 5 && three.triple == 2);
    } else {
        assert(one.extra == static_cast<long long>(s) * (s-1) / 2 && one.partials == s-1);
        assert(two.pair == (m >= 2) && two.extra == s && two.partials == 2);
    }
    if (display)
        std::cout << (triple ? 3 : 2) << ',' << m << ',' << n << ',' << req.bytes << ','
                  << one.extra << ',' << two.extra << ',' << three.extra << ','
                  << two.pair << ',' << three.triple << '\n';
}

int main() {
    int accepted = 0;
    synthetic([&](const Column& c) {
        const Dense d(c);
        if (d.period != c.n) return;
        auto text = d.scalar(c.primary);
        if (!text) return;
        ++accepted;
        const auto p = make_program(c);
        for (int limit : {1, 2, 3}) evaluate(p, limit, *text);
    });
    std::cout << "pinned synthetic primitive marked inputs with scalar output: " << accepted << '\n';
    std::cout << "commands,parameter,n,whole,extra_direct,extra_pair,extra_triple,pair_seeds_with_limit2,triple_seeds_with_limit3\n";
    for (bool triple : {false, true}) {
        for (int m = triple ? 3 : 1; m <= 100; ++m) check_rotation(triple, m, m == 4 || m == 32);
        for (int m : {256, 1024, 4096}) check_rotation(triple, m, true);
    }
}

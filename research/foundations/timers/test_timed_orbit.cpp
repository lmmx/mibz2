#include "timed_orbit.hpp"
using namespace timed;
mt19937_64 gen(9011);
long long total = 0, n = 0, links = 0, queries = 0, ordinary = 0, open_cases = 0,
          closed_cases = 0, segments = 0, pieces = 0;
timers::Stats totals;
int highest = 0;
void check(const Bytes &l, const Bits &ask, int k, int file = -1, int p = -1, int limit = 64) {
    measure::Column col(l);
    Index ix(col);
    Report z;
    Solve t(ix, ask, k, z, limit);
    auto &cost = z.batch;
    auto &e = z.roots;
    auto &v = z.timer;
    int r = 1;
    for (int i = 1; i < ix.n; i++)
        r += l[i] != l[i - 1];
    assert(v.runs <= r + z.active);
    assert(v.words == z.terminals && v.words == e.chosen);
    assert(v.bursts + v.extra == v.events + z.trivial);
    assert(v.depth + z.unasked == e.list);
    auto f = standard(l);
    ask.ones([&](int x) {
        auto &w = t.path(x);
        int i = x;
        for (int j = 0; j < int(w.word.size()); j++) {
            assert((!j || !ask.at(i)) && w.word[j] == l[i]);
            i = f[i];
            links++;
        }
        assert(!w.word.empty() && w.to == i && ask.at(i));
    });
    if (p >= 0) {
        int x = p;
        Bytes answer;
        while (int(answer.size()) < ix.n) {
            auto &w = t.path(x);
            answer.insert(answer.end(), w.word.begin(), w.word.end());
            x = w.to;
        }
        answer.resize(ix.n);
        reverse(answer.begin(), answer.end());
        assert(answer == oracle(l, p));
    }
    if (file >= 0) {
        cout << file << ',' << ix.n << ',' << r << ',' << k << ',' << cost.requests << ','
             << cost.ordinary << ',' << cost.open << ',' << cost.loop << ',' << e.contexts
             << ',' << e.periodic << ',' << e.chosen << ',' << e.roots << ',' << e.nodes << ','
             << e.leaves << ',' << z.drop << ',' << z.trivial << ',' << z.unasked << ','
             << z.fixed << ',' << z.active << ',' << v.depth << ',' << v.runs << ',' << v.pieces
             << ',' << v.bursts << ',' << v.switches << ',' << v.cut << ',' << v.extra << ','
             << v.peak << ',' << z.height << ',' << cost.segments << ',' << cost.pieces << ','
             << cost.digits << endl;
    }
    total++;
    queries += cost.requests;
    ordinary += cost.ordinary;
    open_cases += cost.open;
    closed_cases += cost.loop;
    segments += cost.segments;
    pieces += cost.pieces;
    n += ix.n;
    highest = max(highest, z.height);
    totals.add(v);
}
void random(const Bytes &l, int rate, int k) {
    Bits a(l.size());
    for (int i = 0; i < a.n; i++)
        if (int(gen() % 10000) < rate)
            a.set(i);
    check(l, a, k, -1, -1, 1 + (total * 173) % 64);
}
int main(int argc, char **argv) {
    if (argc >= 2) {
        int k = atoi(argv[1]), late = argc > 2 ? atoi(argv[2]) : 256;
        int from = argc > 3 ? atoi(argv[3]) : 0, to = argc > 4 ? atoi(argv[4]) : INT_MAX;
        Block b;
        cout << "id,n,r,k,Q,ordinary,open,closed,contexts,periodic,chosen,roots,nodes,leaves,"
                "drop,trivial,unasked,fixed,active,depth,runs,events,bursts,switches,tear,"
                "extra,peak,height,segments,pieces,digits"
             << endl;
        while (b.read(cin) && b.id <= to)
            if (b.id >= from) {
                Bits a(b.n);
                a.set(b.p);
                a.fill(max(0, b.n - late), b.n);
                check(b.last(), a, k, b.id, b.p);
            }
        return 0;
    }

    for (int d : {2, 3}) {
        for (int n = 1, r = d; n <= (d == 2 ? 6 : 4); n++, r *= d) {
            for (int i = 0; i < r; i++) {
                Bytes l(n);
                int j = i;
                for (auto &x : l)
                    x = j % d, j /= d;
                for (int mask = 0; mask < (1 << n); mask++)
                    for (int k = 1; k <= 3; k++) {
                        Bits a(n);
                        a.w[0] = mask;
                        check(l, a, k);
                    }
            }
        }
    }
    for (int i = 0; i < 1500; i++) {
        int n = i < 6 ? 12000 : 1 + gen() % 600;
        int b = 1 + gen() % 8;
        Bytes l(n);
        for (auto &x : l)
            x = i % 3 && gen() % 30 ? 0 : gen() % (1 << b);
        random(l, gen() % 10001, 1 + gen() % (32 / b));
    }
    for (int d : {1, 2, 3, 7, 19, 31}) {
        int n = 12000 / d * d;
        Bytes l(n);
        fill(l.begin(), l.begin() + n / d, 1);
        random(l, 10000, 32);
        for (int j = 0; j < 13; j++)
            l[gen() % l.size()] ^= 1;
        for (int k : {3, 16, 32})
            random(l, gen() % 10001, k);
    }
    for (int d : {33, 34, 56, 64, 65, 71, 83}) {
        int n = 1024 * d;
        Bytes l(n);
        fill_n(l.begin(), 1024, 1);
        random(l, 10000, 32);
        random(l, 47, 32);
        for (int i = 0; i < 19; i++)
            l[gen() % l.size()] ^= 1;
        random(l, 10000, 32);
        random(l, 47, 32);
    }
    assert(queries == ordinary + open_cases + closed_cases);
    cout << "tests " << total << " rows " << n << " visits " << links << " marks " << queries
         << " ordinary " << ordinary << " periodic " << open_cases << " closed " << closed_cases
         << " segments " << segments << " pieces " << pieces << " depth " << totals.depth
         << " runs " << totals.runs << " events " << totals.events << " switch "
         << totals.switches << " tear " << totals.cut << " height " << highest << " peak "
         << totals.peak << endl;
}

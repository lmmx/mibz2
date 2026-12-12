#include "data.hpp"
using LL = long long;
constexpr int A = 256;
struct Scan {
    int age[A], last[A], count[A];
    LL live[257]{}, hist[257]{}, jump[257]{}, cold[257]{}, both[257]{};
    struct Stats {
        LL slabs = 0, total = 0, recent = 0, fresh = 0, firsts = 0, top = 0, reach = 0, low = 0,
           prefix = 0, single = 0, shuffle = 0, mass = 0, span = 0;
    };
    map<int, Stats> tallies;
    void block(Block &b) {
        if (b.n <= 500000)
            return;
        int n = b.runs.size();
        int i = 0;
        iota(age, age + A, 0);
        for (int a = 0; a < A; a++)
            last[a] = -1;
        vector<int> ranks(n), sources(n);
        if (b.entropy[0] < 2)
            i = 1;
        for (auto v : b.entropy)
            if (v >= 2 && v != b.entropy.back())
                ranks.at(i++) = v - 1;
        assert(i == n);
        int open = 0;
        for (i = 0; i < n; i++) {
            int a = b.runs[i].a, d = ranks[i];
            int word = age[d];
            assert(b.alphabet[word] == a);
            int gap = last[a] < 0 ? 256 : min(256, i - last[a]);
            sources[i] = last[a];
            live[open]++;
            open += last[a] < 0;
            hist[d]++;
            jump[gap]++;
            cold[d] += gap > 64;
            both[d] += b.runs[i].w <= 16 && gap <= 64;
            last[a] = i;
            rotate(age, age + d, age + d + 1);
        }
        for (int g : {1,  2,  3,  4,  5,  6,   7,   8,   10,  12,  16,   24,  32,
                      40, 48, 50, 64, 96, 128, 192, 256, 384, 512, 1024, 2048}) {
            auto &s = tallies[g];
            for (int a = 0; a < n; a += g) {
                int z = min(n, a + g);
                s.slabs++;
                s.total += z - a;
                fill_n(count, A, 0);
                fill_n(last, A, -1);
                int size = 0, upper = 0, uncommon = 0, others = 0, out = 0, w = 0;
                for (int i = a; i < z; i++) {
                    int c = b.runs[i].a;
                    upper = max(upper, ranks[i]);
                    if (ranks[i] >= size)
                        size++;
                    assert((count[c] == 0) == (ranks[i] >= size - 1 && sources[i] < a));
                    bool thin = b.runs[i].w <= 16;
                    if (!count[c]++) {
                        if (sources[i] < a - 64)
                            uncommon++;
                    }
                    if (thin)
                        w += b.runs[i].w;
                    else
                        others++;
                    last[c] = i;
                    out += sources[i] < a;
                }
                assert(out == size);
                s.recent += uncommon == 0;
                s.fresh += out;
                s.firsts += uncommon;
                s.prefix += upper + 1 == size;
                s.span += upper + 1;
                s.top += upper < 16;
                s.low += upper < 32;
                s.reach += upper < 64;
                s.single += !others;
                s.mass += w;
                s.shuffle += out == z - a;
            }
        }
    }
    void print() {
        cout << "v,rank,jump,old,hot_thin,live\n";
        for (int i = 0; i <= A; i++)
            cout << i << ',' << hist[i] << ',' << jump[i] << ',' << cold[i] << ',' << both[i]
                 << ',' << live[i] << '\n';
        cerr << "length,slabs,total,recent,distinct,older,top,top32,top64,prefix,single,unique,"
                "mass,span\n";
        for (auto &[i, s] : tallies)
            cerr << i << ',' << s.slabs << ',' << s.total << ',' << s.recent << ',' << s.fresh
                 << ',' << s.firsts << ',' << s.top << ',' << s.low << ',' << s.reach << ','
                 << s.prefix << ',' << s.single << ',' << s.shuffle << ',' << s.mass << ','
                 << s.span << '\n';
    }
};
int main() {
    Block b;
    Scan s;
    ios::sync_with_stdio(false);
    while (b.read(cin))
        s.block(b);
    s.print();
}

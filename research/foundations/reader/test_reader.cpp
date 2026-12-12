#include "reader.hpp"
using namespace dualread;
int main(int argc, char **argv) {
    assert(argc == 4 || argc == 5);
    int sign = argc == 4 ? 0 : stoi(argv[4]);
    assert(sign >= -1 && sign <= 1);
    int asym = 0, lower = 0, total_ab = 0;
    Cases cases(argv[1]);
    ofstream orig(argv[2], ios::binary), alt(argv[3], ios::binary);
    uint64_t oa = 0, ob = 0;
    cout << "id,n,bytes,t,d,plan,missing,checked,mask,rankA,rankB,rangesA,rangesB,tailsA,"
            "tailsB,rawmin,outmin"
         << endl;
    Block b;
    while (b.read(cin)) {
        auto &ids = cases.row[b.id];
        if (ids.empty()) {
            auto raw = oracle(b.last(), b.p);
            Y v = finish(raw);
            Digest d;
            for (Byte a : v)
                d.add(a);
            assert(b.crc == ~d.crc);
            oa += d.value();
            ob += d.value();
            orig.write(reinterpret_cast<const char *>(v.data()), v.size());
            alt.write(reinterpret_cast<const char *>(v.data()), v.size());
            continue;
        }
        Instance z(b, ids);
        Pair pair(z.tr);
        int imbalance = pair.t >= 13 && pair.t % 2 ? sign * 13 : 0;
        int s = (pair.t + imbalance) / 2;
        bool adjust = imbalance == 0 && pair.t % 2;
        V plan;
        U missing = 0, selected = 0;
        for (int h = 0; h <= pair.t; h++) {
            V v;
            if (!pair.search(h, v)) {
                missing |= U(1) << h;
                continue;
            }
            if (h == s) {
                plan = v;
                selected = pair.good;
            }
            if (h < pair.t) {
                V extra = pair.adjust(v);
                if (h == s && adjust)
                    plan = extra;
            }
        }
        assert(!plan.empty());
        Loan data(z, plan);
        auto a = data.read(pair.base, orig, b.crc), c = data.read(pair.second, alt, b.crc);
        oa += a.value;
        ob += c.value;
        assert(a.ranges == 1 + jumps(plan, pair.base) &&
               c.ranges == 1 + jumps(plan, pair.second));
        assert(a.ranges - c.ranges == 3 * imbalance);
        assert(a.ranges + c.ranges == 2 + 3 * pair.t + int(adjust));
        total_ab += a.ranges + c.ranges;
        lower += min(a.ranges, c.ranges);
        asym += imbalance != 0;
        cout << b.id << ',' << b.n << ',' << data.data.size() << ',' << pair.t << ','
             << pair.p - 1 << ',' << pair.p << ',' << missing << ',' << pair.tested << ','
             << selected << ',' << 1 + jumps(z.byrow, pair.base) << ','
             << 1 + jumps(z.byrow, pair.second) << ',' << a.ranges << ',' << c.ranges << ','
             << a.mod8 << ',' << c.mod8 << ',' << data.short_raw << ',' << data.short_final
             << endl;
    }
    assert(b.id == 430 && orig && alt);
    assert(asym == (sign ? 115 : 0));
    int worst = lower + 39 * (asym / 2);
    assert(worst == (sign ? 6135 : 6212));
    cerr << "paired total " << total_ab << " worst " << worst << endl;
    cerr << "folds " << oa << " " << ob << endl;
    assert(oa == 9775254206421024466ULL && ob == 5170300617206174751ULL);
}

#include "reader.hpp"
using namespace dualread;
int main(int argc, char **argv) {
    assert(argc == 2);
    Cases cases(argv[1]);
    Block b;
    cout << "id\twidths\talternate\trow\n";
    auto put = [](const V &v) {
        char c = '\t';
        for (int i : v) {
            cout << c << i;
            c = ',';
        }
    };
    while (b.read(cin)) {
        const auto &ids = cases.row[b.id];
        if (ids.empty())
            continue;
        Instance z(b, ids);
        Pair pair(z.tr);
        Loan data(z, pair.base);
        V widths(pair.p);
        for (int i = 0; i < pair.p; i++)
            widths[i] = data.to[i] - data.from[i];
        cout << b.id;
        put(widths);
        put(pair.second);
        put(z.byrow);
        cout << endl;
    }
}

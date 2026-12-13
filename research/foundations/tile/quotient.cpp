#include "clock_small.hpp"
int main(int argc, char **argv) {
    if (argc < 2)
        return 1;
    cout << "block,table,used,width,words,eob,d0,d1,d2,d3,d4,d5,d6,d7,d8\n";
    visit(argv[1], cin, [&](const Header &h) {
        V a(h.t.size());
        for (int i = 0; i < h.size(); ++i)
            a[h.sel[i / 50]]++;
        for (int j = 0; j < int(a.size()); j++)
            if (!h.t[j].lut.empty())
                for (int e : {0, 1}) {
                    const auto &t = h.t[j];
                    Small d(t, e);
                    cout << h.index << ',' << j << ',' << a[j] << ',' << t.width << ','
                         << t.codes.size() << ',' << e;
                    for (int k = 0; k <= 8; k++)
                        cout << ',' << d.pre(k);
                    cout << '\n';
                }
    });
}

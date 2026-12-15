#include "phase.hpp"
using namespace phase;
int main(int argc, char **argv) {
    cout << "block book words digits bits D lengths\n";
    visit(argv[1], cin, [&](const Header &h) {
        V c(6), d(6), z(6);
        for (int i = 0; i < h.size(); i++) {
            int t = h.sel[i / 50];
            c[t]++;
            d[t] += h.symbol[i] < 2;
            z[t] += h.position[i + 1] - h.position[i];
        }
        for (int i = 0; i < 6; i++)
            if (c[i]) {
                auto &t = h.t[i];
                assert(t.complete());
                cout << h.index << " " << i << " " << c[i] << " " << d[i] << " " << z[i] << " ";
                int u = 1;
                for (int k = 1; k <= t.width; k++) {
                    u = u * 2 - count(t.lengths.begin(), t.lengths.end(), k);
                    cout << (k > 1 ? "," : "") << u;
                }
                cout << " ";
                for (int j = 0; j < int(t.lengths.size()); j++)
                    cout << (j ? "," : "") << t.lengths[j];
                cout << endl;
            }
    });
}

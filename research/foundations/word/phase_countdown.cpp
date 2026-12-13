#include "phase_countdown.hpp"
using namespace countdown_reader;
int main(int argc, char **argv) {
    if (argc < 2)
        return 1;
    vector<int> requested;
    for (int i = 2; i < argc; i++)
        requested.push_back(atoi(argv[i]));
    if (requested.empty())
        requested = {2, 5, 8, 12};
    vector<Metrics> m(requested.size());
    int total = 0;
    visit(argv[1], cin, [&](const Header &h, const Block &b) {
        for (size_t i = 0; i < m.size(); i++)
            Reader(h, b, requested[i], m[i]).run(true);
        total++;
    });
    for (size_t i = 0; i < m.size(); i++) {
        auto &y = m[i];
        cout << "steps " << requested[i] << " blocks " << total << " raw " << y.raw
             << " symbols " << y.words << " tables " << y.tables << " stretches " << y.frames
             << " tiles " << y.tiles << " candidates " << y.atoms << '\n';
        cout << "all " << y.full << " clips " << y.clip << " digits " << y.digits << " actions "
             << y.groups << " inherited " << y.inherited << " digit_mass " << y.exp
             << " moves_end " << y.moves << "\n";
        cout << "threshold_terms " << y.levels << " jumps " << y.sweeps << " distances "
             << y.delta << " long " << y.long_seen << " short_tiles " << y.balanced
             << " restarts " << y.restarted << "\n";
        cout << "widths";
        for (int j = 1; j <= 5; j++)
            cout << " " << y.types[j];
        cout << "\n";
    }
}

#include "checks.hpp"

using namespace valley;
int main() {
    ios::sync_with_stdio(false);
    Block b;
    cout << "block,n,r,states,strict,arcs,simultaneous,internal,meetings,unsplit,partial,roots,"
            "cyclic,two,late,rotated,maximum,negative,shifts,moved";
    for (int t = 0; t <= 20; t++)
        cout << ",v" << t;
    cout << '\n';
    while (b.read(cin)) {
        auto [o, p] = grid::Chart::initial(b);
        Witness x(o, p);
        x.strict = true;
        zeros::Sweep s(o, x);
        x.audit(s);
        auto a = s.report;
        long long shift = 0, moved = 0;
        for (auto z : s.best)
            if (z.mark >= 0) {
                shift += z.height;
                moved += z.height > 1;
            }
        assert(a.partial <= a.terminal &&
               a.terminal * 2 + a.next == s.profile.updates + a.partial);
        assert(s.levels.size() <= 21);
        cout << b.id << ',' << b.n << ',' << s.r << ',' << s.stat.vertices << ','
             << s.profile.updates << ',' << a.comparisons << ',' << a.simultaneous << ','
             << a.next << ',' << a.terminal << ',' << a.unsplit << ',' << a.partial << ','
             << a.roots << ',' << a.borrowed << ',' << a.two << ',' << a.latePartial << ','
             << a.turnSplit << ',' << a.maximum << ',' << s.profile.negative << ',' << shift
             << ',' << moved;
        for (int t = 0; t <= 20; t++)
            cout << ',' << (t < int(s.levels.size()) ? s.levels[t] : 0);
        cout << '\n';
    }
}

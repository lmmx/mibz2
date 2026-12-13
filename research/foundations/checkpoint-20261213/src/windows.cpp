#include "windows.hpp"
using namespace windows;
int main(int argc, char **argv) {
    int t = argc > 1 ? atoi(argv[1]) : 16;
    cout << "block,t,g,n,m,slots,pages,epochs,arcs,pieces,live,lead,best,mode,uniform,lazy,"
            "mixed,literal,bends,extravisits,extraslots,free,peak,over\n";
    ios::sync_with_stdio(false);
    Block b;
    while (b.read(cin))
        if (b.n > 500000) {
            Deck d(b, t);
            d.enter(b);
            Clock<Wide> c(d);
            c.run();
            Inventory u(c);
            for (int g = 4; g <= Deck::P; g *= 2) {
                PulseMap a(u, g);
                cout << b.id << ',' << t << ',' << g << ',' << d.n << ',' << d.m << ','
                     << u.slots << ',' << d.page.size() << ',' << d.epoch.size() << ','
                     << u.a.size() << ',' << a.charges << ',' << a.live << ',' << a.lead << ','
                     << a.best << ',' << a.modes << ',' << a.skips << ',' << a.pure << ','
                     << a.mixed << ',' << a.literal << ',' << a.bend << ',' << a.extra << ','
                     << a.extraBlocks << ',' << a.wait << ',' << a.vmax << ',' << a.over
                     << '\n';
            }
        }
}

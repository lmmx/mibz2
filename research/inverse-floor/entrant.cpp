#include "entrantcheck.hpp"
using namespace entrant;
struct Pin{
    Encode env;Segments g;Weigh w;Input in;Truth t;Laboratory a;
    void run(u i,const Block&z){
        emit_runs(z.used,z.symbol,z.p,in);
        g.build(in);w.build(in,g);assert(w.valid);
        env.arrange(in,g,w,{},false);t.load(env.p);
        assert(t.meter.pos==w.exact);
        for(u s:{1,4,16,64,256,1024,4096}){
            t.split(env.p,s);
            for(u k:{2,4,8,16,32,64}){
                auto b=a.trial(env.p,t,k);
                std::cout<<i;
                for(u v:{s,k,z.n,w.exact,t.singles,u(t.cuts.size()),b.rounds,b.actions,b.lost,b.wait,
                    b.probes,b.tail,b.lanewait,b.peak,b.peakpath,b.locks,b.duration,b.open,b.scope,
                    b.live,b.span,b.first,b.copies,b.foreign,b.longcopy,b.elsewhere,b.across,b.extra,
                    b.zero,b.maxwait,b.maxdef,b.maxcalls})std::cout<<'\t'<<v;
                std::cout<<'\n';
            }
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    Exercises e;e.run();Pin p;
    std::cout<<"block\tstride\tslots\traw\tn\tsingle\tcuts\trounds\tactions\tlost\twait\tprobes\ttail\tlanewait\tpeak\tpeakpath\tlocks\tfull\topen\tscope\tlive\tspan\tfirst\tcopies\tforeign\tlongcopy\telsewhere\tacross\textra\tzero\tmaxwait\tmaxdef\tmaxcalls\n";
    each(argv[1],[&](u i,const Block&z,const Lap&,const Bytes&){p.run(i,z);});
}

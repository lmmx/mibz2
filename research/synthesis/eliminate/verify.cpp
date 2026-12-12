#include "predict.hpp"
#include <sstream>
#include <random>
using namespace eliminate;
namespace {
int tests=0,problems=0;
std::string examine(const Column&c,int block,bool tiny){
    diag::Dense d(c);
    GraphInput a;a.load(c);Graph g(a);
    auto df=g.dfs(),sm=g.sizes(),lg=sm;
    std::reverse(sm.begin(),sm.end());
    VI natural=g.raw();
    if(tiny){
        std::mt19937 r(c.n*65437+c.primary);
        std::shuffle(natural.begin(),natural.end(),r);
    }
    std::ostringstream text;
    auto trial=[&](char mode,const VI&order,const VI*cuts){
        State<Proof>h(a,g,cuts);
        h.run(order);
        auto &z=h.z;
        Projection graph(a,g,h.forced);
        Prediction p(graph,g,order);
        p.gap();p.row();
        if(g.r+p.hits!=z.splices||g.r+p.both!=z.ties||z.self!=p.extra){
            std::cerr<<"error block "<<block<<' '<<c.n<<' '<<mode<<' '<<c.primary
               <<" join "<<z.splices<<" expected "<<g.r+p.hits
               <<" ties "<<z.ties<<" expected "<<g.r+p.both
               <<" new "<<z.self<<" expected "<<p.extra<<'\n';
            if(c.n<32)for(auto v:c.runs)std::cerr<<v.symbol<<'x'<<v.len<<' ';
            std::cerr<<'\n';
        }
        p.check(z);
        int period=0;auto b=h.store.emit(h.start,c.n,period);
        assert(period==d.period);
        int x=c.primary;
        for(auto y:b){assert(y==d.f[x]);x=d.psi[x];}
        if(tiny){tests++;return;}
        text<<block<<','<<mode<<','<<g.r<<','<<z.visits<<','<<z.words<<','<<z.splices<<','<<z.ties<<','<<z.openings<<','
            <<p.contacts<<','<<p.extra<<','<<p.chains<<','<<p.rings<<','<<p.both<<','<<p.hits<<','<<p.split<<','<<p.cyclic<<','<<period<<'\n';
    };
    trial('H',lg,nullptr);
    trial('S',sm,nullptr);
    trial('L',natural,nullptr);
    trial('F',lg,&df);
    if(tiny)problems++;
    return text.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    diag::synthetic([&](const Column&c){examine(c,-1,true);});
    std::cerr<<"tiny "<<problems<<' '<<tests<<'\n';
    std::cout<<"i,k,r,live,words,join,tie,opens,contact,extra,chains,rings,both,hits,split,cyclic,period\n";
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> rows(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        rows[i]=examine(diag::read(diag::stem(argv[1],i)),i,false);
        if(i%40==0)std::cerr<<i<<'\n';
    }
    for(auto&s:rows)std::cout<<s;
}

#include "algebra.hpp"
#include "../tally/inventory.hpp"
using namespace paid;
using std::cout;
int main(int argc,char** argv){
    if(argc<2)return 1;
    cout<<"block,equal,strict,n,r,switches,all,live,cells,change,hits,fixed,lookups,comparisons,forks";
    for(auto q:{"number","delta","reserve","overlap","seam"})
        for(auto h:{"_constant","_actual","_upper","_terms","_vars","_degree"})cout<<","<<q<<h;
    cout<<"\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        auto c=diag::read(stem(argv[1],i));
        auto ctrl=diag::project(c,counts(c));
        tally::Inv data(c,1);
        tally::Reader<tally::Inv> d(data,false);
        for(bool same:{false,true})for(bool strict:{false,true}){
            Bytes t;Source x(c,same,strict,t);
            Results r;
            r.compute(x,t,[&](int a,int b,const Poly& v){
                int diff=d.power(a,4,x.c[b+1],true).l-d.power(a,4,x.c[b],true).l;
                assert(v.eval(t)==diff);
            });
            auto& y=r.pay;
            if(c.n>=4)assert(y.delta.eval(t)+c.n==ctrl.output&&r.hits==ctrl.stats.hits&&!y.overlap.eval(t)&&!y.seam.eval(t));
            cout<<i<<","<<same<<","<<strict<<","<<c.n<<","<<c.runs.size()<<","<<r.vars<<","<<r.all.size()<<","<<r.live<<","<<r.cells<<","<<r.change<<","<<r.hits<<","<<r.fixed<<","<<x.read.look<<","<<x.read.rows<<","<<x.read.forks;
            for(const auto p:{&y.number,&y.delta,&y.reserve,&y.overlap,&y.seam})cout<<","<<p->v<<","<<p->eval(t)<<","<<p->envelope()<<","<<p->e.size()<<","<<p->vars().size()<<","<<p->degree();
            cout<<"\n";
        }
    }
}

#include "descend.hpp"
using namespace towers;
int trials=0,co=0,bad=0;
void attempt(const Atlas&g,int id=-1){
    Chart o(g);
    int count=-1;
    for(int q:{-1,0,1,5})for(int f:{0,1}){
        if(id<0&&q!=0&&q!=-1)continue;
        if(id>=0&&f&&q!=-1)continue;
        Descend d(g,q,f);
        d.check(g,o);
        if(!d.good){++bad;continue;}
        ++trials;co+=d.steps();
        if(id<0)continue;
        if(q<0&&!f)count=d.steps();
        else if(q==5)assert(count<=2*d.steps());
        std::cout<<id<<','<<g.n<<','<<q<<','<<f<<','<<g.ports<<','<<g.thick.size()<<','<<d.bands.size()<<','<<d.steps()<<','<<d.work[0]<<','<<d.work[1]<<','<<d.proposals[0]<<','<<d.proposals[1]<<','<<d.cuts<<','<<d.hits<<','<<d.peak<<','<<d.probes<<','<<d.cross<<','<<d.maxlen<<'\n';
    }
}
#include "cases.hpp"
int main(int argc,char**argv){
    synthetic();std::cerr<<"failed area "<<bad<<"\n";
    if(argc<2)return 0;
    std::cout<<"block,n,shift,tie,m,wires,bands,selected,u,v,offers_u,offers_v,splits,lookup,peak,scan,interior,maxlen\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);Sizes b;Layout l(t,4096,b);
        attempt(l.g,i);
    }
}

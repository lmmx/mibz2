#include "demand.hpp"
#include "../obstruction/chain.hpp"
using namespace bank;
void stats(const Column& c,int i,int limit){
    Shape s(c,limit);if(!s.recover())throw std::runtime_error("cycle");
    int nonempty=0,routed=0;
    for(int j=0;j<int(s.b.size());j++)if(s.path[j].size()){
        ++nonempty;routed+=s.b[j].w;
    }
    for(int mode:{0,1}){
        auto w=mode?s.bytes():s.path;Greedy a(w);
        auto flat=a.bank.linear();
        assert(a.bank.check(w)&&flat.check(w));
        int repeats=0,wrapped=0,repcost=0,wrapcost=0,maxmult=0,extra=0;
        vector<int> mult(s.h.size());
        if(!mode){
            for(auto& v:a.bank.tape)for(auto j:v)++mult[j];
            for(int j:mult){assert(j>0);maxmult=std::max(maxmult,j);extra+=j>1;}
        }
        for(int j=0;j<int(w.size());j++){
            auto z=a.bank.map[j];if(!z.len)continue;
            int d=a.bank.tape[z.id].size();
            if(z.len>d){++repeats;repcost+=s.b[j].w;}
            if(z.len+z.p>d){++wrapped;wrapcost+=s.b[j].w;}
        }
        auto x=a.stats;
        std::cout<<i<<','<<s.n<<','<<limit<<','<<mode<<','<<s.m<<','<<s.h.size()<<','<<routed<<','<<nonempty<<','<<s.b.size()<<','<<x.letters<<','<<x.nodes<<','<<x.lookup<<','<<x.fail<<','<<x.retained<<','<<x.volume<<','<<x.cycles<<','<<x.zero<<','<<x.self<<','<<a.bank.size()<<','<<flat.size()<<','<<wrapped<<','<<wrapcost<<','<<repeats<<','<<repcost<<','<<extra<<','<<maxmult<<'\n';
    }
}
int main(int argc,char** argv){
    std::cout<<"block,n,limit,byte,m,wires,routed,bands,total,letters,trie,lookup,fail,retained,volume,cycles,zero,self,minimum,flat,wraps,wrapslots,repeat,repslots,cloned,peak\n";
    if(argc<2){
        auto x=forced::Chain(73,730,1230);
        stats(from(x.l,0),-1,16);
        Bytes l(899999,0);l[0]=1;stats(from(l,0),-2,16);return 0;
    }
    for(int i=0;i<(argc>=3?std::stoi(argv[2]):431);i++){
        auto c=read(stem(argv[1],i));
        for(auto limit:{1,4,16,64})stats(c,i,limit);
        std::cout.flush();
    }
}

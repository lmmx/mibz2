#include "interval.hpp"
// Identical model of thick wires and thin queues to ../diagonal/queue.cpp
#include "tally-store.hpp"
using std::cout;
struct Split {
    Store &s;
    int n,p;
    const Cuts& c;
    tally::Range rank(int a,int pos,bool){
        int k=s.rank(a,pos);
        return {k,k};
    }
};
int main(int argc,char** argv){
    if(argc!=2)return 1;
    cout<<"block,thick,thin,reads,byL,byF,byQ,valid,groups,links,bytes,edits\n";
    for(int i=0;i<431;i++){
        auto k=stem(argv[1],i);
        auto col=diag::read(k);
        auto z=diag::project(col,counts(col));
        Store s(col);
        Split f{s,col.n,col.primary,s.c};
        tally::Reader<Split> d(f,false);
        auto v=d.solve();
        assert(!v.fault&&v.delta==z.output&&v.edits==z.stats.edits);
        int thin=0;
        for(auto& t:s.qs)thin+=t.size();
        auto& b=d.b;
        cout<<i<<","<<s.a.size()<<","<<thin<<","<<s.nr<<","<<s.lp<<","<<s.fp<<","<<s.qp<<","<<b.valid<<","<<b.chunks<<","<<b.links<<","<<v.delta<<","<<v.edits<<"\n";
    }
}

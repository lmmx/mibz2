#include "inventory.hpp"
#include <random>
using namespace tally;
using std::cout;
Price tests=0,full=0,overlap=0,failed=0,done=0,maximum=0,opened=0;
void test(const Column& c){
    ++tests;
    auto d=diag::Dense(c);if(d.period!=c.n)return;
    ++full;
    vector<diag::Patch> p;
    auto z=d.scalar(c.primary,&p);
    auto ref=diag::project(c,counts(c));
    failed+=!z;overlap+=ref.stats.competing>0;
    for(int w:{1,6,256})for(bool lazy:{false,true}){
        Inv e(c,w);tally::Reader<Inv> t(e,lazy);
        auto v=t.solve();++done;
        assert(bool(v.fault)==!z&&v.fault<=1);
        assert(int(p.size())==v.edits);
        if(z)assert(v.delta==Price(z->size()));
        maximum=max(maximum,t.b.passes);
        opened+=e.b.opened;
    }
}
int main(){
    diag::synthetic(test);
    std::mt19937 rng(20261212);
    for(int i=0;i<2500;i++){
        Bytes s;
        int h=2+rng()%6;
        while(int(s.size())<70)s.insert(s.end(),1+rng()%15,Byte((rng()%h)*255/(h-1)));
        test(diag::encode(s));
    }
    cout<<"cases "<<tests<<" full "<<full<<" overlaps "<<overlap<<" invalid "<<failed<<" checks "<<done<<" longest "<<maximum<<" openings "<<opened<<"\n";
}

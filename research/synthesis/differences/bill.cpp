// Diagnostic from runs. Keep phases separately attributable. No change
// to active algorithm, reserve output once to avoid paying a driver clear.
#include "demand.hpp"
#include "../diagonal/test.hpp"
#include <valgrind/callgrind.h>
using namespace crossing;
using Meter=crossing::Stats;
#define PHASE __attribute__((noinline,noclone))
PHASE Plan substitute(const Column& c){
    return project(c,counts(c));
}
PHASE Segments wires(const Column& c,const Plan& p,Meter& s) {
    return Segments(c,p,false,s);
}
PHASE vector<Item> contract(Segments& g,Meter& s) {
    Extremal tr(s);
    if(!tr.run(g))std::abort();
    return std::move(tr.items);
}
PHASE bool complete(vector<Item>& x,Meter& s,Bytes& y,int n,int u,Requests& r) {
    return demand<true>(x,s.root,n,u,y,r);
}
PHASE void kernel(const Column& c,Bytes& y,Meter& s,Requests& r) {
    auto p=substitute(c);
    if(p.unfinished)std::abort();
    vector<Item> x;
    {
        auto g=wires(c,p,s);
        x=contract(g,s);
    }
    if(!complete(x,s,y,c.n,p.output,r))std::abort();
}
int main(int argc,char** argv) {
    if(argc!=2)return 1;
    Bytes y(1300000);
    long long n=0,decoded=0,runs=0,commands=0,joins=0,k=0;
    for(int i=0;i<431;i++){
        auto b=stem(argv[1],i);
        auto c=read(b);
        if(c.n<800000)continue;
        auto ref=file(b+".block");
        Meter s;
        Requests q;
        CALLGRIND_TOGGLE_COLLECT;
        kernel(c,y,s,q);
        CALLGRIND_TOGGLE_COLLECT;
        if(y.size()+4!=ref.size() || !std::equal(y.begin(),y.end(),ref.begin()+4) || crc(y)!=c.crc)return 2;
        n+=c.n;decoded+=y.size();runs+=c.runs.size();joins+=s.steps;
        commands+=q.main+q.nested;++k;
    }
    std::cout<<"blocks "<<k<<" encoded "<<n<<" decoded "<<decoded<<" runs "<<runs<<" joins "<<joins<<" requests "<<commands<<'\n';
}

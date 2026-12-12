#include "reduce.hpp"
#include <valgrind/callgrind.h>
#include <iostream>
using namespace cuts;
#define PHASE __attribute__((noinline,noclone))
PHASE Plan edits(const Column& c){return project(c,counts(c));}
PHASE void init(State& a, const Column& c,const Plan& p){a.first(c,p.edits);}
PHASE void shrink(State& a,State& b,Work& h,int steps) {
    for(int i=0;i<steps;++i) {
        Counters t;
        int status=h.apply(a,b,t);
        if(status<=0) std::abort();
        std::swap(a,b);
    }
}
PHASE bool emit(const State& a,Bytes& x){return a.render(x);}
int main(int argc,char**argv){
    if(argc!=3)return 2;
    int steps=std::atoi(argv[2]);
    int blocks=0;unsigned h=0;long n=0;
    State a,b;Work w;Bytes x;
    for(int i=0;i<431;++i){
        auto path=stem(argv[1],i);
        auto c=read(path);
        if(c.n<450000)continue;
        auto ref=file(path+".block");
        CALLGRIND_TOGGLE_COLLECT;
        auto p=edits(c);
        init(a,c,p);
        shrink(a,b,w,steps);
        bool ok=emit(a,x);
        CALLGRIND_TOGGLE_COLLECT;
        if(!ok || x.size()+4!=ref.size() || !std::equal(x.begin(),x.end(),ref.begin()+4)
            || crc(x)!=c.crc) return 3;
        ++blocks;n+=x.size();h=h*31+crc(x);
    }
    std::cout<<blocks<<' '<<n<<' '<<h<<'\n';
    return blocks==233&&n==209691304?0:1;
}

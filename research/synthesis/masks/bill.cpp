#include "terminal.hpp"
#include <valgrind/callgrind.h>
using namespace masks;
#define PHASE __attribute__((noinline,noclone))
PHASE diag::Plan edits(const Column& c){return project(c,counts(c));}
PHASE groups::Plan groups_for(const Column& c,int price,const diag::Plan& d){
    groups::Plan p;p.load(c,price);
    if(!d.edits.empty())p=exclude(p,d.edits);
    return p;
}
PHASE Graph make(groups::Plan& p){
    groups::Contacts a(p);a.form();Graph g;g.from(a);return g;
}
PHASE void outside(const Column& c,const groups::Plan& p,const Graph& g,const diag::Plan& d,Outside& o){
    o.prepare(c,p,g,d.edits);
}
PHASE void solve_tree(Graph& g,Solve& s){if(!s.form(std::move(g)))std::abort();}
PHASE Bytes emit(Outside& o,const Solve& s,int n){
    auto z=o.generate(s,n);if(!z)std::abort();return std::move(*z);
}
int main(int argc,char**argv){
    if(argc<3)return 2;
    int blocks=0,price=std::atoi(argv[2]);uint32_t h=0;
    long long n=0,q=0,r=0,held=0,peak=0;
    for(int i=0;i<431;i++){
        auto path=stem(argv[1],i);auto c=read(path);
        auto ref=file(path+".block");if(ref.size()<500000)continue;
        CALLGRIND_TOGGLE_COLLECT;
        auto d=edits(c);auto p=groups_for(c,price,d);auto g=make(p);
        Outside o;outside(c,p,g,d,o);
        Solve s;solve_tree(g,s);auto y=emit(o,s,d.output);
        CALLGRIND_TOGGLE_COLLECT;
        auto mem=0ll;
        for(auto& a:s.frames)mem+=sizeof(Leg)*(a.enter.capacity()+a.leave.capacity());
        mem+=sizeof(Letter)*(o.move.capacity()+o.exit.capacity());
        mem+=sizeof(Label)*s.w.names.capacity()+sizeof(Level)*s.w.levels.capacity();
        held+=mem;peak=std::max(peak,mem);
        if(y.size()+4!=ref.size()||!std::equal(y.begin(),y.end(),ref.begin()+4)||crc(y)!=c.crc)return 3;
        q+=s.joins;r+=s.refs;n+=y.size();h=h*31+crc(y);++blocks;
    }
    std::cout<<blocks<<' '<<n<<' '<<q<<' '<<r<<' '<<held<<' '<<peak<<' '<<h<<'\n';
    return blocks==233&&n==209691304?0:1;
}

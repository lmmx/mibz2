#include "check.hpp"
#include <valgrind/callgrind.h>
using namespace levels;
#define PHASE __attribute__((noinline,noclone))
PHASE void compile_tape(Program& p,const Tape& t){p.compile(t);}
PHASE void build(Links& v){if(!v.run())std::abort();}
PHASE Bytes deliver(const Links& v){
    Final z(v);auto a=z.emit();
    if(!a)std::abort();
    return std::move(*a);
}
int main(int argc,char**argv){
    if(argc<4)return 2;
    int blocks=0,cut=std::atoi(argv[2]),bits=std::atoi(argv[3]);uint32_t h=0;
    long long n=0,q=0,r=0,held=0,lost=0,peak=0;
    for(int i=0;i<431;i++){
        auto path=stem(argv[1],i);auto t=Tape::load(path);
        auto ref=file(path+".block");if(ref.size()<500000)continue;
        CALLGRIND_TOGGLE_COLLECT;
        Program p(bits,cut);compile_tape(p,t);
        Links v(p);build(v);
        CALLGRIND_TOGGLE_COLLECT;
        auto sum=0ll;
        for(auto& x:p.ops)sum+=sizeof(levels::Event)*x.capacity();
        for(auto& x:p.queue)sum+=sizeof(int)*x.capacity();
        for(auto& x:v.a)sum+=sizeof(Edge)*x.capacity();
        sum+=sizeof(suffix::Rule)*v.book.rules.capacity()+sizeof(Program)+sizeof(Links);
        peak=std::max(peak,sum);held+=sum;
        CALLGRIND_TOGGLE_COLLECT;
        auto y=deliver(v);
        CALLGRIND_TOGGLE_COLLECT;
        if(y.size()+4!=ref.size()||!std::equal(y.begin(),y.end(),ref.begin()+4)||crc(y)!=t.crc)return 3;
        n+=y.size();q+=v.b.step;r+=p.operations;h=h*31+crc(y);++blocks;
        lost+=v.book.rules.size()-257;
    }
    std::cout<<blocks<<' '<<n<<' '<<r<<' '<<q<<' '<<lost<<' '<<held<<' '<<peak<<' '<<h<<'\n';
    return blocks==233&&n==209691304?0:1;
}

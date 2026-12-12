#include "verify.hpp"
#include <valgrind/callgrind.h>
using namespace chords;
#define PHASE __attribute__((noinline,noclone))
PHASE void acquire(Net& g,const Column& x){g.load(x);}
PHASE void choose(Choice& p,int how){if(!p.run(how))std::abort();}
PHASE void project(Tree& t){t.run();}
PHASE void rotate(Resolve& z){if(!z.run())std::abort();}
PHASE Bytes deliver(const Net& g,const Words& w,int n){
    auto x=parse(final_word(g,w,n));
    if(!x)std::abort();
    return std::move(*x);
}
int main(int argc,char**argv){
    if(argc!=4)return 2;
    int how=std::atoi(argv[2]),cap=std::atoi(argv[3]);
    unsigned sum=0;int n=0,k=0;
    long long held=0,largest=0;
    for(int i=0;i<431&&k<cap;i++){
        auto p=stem(argv[1],i);auto c=read(p);
        if(c.n<65536)continue;
        auto ref=file(p+".block");
        CALLGRIND_TOGGLE_COLLECT;
        Net g;Words w;acquire(g,c);
        while(g.n>1){
            Choice p(g);choose(p,how);
            Tree t(p,w);project(t);
            Resolve z(t);rotate(z);
            g=std::move(z.out);
        }
        auto x=deliver(g,w,c.n);
        CALLGRIND_TOGGLE_COLLECT;
        auto bytes=1ll*w.names.capacity()*sizeof(Label)+1ll*w.levels.capacity()*sizeof(Level);
        largest=std::max(largest,(long long)bytes);held+=bytes;
        if(x.size()+4!=ref.size()||!std::equal(x.begin(),x.end(),ref.begin()+4)||crc(x)!=c.crc)return 3;
        ++k;n+=x.size();sum=31*sum+crc(x);
    }
    std::cout<<how<<' '<<k<<' '<<n<<' '<<held<<' '<<largest<<' '<<sum<<'\n';
    return k==cap?0:1;
}

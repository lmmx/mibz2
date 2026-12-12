#include "place.hpp"
#include <valgrind/callgrind.h>
using namespace address;
__attribute__((noinline)) void initial(Input& x){
    x.solve();
}
__attribute__((noinline)) uint64_t evaluate(Writer<false,false>& x){
    if(!x.run())throw runtime_error("invalid");
    uint64_t f=0;
    if(!x.out.empty())f=x.out[x.p.raw%x.out.size()];
    return f;
}
int main(int argc,char**argv){
    if(argc<3)return 2;
    string dir=argv[1];int t=stoi(argv[2]);
    uint64_t f=0;long long out=0,cap=0,maxcap=0;
    int blocks=0;
    for(int i=0;i<431;i++){
        auto path=diag::stem(dir,i);auto c=diag::read(path);
        if(c.n<10000)continue;
        CALLGRIND_TOGGLE_COLLECT;
        Input u(c,t);
        initial(u);
        Writer<false,false> x(u);
        f=f*257+evaluate(x);
        CALLGRIND_TOGGLE_COLLECT;
        auto y=diag::file(path+".block");
        if(y.size()!=x.out.size()+4||memcmp(y.data()+4,x.out.data(),x.out.size())||diag::crc(x.out)!=c.crc)throw runtime_error(path);
        out+=x.out.size();blocks++;
        long long len=x.addr.capacity()*sizeof(int)+x.in.capacity()*sizeof(int)+x.q.capacity()*sizeof(int)+x.request.capacity()*sizeof(Call)+x.step.capacity()*sizeof(Edge)+x.pending.capacity()*sizeof(Copy);
        cap+=len;maxcap=max(maxcap,len);
    }
    cout<<t<<' '<<blocks<<' '<<out<<' '<<cap<<' '<<maxcap<<' '<<f<<'\n';
}

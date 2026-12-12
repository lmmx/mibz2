#include "loose.hpp"
#include <valgrind/callgrind.h>
using namespace sew;
#define PHASE __attribute__((noinline,noclone))
PHASE Cuts histogram(const Raw& r,const Bytes& a){return Scan<false>::acquire(r,a);}
PHASE Loose acquire(const Raw& r,const Bytes& a,int p,Cuts c){
    Loose s(p,c,false);if(!s.run(r,a))std::abort();return s;
}
PHASE Bytes emit(Loose& s){
    auto out=s.emit();
    if(!out)std::abort();
    return std::move(*out);
}
template<class T> void read_vec(std::istream& in,vector<T>& v){
    uint32_t n;in.read((char*)&n,sizeof(n));v.resize(n);
    if(n)in.read((char*)v.data(),n*sizeof(T));
}
int main(int argc,char** argv){
    if(argc!=2)return 2;
    std::ifstream f(argv[1],std::ios::binary);
    int k=0;
    long long n=0,r=0,m=0,q=0;
    uint32_t h=0;
    for(;;){
        Raw v;Bytes a;int p;
        if(!f.read((char*)&p,4))break;
        f.read((char*)&v.n,4);read_vec(f,a);read_vec(f,v.rank);read_vec(f,v.width);
        if(!f)return 1;
        CALLGRIND_TOGGLE_COLLECT;
        Cuts c=histogram(v,a);
        auto s=acquire(v,a,p,c);
        auto y=emit(s);
        CALLGRIND_TOGGLE_COLLECT;
        n+=y.size();m+=s.hubs.size();r+=s.b.steps;q+=s.b.peak;h=h*31+crc(y);++k;
    }
    std::cout<<k<<' '<<n<<' '<<m<<' '<<r<<' '<<q<<' '<<h<<'\n';
    return k==233&&n==209691304?0:1;
}

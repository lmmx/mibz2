#include "pages.hpp"
#include <valgrind/callgrind.h>
#include <chrono>
using namespace pages;
using Clock=std::chrono::steady_clock;

struct Payload{Tape t;Raw a;};
using Corpus=vector<Payload>;
template<class T> void transfer(std::ostream&o,const vector<T>&v){
    U n=v.size();o.write((const char*)&n,sizeof n);
    if(n)o.write((const char*)v.data(),n*sizeof(T));
}
template<class T> void read(std::istream&in,vector<T>&v){
    U n=0;in.read((char*)&n,sizeof n);v.resize(n);
    if(n)in.read((char*)v.data(),n*sizeof(T));
}

template<U P,bool old=false>
__attribute__((noinline,noclone)) long long run(const Corpus&c,int index){
    Scan<P,old> a;
    long long code=0,words=0;
    auto start=Clock::now();
    CALLGRIND_TOGGLE_COLLECT;
    for(auto&b:c){
        a.template run<false>(b.t,b.a);
        code+=a.mark+a.shelf.size()+a.nodes.size()+a.m;
        words+=a.at(a.mark);
    }
    CALLGRIND_TOGGLE_COLLECT;
    auto end=Clock::now();
    std::cout<<index<<","<<P<<","<<old<<","<<code<<","<<words<<","<<
        std::chrono::duration_cast<std::chrono::microseconds>(end-start).count()<<"\n";
    return code;
}
int main(int argc,char**argv){
    if(argc!=3)return 2;
    if(atoi(argv[2])==0){
        std::ofstream out(argv[2],std::ios::binary);
        for(int i=0;i<431;i++){
            auto t=Tape::load(stem(argv[1],i));
            Raw a(t);
            if(a.n<65536)continue;
            out.write((const char*)&t.p,4);out.write((const char*)&a.n,4);
            transfer(out,t.alphabet);transfer(out,a.rank);transfer(out,a.width);
        }
        return out?0:1;
    }
    Corpus c(233);std::ifstream in(argv[1],std::ios::binary);
    for(auto& b:c){
        in.read((char*)&b.t.p,4);in.read((char*)&b.a.n,4);
        read(in,b.t.alphabet);read(in,b.a.rank);read(in,b.a.width);
    }
    if(!in||in.get()!=EOF)return 1;
    std::cout<<"repeat,page,original,meta,mark,usec\n";
    auto test={run<256,true>,run<256,false>,run<128,false>,run<64,false>};
    int count=atoi(argv[2]);
    for(int i=0;i<count;i++){
        for(int j=0;j<4;j++){
            int k=(i+(i&4?-j:j))&3;
            test.begin()[k](c,i);
        }
    }
}

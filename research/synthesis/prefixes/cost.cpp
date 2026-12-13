#include "lanes.hpp"
#include <map>
using namespace prefix;
template<int N>void run(const Jobs&a,int bias,char mode){
    Lanes<N> v(a.size,bias,mode);
    std::map<std::pair<int,int>,typename Lanes<N>::Name> names;
    // The test fixture has source offsets and the full tree. Supply the
    // opening and closure notifications independently of the clock.
    V head(a.q.size()+1,-1),next(a.q.size());
    for(int i=0;i<int(a.q.size());i++){
        auto&b=a.q[i];next[i]=head[b.r];head[b.r]=i;
    }
    for(int i=0;i<int(a.q.size());i++){
        for(int j=head[i];j!=-1;j=next[j]){
            auto&b=a.q[j];
            auto t=v.close(b.s+b.n,b.l);
            auto [p,inserted]=names.emplace(std::make_pair(b.s,b.n),t);
            if(!inserted)assert(p->second.owe==t.owe);
        }
        auto&b=a.q[i];
        v.issue(names.at({b.s,b.n}),b.d,b.s,b.n);
    }
    v.finish();v.validate(a.size);auto&z=v.c;
    std::cout<<a.id<<','<<bias<<','<<mode<<','<<N<<','<<z.n<<','<<z.m<<','<<names.size()<<','<<z.regions<<','<<z.maxRegion<<','<<z.high<<','<<z.low<<','<<z.dependent<<','<<z.outside<<','<<z.implied<<','<<z.remaining<<','<<z.wake<<','<<z.receipts<<','<<z.tail;
    for(auto x:z.span)std::cout<<','<<x;
    for(auto x:z.at)std::cout<<','<<x;
    std::cout<<'\n';
}
int main(int argc,char**argv){
    if(argc!=2)return 1;
    std::ifstream f(argv[1]);
    std::cout<<"i,bias,mode,lanes,n,calls,names,regions,big,ceil,floor,dependent,other,known,waits,wake,posts,work,d0,d64,d256,d1024,d4096,d16384,a0,a1,a2,a3,a4\n";
    for(int i=0;i<431;i++){
        Jobs a(f);assert(a.id==i);
        for(int bias:{0,32})for(char k:std::string("LFRP")){
            if(bias&&k!='F')continue;
            run<4>(a,bias,k);run<8>(a,bias,k);
        }
    }
}

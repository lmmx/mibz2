#include "pages.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace pages;
long long cases;
template<class T>void check(T&s,const Tape&t,const Column&c){
    Raw a(t);s.template run<true>(t,a);
    assert(s.m+s.hrow==U(c.n)&&s.mark<s.m);
    auto b=s.bind();
    std::array<U,256> hist{},keep{};
    U n=0,j=0;
    for(auto r:c.runs){
        hist[r.symbol]+=r.len;
        bool thin=r.len<=16;
        if(thin)keep[r.symbol]+=r.len;
        else if(r.source<=t.p&&t.p<r.source+r.len)keep[r.symbol]++;
    }
    assert(hist==s.total&&keep==s.thin);
    std::array<U,256> next{};
    for(int i=1;i<256;i++)next[i]=next[i-1]+keep[i-1];
    hist={};
    for(auto r:c.runs){
        U begin=0,u=r.symbol;
        auto big=[&](U hi){
            if(hi<=begin)return;
            auto z=s.nodes.at(j++);
            assert(z.l==r.source+begin&&z.f==hist[u]+begin&&z.ca==((hi-begin)<<8|u));
        };
        for(int k=0;k<r.len;k++)if(r.len<=16||r.source+k==c.primary){
            big(k);begin=k+1;
            if(r.source+k==c.primary)assert(n==s.mark);
            assert(s.at(n)==b.at(next[u]++));
            n++;
        }
        big(r.len);hist[u]+=r.len;
    }
    assert(n==s.m&&j==s.nodes.size());
    cases++;
}
template<U P,bool old=false> void test(const Tape&t,const Column&c,int i){
    static Scan<P,old> s;
    check(s,t,c);
    if(i<0)return;
    auto z=s.r;
    std::cout<<P<<","<<old<<","<<i<<","<<c.n<<","<<z.live<<","<<z.raw<<","<<z.heavy<<","<<z.hot<<","<<z.wide<<","<<z.deep<<","<<z.flush<<","<<z.closed<<","<<s.epochs.size()<<","<<P*z.closed<<"\n";
}
void every(const Tape&t,const Column&c,int i){
    test<256,true>(t,c,i);
    test<256>(t,c,i);test<128>(t,c,i);test<64>(t,c,i);test<32>(t,c,i);
}
int main(int argc,char**argv){
    if(argc<2){
        synthetic([&](const Column&c){every(make_tape(c),c,-1);});
        std::mt19937 g(517);
        for(int it=0;it<3200;it++){
            int n=it<3180?g()%500+1:g()%300000+50000;
            int d=1+g()%256;
            Bytes u;
            while(int(u.size())<n)u.insert(u.end(),it%3?1+g()%20:1,g()%d);
            auto c=from(u,g()%n);
            every(make_tape(c),c,-1);
        }
        std::cout<<"synthetic "<<cases<<"\n";
        return 0;
    }
    std::cout<<"page,original,block,n,live,events,heavy,hot,wide,deep,flush,pages,epochs,extent\n";
    for(int i=0;i<431;i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);
        every(t,read(p),i);
    }
}

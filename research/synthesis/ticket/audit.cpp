#define VISIBLE 1
#include "ticket.hpp"
using namespace ticket;
template<int k>
struct Verify{
    Machine<true,k> a;
    int run(const Column&c,int i){
        try{a.build(c);a.run();}
        catch(Result){return 1;}
        auto&p=a.p;
        V<B>x;p.render(x);
        diag::Dense d(c);int y=c.primary;for(B v:x){assert(v==d.f[y]);y=d.psi[y];}
        U width=0;
        for(U j=0;j<p.nodes;j++)width+=p.span[j]>>21;
        assert(width==a.m.hops+a.m.copied);
        assert(a.m.words==p.nodes&&a.m.words==a.m.splits+a.m.opening);
        if(i<0)return 0;
        V<B> used(p.slots);
        U cur=p.start,high=0,lead=0,first=0,four=0,sixteen=0,sum=0;
        for(U q=0;q<p.slots;q++){
            assert(cur<p.slots&&!used[cur]++&&a.t.at[cur]);
            high=std::max(high,a.t.at[cur]);
            if(!q)first=high;
            if(q<4)four=high;
            if(q<16)sixteen=high;
            Wide produced=Wide(q)*a.t.events/p.slots;
            if(high>produced)lead=std::max(lead,U(high-produced));
            auto value=p.route[cur];sum+=p.span[value>>word]>>21;cur=value&none;
        }
        assert(cur==p.start&&sum==U(c.n));
        auto&m=a.m;
        std::cout<<i<<','<<c.n<<','<<m.strips<<','<<m.edges<<','<<m.opening<<','<<p.slots<<','<<p.nodes<<','<<m.hops
                 <<','<<m.copied<<','<<p.top<<','<<m.resize<<','<<m.depth<<','<<a.t.events<<','<<first
                 <<','<<four<<','<<sixteen<<','<<lead<<','<<a.mem()<<'\n';
        return 0;
    }
};
int main(int argc,char**argv){
    if(argc<2)return 2;
    Verify<8> t;
    int total=0,failed=0;
    diag::synthetic([&](const Column&c){failed+=t.run(c,-1);total++;});
    std::cerr<<"tiny "<<total<<' '<<failed<<'\n';
    std::cout<<"i,n,r,e,cuts,slots,words,appends,copied,top,growth,depth,events,first,four,sixteen,lead,reserved\n";
    int n=argc>2?std::atoi(argv[2]):431;
    for(int i=0;i<n;i++){
        int result=t.run(diag::read(diag::stem(argv[1],i)),i);
        if(result)std::cerr<<"rejected "<<i<<'\n';
        failed+=result;
        if(i%40==0)std::cerr<<i<<'\n';
    }
    return failed!=0;
}

#include "intervals.hpp"
#include <fstream>
using namespace residence;
constexpr u space=20*1024*1024/64;
constexpr std::array<u,6> cores{5,7,9,10,18,20};
constexpr u modes=4;
struct Screen{
    u a,b,first,second,third,kinds;
    V<u> hist;
    wide events=0,l1=0,l2=0,cost=0;
    wide segregated[cores.size()]{};
    void init(u m,u j){
        a=m&1?576:512;b=m&1?4672:4096;
        first=4;second=m&2?10:12;third=m&2?24:36;kinds=j;
    }
    u time(u work,u f,u s)const{
        return first*work+(second-first)*f+(third-second)*s;
    }
    void add(const Chain&c,const Intervals&h,const V<u>&x,const V<u>&y){
        events+=4*c.n;l1+=4*x.back();l2+=4*y.back();cost+=4*time(c.n,x.back(),y.back());
        for(u i=1;i<=c.count();i++)if(c.cost(i)){
            u t=time(h.steps(i),h.span(i,a,x),h.span(i,b,y));
            if(t>=hist.size())hist.resize(std::max(t+1,u(hist.size()*2)));
            hist[t]+=4;
        }
    }
    void report(u m){
        // Select the first nonpositive derivative. Include limits
        // delta=0 and t=infinity. All times are processor cycles.
        struct Target{u k,d,share;wide fixed;bool done=false;};
        V<Target> q;
        for(u d:{third,64u,100u,180u,300u,400u})for(u z=0;z<cores.size();z++){
            u k=cores[z];
            q.push_back({k,d,space+(m&1?k*b:0),segregated[z]});
        }
        wide rest=events,low=0;
        auto print=[&](Target&v,u t){
            wide n=cost,den=v.k;
            auto delta=v.d-third;
            if(t){
                n=n*t+delta*(low+rest*t);den=wide(v.k)*t+wide(delta)*v.share;
            }
            std::cout<<kinds<<'\t'<<m;
            for(u a0:{first,second,third,v.d,a,b,v.k,v.share,t})std::cout<<'\t'<<a0;
            for(wide x:{events,l1,l2,cost,rest,low,n,den,v.fixed})std::cout<<'\t'<<x;
            std::cout<<'\n';v.done=true;
        };
        for(u t=0;t<hist.size();t++)if(hist[t]){
            rest-=hist[t];low+=wide(t)*hist[t];
            if(!t)continue;
            for(auto&v:q)if(!v.done&&v.d>third&&v.share*(cost+(v.d-third)*rest)<=v.k*low)print(v,t);
        }
        assert(!rest);
        for(auto&v:q)if(!v.done)print(v,0);
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    Screen x[3][modes];
    for(u j=0;j<3;j++)for(u m=0;m<modes;m++)x[j][m].init(m,j);
    std::ifstream input(argv[1],std::ios::binary);
    std::ofstream blocks(argv[2]);assert(input&&blocks);
    auto read=[&](){u v;input.read((char*)&v,4);assert(input);return v;};
    blocks<<"i\tkind\tlines\tdemand\tfree\ta\tb\ta2\tb2";
    for(u m:{0u,1u})for(auto k:cores)blocks<<"\tmiss"<<k<<(m?"p":"");
    blocks<<'\n';
    for(u i=0;i<431;i++){
        for(u j=0;j<3;j++){
            assert(i==read()&&j==read());
            Chain c;c.lines=read();
            c.rows.resize(read());input.read((char*)c.rows.data(),c.count()*4);
            Intervals h;h.build(c);c.n=h.work.back();c.offers=c.count()-c.n;
            blocks<<i<<'\t'<<j<<'\t'<<c.lines<<'\t'<<c.n<<'\t'<<c.offers;
            V<u> p,r;
            for(u m=0;m<2;m++){
                h.best(c,x[j][m].a,p);h.best(c,x[j][m].b,r);
                blocks<<'\t'<<p.back()<<'\t'<<r.back();
                for(u f:{m,m+2})x[j][f].add(c,h,p,r);
            }
            for(u m=0;m<2;m++)for(u z=0;z<cores.size();z++){
                u cap=space/cores[z]+(m?x[j][m].b:0);
                u v=0;
                if(c.lines>cap){h.best(c,cap,p);v=p.back();}
                for(u f:{m,m+2})x[j][f].segregated[z]+=4*v;
                blocks<<'\t'<<v;
            }
            blocks<<'\n';
        }
        if(i%50==0)std::cerr<<"through "<<i<<"\n";
    }
    assert(input.peek()==EOF);
    std::cout<<"kind\tmode\tl1\tl2\tl3\tdram\ta\tb\tk\tcap\tt\tn\tm1\tm2\tbase\trest\tlow\tnum\tden\textra\n";
    for(auto&r:x)for(u m=0;m<modes;m++)r[m].report(m);
}

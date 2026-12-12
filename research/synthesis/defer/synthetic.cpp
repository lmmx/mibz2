#include "lazy.hpp"
#include <random>
using namespace lazy;
struct Test{
    Bytes raw;
    V<std::pair<u,u>> coordinates;
    V<u> closed;
    Sweep<0,true>a;
    Sweep<1,true>b;
    Sweep<2,true>c;
    template<class F>void all(F f){f(a);f(b);f(c);}
    void init(){
        all([](auto&d){
            d.env.p.clear();d.env.open.clear();d.env.c={};d.env.n=900000;
            d.frames.clear();d.late.reset(1000000,1);d.s={};
            d.h=d.recovered=d.folded=d.issued=0;d.reset();
        });raw.clear();coordinates.clear();closed.clear();
    }
    void open(){
        u i=coordinates.size();coordinates.emplace_back(raw.size(),inf);
        all([&](auto&d){
            assert(i==d.env.p.size());
            d.env.p.push_back({0,2,0,inf,0,1,inf,0,inf});
            d.env.open.push_back({i,0,d.h,d.env.c.paid});
        });
    }
    void close(){
        assert(!a.env.open.empty());
        auto i=a.env.open.back().id;closed.push_back(i);coordinates[i].second=raw.size();
        all([&](auto&d){auto z=d.env.open.back();assert(z.id==i);
            d.done(i,d.h-z.top,1,0);d.env.open.pop_back();
        });
    }
    void add(u ch,u m){
        raw.insert(raw.end(),m,ch);
        all([&](auto&d){Encode::Stripe t{0,1,0,inf,proof::b(ch),proof::b(m)};d.issue(t);});
    }
    void use(u i){
        auto [l,r]=coordinates[i];assert(r<=raw.size());
        Bytes temp(raw.begin()+l,raw.begin()+r);
        raw.insert(raw.end(),temp.begin(),temp.end());
        all([&](auto&d){d.request(d.env.p.at(i));});
    }
    void finish(){
        assert(a.env.open.empty());
        Bytes loan(raw.rbegin(),raw.rend());
        all([&](auto&d){
            d.flush();assert(d.at==raw.size()&&d.frames.empty()&&d.events.empty());
            assert(d.t.end(d.s,d.h)==~sliced.apply(~0u,loan.data(),loan.size()));
            d.late.size=d.h;Bytes ref;d.late.render(ref);assert(ref==loan);
            for(u i=0;i<coordinates.size();i++){
                auto [l,r]=coordinates[i];auto&t=d.env.p[i];u n=r-l;
                assert(t.length==n&&t.mass);wide v=d.fields(t);
                if(n<=8){
                    wide w=0;for(u j=0;j<n;j++)w|=wide(raw[l+j])<<(8*j);assert(w==v);
                }else{
                    assert(u(v>>32)==Ticket::base(l,n));
                    auto check=sliced.apply(0,loan.data()+loan.size()-r,n);
                    assert(check==proof::finish(_mm_cvtsi64_si128(std::bit_cast<i64>(v))));
                }
            }
        });
        assert(a.late.seed==b.late.seed&&a.late.ops==c.late.ops&&a.late.ops==b.late.ops&&a.late.seed==c.late.seed);
    }
};
int main(){
    Test t;std::mt19937 g(1673);
    t.init();
    for(u i=0;i<2048;i++){t.open();t.add(i,9);t.close();}
    t.use(2047);t.finish();assert(t.b.high==4096);
    std::cout<<"disjoint pending "<<t.b.high<<" active "<<t.b.depth<<"\n";
    t.init();for(u i=0;i<1024;i++)t.open();
    t.add(255,8);t.add(254,1);
    for(u i=0;i<1024;i++)t.close();
    t.use(0);t.finish();assert(t.b.high==2048&&t.b.depth==1024);
    std::cout<<"nested pending "<<t.b.high<<" active "<<t.b.depth<<"\n";
    t.init();t.open();t.add(255,8);t.close();t.use(0);
    t.open();t.add(255,4);t.add(254,1);t.add(255,3);t.close();t.use(1);
    t.open();t.add(1,0);t.close();t.use(2);t.finish();
    assert(t.b.env.p[0].donor==inf&&t.b.env.p[1].donor==inf-1);
    std::cout<<"two tag collisions and empty closure\n";
    wide actions=0,defs=0,tests=0;
    for(u r=0;r<10000;r++){
        t.init();t.add(g(),1);
        for(u j=0;j<165;j++){
            u x=g()%12;
            if(x<3)t.open();
            else if(x<6&&!t.a.env.open.empty())t.close();
            else if(x<9&&!t.closed.empty()){
                u i=t.closed[g()%t.closed.size()];
                auto [l,h]=t.coordinates[i];
                if(h-l<=255)t.use(i);
            }else t.add(g(),(g()%9==0)?g()%256:g()%6);
            actions++;
        }
        while(!t.a.env.open.empty())t.close();
        t.finish();defs+=t.closed.size();tests++;
    }
    std::cout<<tests<<" random traces, "<<actions<<" opportunities, "<<defs<<" closures\n";
}

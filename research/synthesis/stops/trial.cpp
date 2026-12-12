#include "stops.hpp"
#include "chain_read.hpp"
#include <chrono>
#include <fstream>
using namespace chains;
using Clock=std::chrono::steady_clock;
uint64_t dt(Clock::time_point t){
    return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-t).count();
}
static uint64_t rounds,slots;
void same(const Net&a,const Net&b){
    assert(a.mass==b.mass&&a.a.size()==b.a.size()&&a.r.size()==b.r.size()&&a.v.size()==b.v.size());
    for(u j=0;j<a.v.size();++j){
        auto x=a.v[j],y=b.v[j];
        assert(x.base==y.base&&x.width==y.width&&x.in==y.in&&x.past==y.past&&x.out==y.out&&x.end==y.end);
    }
    for(u j=0;j<a.a.size();++j){
        auto x=a.a[j],y=b.a[j];
        assert(x.from==y.from&&x.to==y.to&&x.width==y.width&&x.len==y.len&&x.slot==y.slot&&x.old==y.old&&x.key==y.key);
    }
    for(u j=0;j<a.r.size();++j){
        auto x=a.r[j],y=b.r[j];assert(x.id==y.id&&x.width==y.width);
    }
}
void test(const Builder&b,u mark,u block,const Bytes&gold){
    Net g(b);
    Pin p=pin(b,mark);
    Text t(b,g);
    if(p.at==none){Ready x(b);assert(x.decode(b,mark)==gold);}
    else assert(Link(g).answer(g,t,p,b.n)==gold);
    for(u step=1;step<=4;++step){
        auto now=Clock::now();
        Lift expanded(g,p);
        auto lift=dt(now);
        now=Clock::now();
        Stops s(expanded.h,expanded.pin);
        auto prop=dt(now);
        now=Clock::now();
        Plan a(expanded.h,expanded.pin);
        auto old=dt(now);
        same(s.h,a.h);assert(s.def==a.def);
        assert(s.pin.at==a.pin.at&&s.pin.pos==a.pin.pos&&s.pin.shift==a.pin.shift);
        Link prior(expanded.h),next(s.h);
        prior.check(a,next,expanded.pin);
        V<u> follow=expanded.fold(a);
        expanded.discard(s.h);
        Text output;
        for(auto&e:s.h.a){
            u id=e.old;output.at.push_back(output.lf.size());
            for(u w=e.len;w;){
                assert(id!=none&&w>=g.a[id].len);w-=g.a[id].len;
                output.lf.insert(output.lf.end(),t.lf.begin()+t.at[id],t.lf.begin()+t.at[id+1]);id=follow[id];
            }
        }
        output.at.push_back(output.lf.size());
        if(s.pin.at!=none)assert(next.answer(s.h,output,s.pin,b.n)==gold);
        ++rounds;slots+=g.mass;
        if(block){
            auto&x=expanded.h;
            std::cout<<block<<','<<b.n<<','<<b.k<<','<<step<<','<<g.mass<<','<<x.v.size()<<','<<x.a.size()<<','<<x.r.size()<<','<<s.h.mass<<','<<s.h.a.size()<<','<<s.h.r.size()<<','<<a.bill.switches<<','<<a.bill.eruns<<','<<a.bill.searches<<','<<s.added<<','<<s.moves<<','<<s.atoms<<','<<s.hit<<','<<s.maxdepth<<','<<s.maxheight<<','<<s.tag_scans<<','<<lift<<','<<prop<<','<<old<<'\n';
        }
        if(g.mass==s.h.mass)break;
        g=std::move(s.h);t=std::move(output);p=s.pin;
    }
}
u word(std::istream&f){u x;f.read((char*)&x,4);assert(f);return x;}
int main(int argc,char**argv){
    if(argc<=3){
        for(auto [sigma,bound]:std::array<std::pair<u,u>,2>{{{2,10},{3,7}}})
            for(u n=1,m=sigma;n<=bound;n++,m*=sigma)for(u y=0;y<m;++y){
                u v=y;V<u> input;
                for(u i=0;i<n;++i){
                    u x=v%sigma;v/=sigma;
                    if(!input.empty()&&(input.back()&255)==x)input.back()+=256;
                    else input.push_back(256+x);
                }
                Truth t(input,false);Builder b(input);
                for(u k:{0,1,4,8}){
                    while(b.k<k)b.advance();
                    for(u p=0;p<n;++p)test(b,p,0,t.answer(p));
                }
            }
        std::cerr<<"tiny "<<rounds<<" rounds "<<slots<<" slots\n";
    }
    if(argc==1)return 0;
    rounds=slots=0;
    std::ifstream in(argv[1],std::ios::binary),ref(argv[2],std::ios::binary);
    u end=argc>3?std::stoi(argv[3]):431;
    std::cout<<"block,n,k,step,m,v,arcs,r,next,packets,runs,switches,eruns,searches,added,moved,chunks,repeats,depth,stack,probe,lift_ns,stop_ns,old_ns\n";
    for(u block=1;block<=end;++block){
        V<u> runs(word(in));
        in.read((char*)runs.data(),4*runs.size());assert(in);
        Builder b(runs);u p=word(ref);Bytes truth(b.n);
        ref.read((char*)truth.data(),b.n);assert(ref);
        for(u k:{0,4,8,16,32}){
            while(b.k<k)b.advance();
            test(b,p,block,truth);
        }
    }
    if(end==431)assert(in.peek()==EOF&&ref.peek()==EOF);
    std::cerr<<"real "<<rounds<<" rounds "<<slots<<" slots\n";
}

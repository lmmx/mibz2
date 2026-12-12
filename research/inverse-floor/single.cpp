#include "single.hpp"
#include <chrono>
using namespace single;
using Clock=std::chrono::steady_clock;
wide elapsed(Clock::time_point t){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-t).count();}
struct Bench{
    Input s;Segments g;Weigh w;Hidden h,check;Encode v,ref;
    V<Source> inputs;Machine tool;wide total=0;
    struct Count{wide setup=0,run=0,escapes=0,core=0,live=0,actual=0,work=0,source=0;};
    static constexpr const char* label[]={"raw","cursor","bound","cache","reference"};
    template<int mode>void one(const Source&q,Count&c,bool test){
        constexpr auto M=Machine::Method(mode);
        auto t=Clock::now();
        if constexpr(mode==4)q.simple(v);
        else assert(tool.bind<M>(q,v));
        auto ready=Clock::now();
        if constexpr(mode==4)assert(v.render(false));
        else assert(tool.run<M>(v));
        auto written=Clock::now();
        c.setup+=std::chrono::duration_cast<std::chrono::nanoseconds>(ready-t).count();
        c.run+=std::chrono::duration_cast<std::chrono::nanoseconds>(written-ready).count();
        c.work+=v.output.size();c.source+=q.v.size()*16+q.c.size()*4+q.order.size()*8;
        wide rcore=0,rlive=0,actual=0;
        if constexpr(mode!=4){
            c.escapes+=tool.escapes;
            rcore=tool.core();rlive=tool.total(v);
            actual=tool.map.v.capacity()*16+4*tool.narrow.capacity()+24*tool.widecode.capacity()
                     +12*tool.tails.capacity()+16*tool.frames.capacity()+v.output.capacity()
                     +20*v.slots.capacity()+4*v.leaves.capacity()+8*v.order.capacity();
        }else{
            rcore=v.p.size()*sizeof(Encode::Stripe)+v.pages.size()*4;
            rlive=rcore+v.output.size()+v.open.capacity()*sizeof(Encode::Call)+
                v.order.size()*8+v.slots.size()*20+v.leaves.size()*4;
            actual=v.bytes();
        }
        c.core=std::max(c.core,rcore);c.live=std::max(c.live,rlive);c.actual=std::max(c.actual,actual);
        if(test){
            assert(v.output==ref.output&&v.slots.size()==ref.slots.size());
            for(u j=0;j<v.slots.size();j++){
                auto&p=v.slots[j];auto&a=ref.slots[j];
                assert(p.at==a.at&&p.n==a.n&&p.next==a.next&&p.raw==a.raw);
            }
        }
        // Independent consumer below the timers. No free output write.
        for(b a:v.output)total=(total<<1)^a;
    }
    void trial(u m,const Source&q,Count&c,bool test){
        switch(m){
        case 0:one<0>(q,c,test);break;
        case 1:one<1>(q,c,test);break;
        case 2:one<2>(q,c,test);break;
        case 3:one<3>(q,c,test);break;
        case 4:one<4>(q,c,test);break;
        default:assert(false);
        }
    }
    void add(const Block&z,const Lap&l,const Bytes&other){
        Cursor loc{other,z.start};assert(loc.marker());Block a;a.parse(loc);Lap alt;alt.trace(a);
        auto side=h.project(z,z.symbol,96,false),side2=check.project(a,a.symbol,96,false);
        assert(h.known==check.known&&h.pairs==check.pairs);
        emit_runs(z.used,h.known,z.p,s);g.build(s);assert(w.certify(s,g)&&w.valid);
        ref.arrange(s,g,w,h.pairs);auto&q=inputs.emplace_back();q.load(ref,g);
        assert(ref.render(false));
        for(u m=0;m<5;m++){
            Count c;trial(m,q,c,true);v.seal();wide fold=0;
            assert(v.stream(side,z.crc,fold,&l.decoded));checks[m]+=fold;fold=0;
            assert(v.stream(side2,a.crc,fold,&alt.decoded));changed[m]+=fold;
        }
    }
    wide checks[5]{},changed[5]{};
    void run(u rounds){
        std::cout<<"round\tpos\tmode\tsetup\trender\tcombined\tescapes\tcore\tlive\tactual\tbytes\tgrant\n";
        for(u j=0;j<5;j++)assert(checks[j]*4==2207528678264994632ULL&&changed[j]*4==12245547841548739912ULL);
        for(u r=0;r<rounds;r++)for(u i=0;i<5;i++){
            u m=(r+2*i)%5;Count c;
            for(auto&q:inputs)trial(m,q,c,false);
            assert(c.work==209700196);
            std::cout<<r<<'\t'<<i<<'\t'<<label[m];
            for(wide k:{c.setup,c.run,c.run+c.setup,c.escapes,c.core,c.live,c.actual,c.work,c.source})
                std::cout<<'\t'<<k;
            std::cout<<'\n';std::cout.flush();
        }
        std::cerr<<"checks "<<checks[0]*4<<" "<<changed[0]*4<<" sink "<<total<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==4);Bench s;
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes other((std::istreambuf_iterator<char>(f)),{});
    each(argv[1],[&](u,const Block&z,const Lap&l,const Bytes&){s.add(z,l,other);});
    s.run(std::stoul(argv[3]));
}

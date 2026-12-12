#include "arising.hpp"
#include <chrono>
using namespace arising;
using Clock=std::chrono::steady_clock;
auto now(){return Clock::now();}
wide ns(Clock::time_point x,Clock::time_point y){return std::chrono::duration_cast<std::chrono::nanoseconds>(y-x).count();}
struct Trials{
    Compiler<true> chron;
    Compiler<true,State<Save>> delayed;
    Compiler<true,State<Group>> grouped;
    Compiler<true,State<Write>> direct;
    Bytes loan;
    Input in;Segments g;Weigh weights;Hidden f,q;
    std::ofstream saved;
    wide sums[3][2]{};
    template<class T>void put(T x){saved.write((const char*)&x,sizeof(x));assert(saved);}
    template<class T>void vec(const V<T>&v){
        put(u(v.size()));
        if(v.size())saved.write((const char*)v.data(),v.size()*sizeof(T));
        assert(saved);
    }
    void test(u i,const Block&z,const Lap&l,const Bytes&alt){
        payload::Cursor cur{alt,z.start};assert(cur.marker());Block y;y.parse(cur);Lap o;o.trace(y);
        auto real=f.project(z,z.symbol,96,false),change=q.project(y,y.symbol,96,false);
        assert(f.known==q.known&&f.pairs==q.pairs&&z.crc==y.crc);
        for(u mode=0;mode<3;mode++){
            Bytes side=mode?real:Bytes{};
            V<Pair> empty;auto&pairs=mode?f.pairs:empty;
            emit_runs(z.used,mode?f.known:z.symbol,z.p,in);
            g.build(in);weights.build(in,g);
            std::array<u,4> bytes{},reserved{},cap{},live{},resize{},init{};
            auto run=[&](u k,auto&e){
                auto&b=e.late;
                auto a=now();
                e.init(in,g,weights,pairs);
                auto p=now();
                e.build(mode==2);
                if constexpr(requires{b.done();})b.done();
                auto c=now();
                assert(e.verify(side,z.crc));
                auto v=now();
                if constexpr(requires{b.done();})b.deliver();
                else b.render(loan);
                auto end=now();
                auto dt=ns(a,end);
                assert(!e.verify(side,z.crc^123u));
                if(mode)assert(e.verify(change,z.crc));
                u seed=0,stray=0,grown=0,early=0,low=0;
                if constexpr(requires{b.done();}){
                    seed=b.fresh;stray=b.stray;grown=b.grown;
                    bytes[k]=b.deferred();reserved[k]=b.storage();
                    live[k]=b.size+b.pad+b.tail;cap[k]=b.loan.capacity();
                    assert(live[k]==b.loan.size());
                    early=k==2?seed+stray:(k==3?b.size+stray:0);
                    low=b.gaps.size()*32;
                }else{
                    seed=b.literal();bytes[k]=b.ops.size()*4+b.seed.size();
                    reserved[k]=b.held();live[k]=b.size;cap[k]=loan.capacity();
                }
                init[k]=e.env.p.size()*sizeof(Encode::Stripe)+e.env.pages.size()*4+e.bytes();
                resize[k]=live[k]>prior[k]?live[k]-prior[k]:0;prior[k]=live[k];
                std::cout<<i<<'\t'<<mode<<'\t'<<k;
                for(auto val:{z.n,b.size,u(b.seg.size()),seed,e.issued,stray,grown,early,low,bytes[k],reserved[k],live[k],cap[k],init[k],resize[k]})std::cout<<'\t'<<val;
                for(auto val:{ns(a,p),ns(p,c),ns(c,v),ns(v,end),dt})std::cout<<'\t'<<val;
                std::cout<<'\n';
            };
            for(u r=0;r<4;r++)switch((r+i+mode)&3){
                case 0:run(0,chron);break;
                case 1:run(1,delayed);break;
                case 2:run(2,grouped);break;
                case 3:run(3,direct);break;
            }
            Program auth;auth.seg=chron.late.seg;
            auto audit=[&](auto&e){
                auto&b=e.late;
                assert(e.proof==chron.proof&&e.h==loan.size());
                assert(b.fresh==chron.late.literal()&&b.requests==chron.issued);
                assert(b.seg.size()==auth.seg.size());
                for(u j=0;j<auth.seg.size();j++){
                    auto v=auth.seg[j],m=b.seg[j];
                    assert(v.at==m.at&&v.next==m.next&&v.n==m.n);
                }
                assert(!std::memcmp(b.at(),loan.data(),loan.size()));
                assert(chron.env.p.size()==e.env.p.size());
                for(u j=0;j<e.env.p.size();j++){
                    auto&v=e.env.p[j];auto&d=chron.env.p[j];
                    assert(v.mass==d.mass&&v.to==d.to&&v.length==d.length);
                    if(!v.mass)continue;
                    if(v.length<=8)assert(v.donor==d.donor&&v.cut==d.cut);
                    else{
                        assert(v.donor==b.address(d.donor>>12,v.length));
                        auto residue=[](auto&t){return finish(_mm_cvtsi64_si128((wide(t.donor)<<32)|t.cut));};
                        assert(residue(v)==residue(d));
                    }
                }
            };
            audit(delayed);audit(grouped);audit(direct);
            assert(delayed.late.bucket==grouped.late.bucket);
            auto&s=delayed.late;
            assert(std::equal(s.back(),s.back()+s.used,chron.late.seed.rbegin()));
            sums[mode][0]+=observe(auth,loan,side,l.decoded);
            if(mode)sums[mode][1]+=observe(auth,loan,change,o.decoded);
            if(!mode){
                put(i);put(s.used);
                saved.write((const char*)s.back(),s.used);vec(s.gaps);
                for(auto&v:s.bucket)vec(v);
            }
        }
    }
    std::array<u,4> prior{};
    void end(){
        for(u i=0;i<3;i++){
            assert(sums[i][0]*4==2207528678264994632ULL);
            if(i)assert(sums[i][1]*4==12245547841548739912ULL);
            std::cerr<<"mode "<<i<<" fold "<<sums[i][0]*4<<" other "<<sums[i][1]*4<<"\n";
        }
    }
};
int main(int argc,char**argv){
    assert(argc==4);Trials t;t.saved.open(argv[3],std::ios::binary);assert(t.saved);
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    std::cout<<"block\tmode\tarm\traw\tdecoded\tports\tfresh\trefs\tstray\tgrow\tearly\tdeposit\tdeferred\treserved\tloan\tcapacity\tstrips\tresize\tinit\tbuild\tbind\temit\ttotal\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){t.test(i,z,l,alt);});
    t.end();
}

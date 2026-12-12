#include "yielding.hpp"
#include <chrono>
#include <random>
using namespace yielding;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point t,Clock::time_point z){
    return std::chrono::duration_cast<std::chrono::nanoseconds>(z-t).count();
}
struct Digest{
    u crc=0,streams=0;wide bytes=0,sum=0;
    void stream(bool done,u want,u value){
        crc=std::rotl(crc,1)^value;
        if(done){assert(crc==want);crc=0;streams++;}
    }
    void verify()const{
        assert(streams==12&&crc==0&&bytes==209700196&&sum*4==2207528678264994632ULL);
    }
};
struct Bench{
    struct Case{u k,stride,kind,mode;};
    static constexpr Case which[]={{1,0,0,0},
        {1,0,1,0},{1,256,1,0},{2,256,1,0},{8,256,1,0},{8,256,1,1},{8,256,1,2},{8,256,1,3},
        {1,0,2,0},{1,256,2,0},{2,256,2,0},{8,256,2,0},{8,256,2,1},{8,256,2,2},{8,256,2,3}};
    static constexpr u count=std::size(which);
    Direct d;
    Pages regular[7];
    Fixed flat[7];
    std::mt19937 gen{52827015};
    Digest receipt[8][count]{};
    Input in;Segments g;Weigh w;Encode e;Source s;
    wide grant=0;
    template<class Type>void one(u i,u round,u place,u id,const Block&z,const Lap&l,
                                 bool final,u ending,Type&q){
        auto [k,stride,kind,mode]=which[id];
        auto&dig=receipt[round][id];
        auto start=Clock::now();
        q.init(s,k,stride);
        auto ready=Clock::now();
        if constexpr(std::is_same_v<Type,Direct>)q.run();
        else switch(mode){
            case 0:yielding::run<0>(q);break;
            case 1:yielding::run<1>(q);break;
            case 2:yielding::run<2>(q);break;
            case 3:yielding::run<3>(q);break;
            default:assert(false);
        }
        auto built=Clock::now();
        u crc=q.check();assert(crc==z.crc);dig.stream(final,ending,crc);
        auto checked=Clock::now();
        auto fold=q.sum();dig.sum+=fold;dig.bytes+=s.size;
        auto end=Clock::now();
        u pos=0;
        q.each([&](const b*v,u n){
            assert(n<=s.size-pos&&!std::memcmp(v,l.decoded.data()+pos,n));pos+=n;
        });
        assert(pos==s.size);
        if(!round){
            assert(q.scan(q)==crc);
            return;
        }
        auto stats=q.info();
        std::cout<<i;
        for(u value:{round,place,id,kind,mode,k,stride,s.n,s.size,q.rounds,q.waits,q.grown,stats.paths,
            stats.reserved,stats.used,stats.cross,stats.split})std::cout<<'\t'<<value;
        for(wide value:{stats.held,stats.alloc,q.m.core(),ns(start,ready),ns(ready,built),ns(built,checked),
            ns(checked,end),ns(start,end)})std::cout<<'\t'<<value;
        std::cout<<'\n';
    }
    void run(u i,const Block&z,const Lap&l,const Bytes&data){
        emit_runs(z.used,z.symbol,z.p,in);
        g.build(in);w.build(in,g);assert(w.valid);
        e.arrange(in,g,w,{},false);s.load(e,g);s.size=w.exact;assert(s.size==l.decoded.size());
        grant+=s.v.size()*16+s.c.size()*4+s.order.size()*8;
        Cursor after{data,z.end};bool final=!after.marker();auto ending=final?after.read(32):0;
        V<u> line(count);std::iota(line.begin(),line.end(),0u);
        for(u r=0;r<8;r++){
            std::shuffle(line.begin(),line.end(),gen);
            for(u j=0;j<count;j++){
                u id=line[j];
                auto test=[&](auto&q){one(i,r,j,id,z,l,final,ending,q);};
                if(which[id].kind==0)test(d);
                else if(which[id].kind==1)test(regular[id-1]);
                else test(flat[id-8]);
            }
        }
    }
    void done()const{
        for(auto&r:receipt)for(auto&v:r)v.verify();
        std::cerr<<count*8<<" full byte, block check, twelve stream and fold passes, weighted supply "
                 <<grant<<" plus lengths, counts and spans\n";
    }
};
int main(int argc,char**argv){
    assert(argc==2);Bench b;
    std::cout<<"block\tround\tplace\tid\tkind\tmode\tk\tstride\traw\tn\trounds\twait\tgrown\tcuts\treserved\tused\tcross\tsplit\theld\talloc\tcore\tsetup\troute\tverify\tread\ttotal\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&d){b.run(i,z,l,d);});
    b.done();
}

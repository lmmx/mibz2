#include "owncheck.hpp"
#include <chrono>
using namespace own;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point x,Clock::time_point y){
    return std::chrono::duration_cast<std::chrono::nanoseconds>(y-x).count();
}
// Same ordered little-endian sum on a block across provisional seams.
[[gnu::noinline]] wide consume(const V<Stub>&parts,const b*loan,u n,const Bytes&side){
    wide sum=0,c=0;
    u k=0,fill=0;
    for(u j=0;j<parts.size();j++){
        assert(!j||k);auto r=parts[k];
        auto p=loan+r.at;
        auto end=p+r.n;
        if(fill){
            while(fill<8&&p!=end)c|=wide(*p++)<<(8*fill++);
            if(fill==8){sum+=c;fill=0;c=0;}
        }
        while(end-p>=8){
            wide x;std::memcpy(&x,p,8);sum+=x;p+=8;
        }
        while(p!=end)c|=wide(*p++)<<(8*fill++);
        assert(r.n<=n);n-=r.n;k=Verify::apply(r.next,side);
    }
    assert(!k&&!n);
    while(fill){sum+=b(c);c>>=8;fill--;}
    return sum;
}
struct Digest{u crc=0;wide sum=0,other=0,count=0,streams=0;};
struct Driver{
    static constexpr u count=7;
    using Record=std::array<Digest,count>;
    template<u arm>using Trial=Compiler<true,own::Writer<arm>>;
    Trial<0>v0;Trial<1>v1;Trial<2>v2;Trial<3>v3;Trial<4>v4;Trial<5>v5;Trial<6>v6;
    std::array<std::array<Record,8>,3> dig{};
    std::array<wide,7> init{};
    levels::Meter meter;
    Segments g;Weigh weights;Input in;Hidden orig,mod;
    u seed=0x42929af2;
    u sample(u n){seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;return seed%n;}
    void block(u i,const Block&z,const Lap&l,const Bytes&data,const Bytes&alt){
        payload::Cursor cur{alt,z.start};assert(cur.marker());Block y;y.parse(cur);Lap o;o.trace(y);
        auto real=orig.project(z,z.symbol,96,false),change=mod.project(y,y.symbol,96,false);
        assert(orig.known==mod.known&&orig.pairs==mod.pairs&&z.crc==y.crc);
        payload::Cursor after{data,z.end};bool final=!after.marker();auto ending=final?after.read(32):0;
        for(u mode=0;mode<3;mode++){
            Bytes side=mode?real:Bytes{};
            V<Pair> empty;auto&pairs=mode?orig.pairs:empty;
            emit_runs(z.used,mode?orig.known:z.symbol,z.p,in);
            g.build(in);weights.build(in,g);
            Encode env;
            env.arrange(in,g,weights,pairs,false);
            V<u> order;
            for(auto [p,j]:env.order)order.push_back(env.leaves[j]);
            if(mode==2)std::reverse(order.begin(),order.end());
            meter.run(env.p,order);
            assert(meter.pos==weights.exact);
            std::array<u,count> jobs;
            std::iota(jobs.begin(),jobs.end(),0u);
            for(u round=0;round<=(mode?1:7);round++){
                for(u j=1;j<count;j++)std::swap(jobs[j],jobs[sample(j+1)]);
                u seq=0;
                auto run=[&]<u arm>(Trial<arm>&e){
                    auto&b=e.late;auto&receipt=dig[mode][round][arm];
                    auto start=Clock::now();
                    e.init(in,g,weights,pairs);
                    auto prep=Clock::now();
                    e.build(mode==2);b.done();
                    auto made=Clock::now();
                    assert(e.verify(side,z.crc));
                    receipt.crc=std::rotl(receipt.crc,1)^z.crc;
                    if(final){assert(ending==receipt.crc);receipt.crc=0;receipt.streams++;}
                    auto sealed=Clock::now();
                    if(!round)audit(meter,b);
                    b.deliver();
                    auto paid=Clock::now();
                    auto fold=consume(b.seg,b.at(),b.size,side);receipt.count+=b.size;receipt.sum+=fold;
                    auto end=Clock::now();
                    init[arm]+=b.grown;
                    assert(e.issued==b.issued&&meter.refs.size()==e.issued&&meter.pos==b.size);
                    assert(!e.verify(side,z.crc^123u));
                    auto matches=[&](const Bytes&side,const Bytes&ok){
                        u k=0,pos=0;
                        for(u j=0;j<b.seg.size();j++){
                            auto&t=b.seg[k];assert(!j||k);
                            assert(pos+t.n<=ok.size()&&!std::memcmp(ok.data()+pos,b.at()+t.at,t.n));
                            pos+=t.n;k=Verify::apply(t.next,side);
                        }
                        assert(!k&&pos==ok.size());
                    };
                    matches(side,l.decoded);
                    if(mode){
                        assert(e.verify(change,z.crc));matches(change,o.decoded);
                        receipt.other+=consume(b.seg,b.at(),b.size,change);
                    }
                    if(round){
                        std::cout<<i;
                        u scratch=b.held();
                        for(u v:{mode,round,seq,arm,b.size,u(b.seg.size()),b.small,b.extra,b.issued,b.rows,
                            u(b.loan.size()),u(b.loan.capacity()),b.grown,scratch})std::cout<<'\t'<<v;
                        for(auto t:{ns(start,prep),ns(prep,made),ns(made,sealed),ns(sealed,paid),ns(paid,end),ns(start,end)})std::cout<<'\t'<<t;
                        std::cout<<'\n';
                    }
                };
                for(auto id:jobs){
                    switch(id){
                        case 0:run(v0);break;
                        case 1:run(v1);break;
                        case 2:run(v2);break;
                        case 3:run(v3);break;
                        case 4:run(v4);break;
                        case 5:run(v5);break;
                        case 6:run(v6);break;
                        default:assert(false);
                    }
                    seq++;
                }
            }
        }
    }
    void done(){
        u runs=0;
        for(u mode=0;mode<3;mode++)for(u j=0;j<=(mode?1:7);j++)for(auto&v:dig[mode][j]){
            assert(v.sum*4==2207528678264994632ULL&&v.count==209700196&&!v.crc&&v.streams==12);
            if(mode)assert(v.other*4==12245547841548739912ULL);
            runs++;
        }
        std::cerr<<"verified "<<runs<<" full folds with twelve streams each and retained initializations";
        for(auto q:init)std::cerr<<' '<<q;
        std::cerr<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    Synthetic s;s.all();
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    Driver v;
    std::cout<<"block\tmode\tround\tplace\tarm\tn\tparts\tshort\textra\trequests\tlevels\tloan\tcapacity\tzero\tscratch\tprep\tbuild\tbind\twrite\tread\ttotal\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&data){v.block(i,z,l,data,alt);});
    v.done();
}

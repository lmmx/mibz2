#include "sail.hpp"
#include "ragged.hpp"
namespace sail{
struct Test{
    Collector c,cart;
    Hidden h,j;
    Draft d;
    Joint m;
    Bytes out;
    std::array<wide,2> sums{};
    V<wide> gapA,gapB;
    void init(){
        std::cout<<"i\tn\tpieces\tpool\tmarks\tnames\tuses\tdistinct\tlitbytes\tlits\tbare\tops\tmetadata";
        for(auto k:{"a","b"}){
            for(auto v:{"ops","cuts","marks","lit","lits","wide","bare","at32"})std::cout<<'\t'<<k<<v;
            for(u w=8;w<=64;w++)std::cout<<'\t'<<k<<w;
        }
        std::cout<<'\n';
    }
    void run(u i,const Block&z,const Lap&l,const Bytes&alt){
        auto side=h.project(z,z.symbol,96,false);
        assert(j.project(z,h.known,96,false)==Bytes(side.size(),0));
        d.build(z.used,z.p,j.known,j.pairs);d.compile(m,c);
        assert(m.t.n==z.n);
        Bits a,b;a.set(side);
        payload::Cursor cur{alt,z.start};assert(cur.marker());
        Block y;y.parse(cur);Lap o;o.trace(y);
        assert(y.p==z.p&&y.used==z.used&&y.crc==z.crc);
        auto second=h.project(y,y.symbol,96,false);assert(h.pairs==j.pairs&&h.known==j.known);
        b.set(second);
        std::cout<<i;
        auto print=[](auto x){std::cout<<'\t'<<x;};
        for(u v:{z.n,u(d.seq.size()),u(m.t.pool.size()),u(m.t.marks.size()),c.names,c.uses,
                 c.distinct,c.litbytes,c.lits,c.unsplit,u(m.t.ops.size()),m.bytes()})print(v);
        auto play=[&](const Block&q,const Lap&r,const Bits&v,u k){
            m.write(out,v);
            assert(out==r.decoded&&~ragged::sliced.apply(~0u,out.data(),out.size())==q.crc);
            u at=0;
            for(;at+8<=out.size();at+=8){wide x;std::memcpy(&x,out.data()+at,8);sums[k]+=x;}
            for(;at<out.size();at++)sums[k]+=out[at];
            d.align(q,r,m,v);
            V<u> cut;
            for(auto&h:d.seq)if(h.slot)cut.push_back(r.when[h.x]);
            std::sort(cut.begin(),cut.end());
            Bytes w=colour(q.l),thick(q.n);
            for(u x=0;x<q.n;x++)thick[r.when[x]]=w[r.psi[x]];
            Frozen ref;
            cart.start(ref);cart.one(ref,r.raw,thick,0,q.n);cart.done(ref);
            assert(c.uses==cart.uses&&c.names==cart.names&&c.distinct==cart.distinct&&c.litbytes==cart.litbytes);
            assert(ref.pool.size()==m.t.pool.size()&&ref.marks.size()==m.t.marks.size());
            Profile p;p.sum(thick,r.raw,cut);
            assert(cart.unsplit==p.wide+p.ins(32)&&cart.lits==p.gaps.size()&&c.lits==cart.lits+p.split);
            assert(p.counts==ref.marks.size()&&cart.unsplit<=c.unsplit&&c.unsplit<=cart.unsplit+p.split);
            int delta=int(m.t.ops.size())-int(ref.ops.size());
            assert(delta>=-int(2*p.mark)&&delta<=int(p.split+2*p.mark));
            for(u x:{u(ref.ops.size()),p.split,p.mark,p.affected,cart.lits,p.wide,cart.unsplit,p.ins(32)})print(x);
            for(u x=8;x<=64;x++)print(p.ins(x));
            auto&hist=k?gapB:gapA;
            for(u x:p.gaps){if(hist.size()<=x)hist.resize(x+1);hist[x]++;}
        };
        play(z,l,a,0);play(y,o,b,1);std::cout<<'\n';
    }
    void close(const char*name){
        assert(sums[0]*4==2207528678264994632ULL&&sums[1]*4==12245547841548739912ULL);
        std::ofstream f(name);assert(f);f<<"gap\tfirst\tother\n";
        u high=std::max(gapA.size(),gapB.size());gapA.resize(high);gapB.resize(high);
        for(u i=1;i<high;i++)if(gapA[i]||gapB[i])f<<i<<'\t'<<gapA[i]<<'\t'<<gapB[i]<<'\n';
        std::cerr<<"fold x4 "<<sums[0]*4<<" other "<<sums[1]*4<<" longest literal "<<high-1<<"\n";
    }
};
}
int main(int argc,char**argv){
    using namespace sail;assert(argc==4);Test t;
    std::ifstream f(argv[2],std::ios::binary);assert(f);Bytes alt((std::istreambuf_iterator<char>(f)),{});
    t.init();each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){t.run(i,z,l,alt);});t.close(argv[3]);
}

#include "local.hpp"
#include <random>
using namespace local;
void synthetic(){
    std::mt19937_64 g(1254608);
    const C& algebra=lift::table<1>;
    for(u i=0;i<300000;i++){
        Suffix h{u(g())};
        u l=i%9;
        auto w=(i%8==0?~wide(0):i%8==1?~wide(1):g()) & (l==8?~wide(0):((wide(1)<<(8*l))-1));
        auto v=std::bit_cast<std::array<b,8>>(w);
        for(u j=0;j<l;){
            auto p=1+g()%(l-j);
            if(p==1)h.add(v[j],1);else h.feed(w>>(8*j),p);
            j+=p;
        }
        auto q=mul(u(w>>32),power(4))^u(w);
        assert(h.recover(q,l)==w);
        auto weight=algebra.weight(g()%900000);
        assert(finish(C::cl(weight,value(q)))==finish(C::cl(weight,_mm_cvtsi64_si128(std::bit_cast<i64>(w)))));
        Suffix a{u(g())};auto z=a;
        b c=b(g());u m=g()%256;
        a.add(c,m);for(u j=0;j<m;j++)z.add(c,1);
        assert(a.z==z.z);
    }
    std::cerr<<"300000 random history and product checks including 0, FF, FE and multiplicities\n";
}
struct Cases{
    Input in;Segments g;Weigh w;Hidden h,v;
    Reverse<8,true> eight;
    Reverse<16,true> sixteen;
    Early<2> a;
    Early<4> c;
    Small small;
    wide sums[3][2]{},alt[3][2]{};
    template<u B>void report(u i,u mode,Reverse<B,true>&d,Early<B/4>&r,const Block&z,const Lap&l,const Lap&o,
            const V<Pair>&pairs,const Bytes&side,const Bytes&other){
        d.init(in,g,w,pairs);d.construct(mode==2);
        assert(d.verify(side,z.crc)&&!d.verify(side,z.crc^1));
        if(mode)assert(d.verify(other,z.crc));
        assert(!d.env.output.capacity());
        auto&b=d.book;
        r.init(in,g,w,pairs);r.construct(mode==2);
        assert(r.verify(side,z.crc));if(mode)assert(r.verify(other,z.crc));
        Bytes loan,ref;
        b.render(loan);d.audit(loan);
        auto&original=r.books[0];
        original.render(ref);r.audit(ref);
        assert(loan==ref);
        if constexpr(B==8)assert(b.clones==original.clones&&b.marks==original.marks&&b.fresh==original.fresh);
        auto&u0=d.env.c;
        assert(u0.cloned==r.env.c.cloned&&u0.frames==r.env.c.frames);
        assert(b.clones.size()==original.clones.size());
        sums[mode][B/8-1]+=observe(b,loan,side,l.decoded);
        if(mode)alt[mode][B/8-1]+=observe(b,loan,other,o.decoded);
        small.pack(b,B,4);small.check(b,B,4);
        std::cout<<i<<","<<mode<<","<<B<<","<<u0.frames<<","<<u0.cloned<<","<<u0.depth<<","<<d.bytes()<<","<<r.bytes()
            <<","<<b.fresh.size()<<","<<b.clones.size()<<","<<b.marks.size()<<","<<small.data.size()<<","<<d.obs.sentinel;
        for(auto v:d.obs.def)std::cout<<","<<v;
        for(auto v:d.obs.use)std::cout<<","<<v;
        std::cout<<"\n";
    }
    void run(u i,const Block&z,const Lap&l,const Bytes&other){
        payload::Cursor cur{other,z.start};assert(cur.marker());Block b;b.parse(cur);Lap o;o.trace(b);
        auto real=h.project(z,z.symbol,96,false),change=v.project(b,b.symbol,96,false);
        assert(v.known==h.known&&v.pairs==h.pairs&&z.crc==b.crc);
        for(u mode=0;mode<3;mode++){
            V<Pair> empty;auto&pairs=mode?h.pairs:empty;
            Bytes side=mode?real:Bytes{};
            emit_runs(z.used,mode?h.known:z.symbol,z.p,in);
            g.build(in);w.build(in,g);
            report(i,mode,eight,a,z,l,o,pairs,side,change);
            report(i,mode,sixteen,c,z,l,o,pairs,side,change);
        }
    }
    void end(){
        for(u i=0;i<3;i++)for(u k=0;k<2;k++){
            assert(sums[i][k]*4==2207528678264994632ULL);
            if(i)assert(alt[i][k]*4==12245547841548739912ULL);
            std::cerr<<"mode "<<i<<" width "<<8*(k+1)<<" fold "<<sums[i][k]*4<<" other "<<alt[i][k]*4<<"\n";
        }
    }
};
int main(int argc,char**argv){
    synthetic();if(argc==1)return 0;
    assert(argc==3);Cases s;
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    std::cout<<"i,mode,B,frames,cloned,depth,state,was,fresh,refs,marks,small,collision";
    for(auto p:{"def","use"})for(u i=0;i<18;i++)std::cout<<","<<p<<i;
    std::cout<<"\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){s.run(i,z,l,alt);});
    s.end();
}

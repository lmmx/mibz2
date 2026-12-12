#include "proof.hpp"
#include <chrono>
using namespace proof;
using Clock=std::chrono::steady_clock;
auto now(){return Clock::now();}
wide ns(Clock::time_point x){return std::chrono::duration_cast<std::chrono::nanoseconds>(now()-x).count();}
struct Cases{
    Input in;Segments g;Weigh w;Hidden h,v;
    Early<1,true> many;Early<1> four;Early<2> eight;Early<4> sixteen;
    Small small;
    wide sums[3][4]{},alt[3][4]{};
    template<u K,bool Multi>
    void report(u i,u mode,u q,Early<K,Multi>&d,const Block&z,const Lap&l,const Lap&o,
            const V<Pair>&pairs,const Bytes&side,const Bytes&other,Bytes&reference){
        auto t=now();d.init(in,g,w,pairs);wide init=ns(t);
        t=now();d.construct(mode==2);wide built=ns(t);
        t=now();assert(d.verify(side,z.crc));wide ordered=ns(t);
        if(mode)assert(d.verify(other,z.crc));
        assert(!d.verify(side,z.crc^1));
        assert(!d.env.output.capacity());
        auto&c=d.env.c;
        for(u j=0;j<d.arms;j++){
            auto&b=d.books[j];
            Bytes r;t=now();b.render(r);wide late=ns(t);
            u added=j;
            if(!Multi)added=4*K;
            if(!q&&!j)reference=r;
            else assert(r==reference);
            if(!j){
                d.audit(r);
                sums[mode][q]+=observe(b,r,side,l.decoded);
                if(mode)alt[mode][q]+=observe(b,r,other,o.decoded);
            }
            if(q&&K==1)assert(b.fresh==many.books[4].fresh&&b.marks==many.books[4].marks&&b.clones==many.books[4].clones);
            if(!Multi)assert(b.fresh.size()==c.fresh+d.tinybytes&&b.clones.size()+d.tiny==c.cloned);
            std::cout<<i;
            for(u x:{mode,q,K,added,z.n,d.h,c.fresh,c.cloned,c.frames,c.depth,c.finds,c.steps,d.tiny,
                      d.tinybytes,u(b.fresh.size()),u(b.clones.size()),u(b.marks.size())})std::cout<<'\t'<<x;
            for(wide x:{d.bytes(),d.capacity(),b.bytes(),init,built,ordered,late})std::cout<<'\t'<<x;
            for(u lg=2;lg<=10;lg++){
                small.pack(b,added,lg);small.check(b,added,lg);
                if(lg==2)std::cout<<'\t'<<small.high;
                std::cout<<'\t'<<small.data.size();
            }
            std::cout<<'\n';
        }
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
            Bytes ref;
            report(i,mode,0,many,z,l,o,pairs,side,change,ref);
            report(i,mode,1,four,z,l,o,pairs,side,change,ref);
            report(i,mode,2,eight,z,l,o,pairs,side,change,ref);
            report(i,mode,3,sixteen,z,l,o,pairs,side,change,ref);
        }
    }
    void end(){
        for(u i=0;i<3;i++)for(u k=0;k<4;k++){
            assert(sums[i][k]*4==2207528678264994632ULL);
            if(i)assert(alt[i][k]*4==12245547841548739912ULL);
            std::cerr<<"mode "<<i<<" test "<<k<<" fold "<<sums[i][k]*4<<" other "<<alt[i][k]*4<<"\n";
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);Cases s;
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    std::cout<<"block\tmode\ttest\tchannels\tthreshold\traw\tdecoded\tfresh\tcopies\tframes\tdepth\tfinds\tsteps\tshort\tshortbytes\tseed\trefs\tmarkers\tnew\tcap\tbytes\tinit_ns\tbuild_ns\torder_ns\temit_ns\tgap";
    for(u i=2;i<=10;i++)std::cout<<"\twords"<<i;
    std::cout<<'\n';
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){s.run(i,z,l,alt);});
    s.end();
}

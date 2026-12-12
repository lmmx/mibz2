#include "lazy.hpp"
using namespace lazy;
struct Experiment{
    Input in;Segments g;Weigh weights;Hidden f,q;
    Compiler<true> joint;Early<2> ref;
    Sweep<0,true> seq;
    Sweep<1,true> link;
    Sweep<2,true> stream;
    wide sums[3]{},other[3]{};
    template<u M>void trial(Sweep<M,true>&d,u i,u mode,const Block&z,const V<Pair>&pairs,
                            const Bytes&side,const Bytes&changed,const Bytes&control){
        d.init(in,g,weights,pairs);d.build(mode==2);
        assert(d.verify(side,z.crc));if(mode)assert(d.verify(changed,z.crc));
        assert(!d.verify(side,z.crc^123u));
        assert(d.at==d.h&&d.flushes==d.triggers+d.terms&&d.triggers==d.issued);
        d.audit(ref);
        assert(d.recovered==joint.recovered&&d.folded==joint.folded&&d.issued==joint.issued);
        assert(d.proof==joint.proof&&d.env.p.size()==joint.env.p.size());
        for(u k=0;k<d.env.p.size();k++){
            auto&v=d.env.p[k];auto&p=joint.env.p[k];
            assert(v.cut==p.cut&&v.donor==p.donor);
        }
        assert(d.late.ops==joint.late.ops&&d.late.seed==joint.late.seed);
        Bytes loan;d.late.render(loan);assert(loan==control);
        assert(d.events.empty()&&d.frames.empty()&&!d.ready&&d.head==inf&&d.tail==inf);
        if(M)assert(!d.events.capacity());
        std::cout<<i<<","<<mode<<","<<M;
        for(auto a:{d.env.c.fresh,d.env.c.cloned,d.env.c.depth,d.recovered,d.folded,d.issued,d.terms,d.late.literal(),
              d.words,d.reads,d.high,d.depth,d.peak,u(d.proof.size())})std::cout<<","<<a;
        std::cout<<"\n";
    }
    void block(u i,const Block&z,const Lap&l,const Bytes&alt){
        payload::Cursor cur{alt,z.start};assert(cur.marker());Block y;y.parse(cur);Lap o;o.trace(y);
        auto real=f.project(z,z.symbol,96,false),change=q.project(y,y.symbol,96,false);
        assert(f.known==q.known&&f.pairs==q.pairs&&z.crc==y.crc);
        for(u mode=0;mode<3;mode++){
            Bytes side=mode?real:Bytes{};
            V<Pair> empty;auto&pairs=mode?f.pairs:empty;
            emit_runs(z.used,mode?f.known:z.symbol,z.p,in);
            g.build(in);weights.build(in,g);
            joint.init(in,g,weights,pairs);joint.build(mode==2);
            ref.init(in,g,weights,pairs);ref.construct(mode==2);
            assert(joint.verify(side,z.crc)&&ref.verify(side,z.crc));
            assert(!joint.env.output.capacity());joint.audit(ref);
            Bytes check;joint.late.render(check);ref.audit(check);
            sums[mode]+=observe(ref.books[0],check,side,l.decoded);
            if(mode)other[mode]+=observe(ref.books[0],check,change,o.decoded);
            trial(seq,i,mode,z,pairs,side,change,check);
            trial(link,i,mode,z,pairs,side,change,check);
            trial(stream,i,mode,z,pairs,side,change,check);
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);Experiment t;
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    std::cout<<"block,mode,route,fresh,copies,full_depth,short,long,request,path,literal,product,range,pending,depth,peak,end\n";
    each(argv[1],[&](u j,const Block&z,const Lap&l,const Bytes&){t.block(j,z,l,alt);});
    for(u i=0;i<3;i++){
        assert(t.sums[i]*4==2207528678264994632ULL);
        if(i)assert(t.other[i]*4==12245547841548739912ULL);
        std::cerr<<"mode "<<i<<" fold "<<t.sums[i]*4<<" other "<<t.other[i]*4<<"\n";
    }
}

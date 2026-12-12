#include "unwritten.hpp"
#include <chrono>
using namespace unwritten;
using Clock=std::chrono::steady_clock;
auto now(){return Clock::now();}
wide ns(Clock::time_point x){return std::chrono::duration_cast<std::chrono::nanoseconds>(now()-x).count();}
struct Study{
    Input in;Segments g;Weigh w;Hidden h,j;Verify d;
    wide sums[3]{},altFold[3]{};
    void run(u i,const Block&z,const Lap&l,const Bytes&other){
        payload::Cursor cur{other,z.start};assert(cur.marker());Block a;a.parse(cur);Lap alt;alt.trace(a);
        assert(a.p==z.p&&a.crc==z.crc&&a.end==z.end);
        auto real=h.project(z,z.symbol,96,false);auto change=j.project(a,a.symbol,96,false);
        assert(j.known==h.known&&j.pairs==h.pairs);
        V<Pair> empty;
        u fresh=0,copies=0;
        for(u mode=0;mode<3;mode++){
            auto&pairs=mode?h.pairs:empty;
            Bytes side=mode?real:Bytes{};
            auto t=now();
            emit_runs(z.used,mode?h.known:z.symbol,z.p,in);
            wide runs=ns(t);t=now();
            g.build(in);w.build(in,g);assert(w.valid);
            wide measure=ns(t);t=now();
            d.init(in,g,w,pairs);
            wide init=ns(t);t=now();
            d.construct(mode==2);
            wide build=ns(t);t=now();
            assert(d.verify(side,z.crc));
            wide bind=ns(t);t=now();
            if(mode)assert(d.verify(change,z.crc));
            wide two=ns(t);
            // Independent tests only. A single transposition cuts the
            // one path into two. Also check a damaged block checksum.
            assert(!d.verify(side,z.crc^1));
            for(u k=0;k<side.size();k++){
                side[k]^=1;assert(!d.verify(side,z.crc));side[k]^=1;
            }
            // No byte loan existed before verifying either completion.
            assert(!d.env.output.capacity());
            Bytes loan;t=now();auto&book=d.book;
            book.render(loan);
            wide emit=ns(t);t=now();
            d.audit(loan);wide audit=ns(t);
            sums[mode]+=observe(book,loan,side,l.decoded);
            if(mode)altFold[mode]+=observe(book,loan,change,alt.decoded);
            auto&c=d.env.c;
            if(!mode){fresh=c.fresh;copies=c.cloned;}
            assert(fresh==c.fresh&&copies==c.cloned);
            assert(book.fresh.size()==fresh&&book.clones.size()==copies&&book.seg.size()==side.size()*2+1);
            u last=0,gap=0,longest=0,distance=0,mass=0,edit=0,mark=0;
            for(auto v:book.clones){
                u count=v>>40,h=u(v>>20)&Program::mask,n=v&Program::mask;
                gap=std::max(gap,count-last);
                longest=std::max(longest,n);mass+=count-last;
                while(mark<book.marks.size()&&(book.marks[mark]>>8)<count){
                    auto m=book.marks[mark++]&255;mass+=m;mass--;edit+=m;
                }
                assert(mass>=h+n);distance=std::max(distance,mass-h);
                mass+=n;last=count;
            }
            gap=std::max(gap,u(book.fresh.size())-last);
            std::cout<<i;
            for(u v:{mode,z.n,book.size,u(book.seg.size()),u(book.fresh.size()),u(book.marks.size()),
                u(book.clones.size()),c.frames,c.depth,c.finds,c.steps,gap,longest,distance,edit})std::cout<<'\t'<<v;
            for(wide x:{book.bytes(),book.retained(),d.additional(),d.capacity(),d.env.bytes(),
                  runs,measure,init,build,bind,two,emit,audit})std::cout<<'\t'<<x;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);Study s;
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    std::cout<<"block\tmode\traw\tdecoded\tports\tfresh\tmarked\tcopies\tframes\tdepth\tfinds\tsteps\tmax_gap\tmax_length\tmax_distance\tinside_edits\tpacked\treserved\tadditional\tregs_cap\tenv_cap\truns_ns\tweights_ns\tinit_ns\tbuild_ns\tbind_ns\tother_ns\temit_ns\taudit_ns\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){s.run(i,z,l,alt);});
    for(u m=0;m<3;m++){
        assert(s.sums[m]*4==2207528678264994632ULL);
        if(m)assert(s.altFold[m]*4==12245547841548739912ULL);
        std::cerr<<"mode "<<m<<" fold "<<s.sums[m]*4<<" other "<<s.altFold[m]*4<<"\n";
    }
}

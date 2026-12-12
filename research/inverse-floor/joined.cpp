#include "joined.hpp"
#include <chrono>
using namespace joined;
using Clock=std::chrono::steady_clock;
auto now(){return Clock::now();}
wide ns(Clock::time_point x){return std::chrono::duration_cast<std::chrono::nanoseconds>(now()-x).count();}
struct Trials{
    Early<1> shortword;
    Early<2> longword;
    Compiler<true> joint;Compiler<false> split;
    Input in;Segments g;Weigh weights;Hidden f,q;
    wide sums[3][2]{},other[3][2]{};
    std::ofstream pending;
    template<class T>void save(T x){pending.write((const char*)&x,sizeof(x));assert(pending);}
    template<class T>void vec(const V<T>&v){
        save(u(v.size()));
        if(v.size())pending.write((const char*)v.data(),v.size()*sizeof(T));
        assert(pending);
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
            wide setup[4]{},build[4]{},bind[4]{};
            auto run=[&](u k,auto&engine){
                auto t=now();
                engine.init(in,g,weights,pairs);
                setup[k]=ns(t);t=now();
                if constexpr(requires{engine.construct(false);})engine.construct(mode==2);
                else engine.build(mode==2);
                build[k]=ns(t);t=now();
                assert(engine.verify(side,z.crc));bind[k]=ns(t);
                if(mode)assert(engine.verify(change,z.crc));
                assert(!engine.verify(side,z.crc^123u));
            };
            for(u r=0;r<4;r++)switch((r+i+mode)&3){
                case 0:run(0,shortword);break;
                case 1:run(1,longword);break;
                case 2:run(2,joint);break;
                case 3:run(3,split);break;
            }
            split.audit(longword);joint.audit(longword);
            auto&book=joint.late;
            assert(joint.bytes()==shortword.bytes());
            assert(book.seed==split.late.seed&&book.ops==split.late.ops);
            auto t=now();Bytes placed;book.render(placed);wide emit=ns(t);
            Bytes baseline;
            for(u k=0;k<2;k++){
                auto&prior=k?longword.books[0]:shortword.books[0];
                prior.render(baseline);assert(baseline==placed);
                sums[mode][k]+=observe(prior,placed,side,l.decoded);
                if(mode)other[mode][k]+=observe(prior,placed,change,o.decoded);
            }
            longword.audit(placed);shortword.audit(placed);
            if(!mode){
                save(i);save(z.n);save(book.size);vec(book.seed);vec(book.ops);
            }
            auto&c=joint.env.c;
            std::cout<<i;
            for(auto v:{mode,z.n,book.size,u(book.seg.size()),c.fresh,c.cloned,c.frames,c.depth,
                joint.recovered,joint.folded,joint.issued,u(book.seed.size()),u(book.ops.size())})std::cout<<'\t'<<v;
            for(auto v:{book.bytes(),book.held(),joint.bytes(),emit})std::cout<<'\t'<<v;
            for(u k=0;k<4;k++)std::cout<<'\t'<<setup[k]<<'\t'<<build[k]<<'\t'<<bind[k];
            std::cout<<'\n';
        }
    }
    void end(){
        for(u i=0;i<3;i++)for(u k=0;k<2;k++){
            assert(sums[i][k]*4==2207528678264994632ULL);
            if(i)assert(other[i][k]*4==12245547841548739912ULL);
            std::cerr<<"mode "<<i<<" ref "<<k<<" fold "<<sums[i][k]*4<<" other "<<other[i][k]*4<<"\n";
        }
    }
};
int main(int argc,char**argv){
    assert(argc==4);Trials t;t.pending.open(argv[3],std::ios::binary);assert(t.pending);
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    std::cout<<"block\tmode\traw\tdecoded\tports\tfresh\tcopies\tframes\tdepth\ttiny\tlong\tissued\tseed\twords\tbytes\treserved\tnew\temit";
    for(auto v:{"four","eight","joint","split"})std::cout<<'\t'<<v<<"_init\t"<<v<<"_build\t"<<v<<"_bind";
    std::cout<<'\n';
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){t.test(i,z,l,alt);});
    t.end();
}

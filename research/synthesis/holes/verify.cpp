#include "direct.hpp"
#include <random>
using namespace holes;
template<u Method>void synthetic(){
    Loan<Method,true> q;
    std::mt19937 rng(8192026);
    // Consecutive copies with the same source length, disjoint
    // immediate predecessor chain. Poison all unfinished bytes.
    for(u length:{9,15,16,31,32,63,64,95,96,127,128,159,160,319,2048}){
        u n=length*410+8;
        q.reset(n,1);
        std::fill_n(q.out,n,0xbb);
        Bytes src(length);
        for(u i=0;i<length;i++){src[i]=rng();q.add(i,src[i],1);}
        for(u j=1;j<410;j++){
            u h=j*length;
            q.request(h,wide(Ticket::base(h-length,length))<<32,length);
        }
        q.request(length*410,0x5ab779876522db00ULL,8);q.flush();
        for(u j=0;j<410;++j)
            for(u i=0;i<length;++i)assert(*(q.end-1-j*length-i)==src[i]);
        assert(q.read(length*410,8)==0x5ab779876522db00ULL);
    }
    // A one-byte request overreaches by seven. The very last write
    // can hit precisely the prefix boundary before that overlap.
    using T=Loan<Method,true>;
    for(u gap=0;gap<16;gap++){
        q.reset(T::room+18+gap,1);
        q.add(0,0xad,9);q.request(9,wide(Ticket::base(0,9))<<32,9);
        q.request(18,0xef,1);
        q.add(19,0x44,q.size-19);q.flush();
        for(u k=0;k<q.size;k++)assert(*(q.end-1-k)==(k<18?0xad:k==18?0xef:0x44));
    }
    for(u n=1;n<=12;n++){
        q.reset(n,1);
        for(u j=0;j<n;j++)q.request(j,129+j,1);
        for(u j=0;j<n;j++)assert(*(q.end-1-j)==129+j);
    }
}
struct Experiment{
    Input in;Segments g;Weigh weights;Hidden f,q;
    Compiler<true> joint;
    Direct<0,true> plain;
    Direct<1,true> buffer;
    Direct<2,true> links;
    Direct<3,true> margin;
    wide sums[3]{},other[3]{};
    template<u M>void trial(Direct<M,true>&d,u i,u mode,const Block&z,const V<Pair>&pairs,
                            const Bytes&side,const Bytes&changed,const Bytes&control){
        d.init(in,g,weights,pairs);
        auto &a=d.late;
        std::fill(a.storage.begin(),a.storage.end(),0xd9);
        d.build(mode==2);
        assert(d.verify(side,z.crc));if(mode)assert(d.verify(changed,z.crc));
        assert(!d.verify(side,z.crc^123u));
        assert(d.at==d.h&&d.flushes==d.triggers+d.terms&&d.triggers==d.issued);
        assert(d.recovered==joint.recovered&&d.folded==joint.folded&&d.issued==joint.issued);
        assert(d.proof==joint.proof&&d.env.p.size()==joint.env.p.size());
        for(u k=0;k<d.env.p.size();k++){
            auto&v=d.env.p[k];auto&p=joint.env.p[k];
            assert(v.cut==p.cut&&v.donor==p.donor);
        }
        assert(a.size==control.size()&&!std::memcmp(a.out,control.data(),a.size));
        assert(d.events.empty()&&d.frames.empty()&&!d.ready&&d.head==inf&&d.tail==inf);
        assert(!a.used&&a.pushes+a.direct==d.issued&&a.maxq<=256);
        for(u j=0;j<a.seg.size();j++){
            auto&x=a.seg[j];auto&y=joint.late.seg[j];
            assert(x.at==y.at&&x.n==y.n&&x.next==y.next);
        }
        std::cout<<i<<","<<mode<<","<<M;
        for(auto x:{d.issued,d.terms,d.words,d.reads,a.pushes,a.direct,a.maxq,a.groups,a.flanes,a.hops,
                a.tailfl,a.maxbytes,a.zone})std::cout<<","<<x;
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
            assert(joint.verify(side,z.crc));
            Bytes control;joint.late.render(control);
            Program p;p.seg=joint.late.seg;
            sums[mode]+=observe(p,control,side,l.decoded);
            if(mode)other[mode]+=observe(p,control,change,o.decoded);
            trial(plain,i,mode,z,pairs,side,change,control);
            trial(buffer,i,mode,z,pairs,side,change,control);
            trial(links,i,mode,z,pairs,side,change,control);
            trial(margin,i,mode,z,pairs,side,change,control);
        }
    }
};
int main(int argc,char**argv){
    synthetic<0>();synthetic<1>();synthetic<2>();synthetic<3>();
    std::cerr<<"synthetic ok\n";
    if(argc==1)return 0;
    assert(argc==3);Experiment t;
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    std::cout<<"block,mode,route,request,path,product,range,push,immediate,peak,batch,lanes,patches,cross,maxbytes,tailbytes\n";
    each(argv[1],[&](u j,const Block&z,const Lap&l,const Bytes&){t.block(j,z,l,alt);});
    for(u i=0;i<3;i++){
        assert(t.sums[i]*4==2207528678264994632ULL);
        if(i)assert(t.other[i]*4==12245547841548739912ULL);
        std::cerr<<"mode "<<i<<" fold "<<t.sums[i]*4<<" other "<<t.other[i]*4<<"\n";
    }
}

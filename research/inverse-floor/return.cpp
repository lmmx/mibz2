#include "return.hpp"
#include "room.hpp"
#include <chrono>
using namespace layers;
using CTime=std::chrono::steady_clock;
wide elapsed(CTime::time_point t){return std::chrono::duration_cast<std::chrono::nanoseconds>(CTime::now()-t).count();}
struct ReturnStudy{
    Stream reader;
    Direct accept;
    Bytes out,seen;
    V<u> first;
    wide total=0;
    void check(const Block&z,const Lap&l){
        auto&t=accept.dest;
        u x=z.p,id=t.start[0],crc=~0u,last=256,h=0;
        seen.assign(t.lines.size()*16,0);out.clear();
        first.clear();
        u words=0;
        auto send=[&](b c){out.push_back(c);crc=feed(crc,c);};
        for(u j=0,p=0;j<t.k;j++){
            u i=Rack::link(id),k=(i&~15)+accept.nam.spell(id);
            assert(k<i&&i<seen.size()&&!seen[i]&&seen[k]!=1);
            if(!seen[k])words++;
            seen[i]=1;seen[k]=2;
            auto w=accept.word(id);u d=w>>24;
            assert(1<=d&&d<=3);
            auto anchor=x==z.p||x<reader.low;
            assert(anchor==(i<accept.nam.apages*16));
            if(anchor){
                assert(id==accept.nam.anchor(std::min(x,reader.low)));
                first.push_back(accept.due[std::min(x,reader.low)]);
            }else assert(d==3);
            for(u v=0;v<d;v++){
                assert(l.when[x]==p++);
                x=l.psi[x];b f=b(w);w>>=8;assert(z.l[x]==f);
                if(h==4){
                    while(f--)send(last);
                    last=256;h=0;
                }else{send(f);h=last==f?h+1:1;last=f;}
            }
            id=t.body(id);
            if(j+1==t.k)assert(p==z.n&&id==t.start[0]&&x==z.p);
        }
        assert(accept.head==words&&h!=4&&~crc==z.crc&&out==l.decoded);
        total+=room::consume(out);
    }
    void test(u i,const Block&z,const Lap&l){
        auto runs=from(z);
        auto t=CTime::now();reader.prepare(runs,z.p);auto build=elapsed(t);
        t=CTime::now();reader.draw(accept);auto draw=elapsed(t);
        check(z,l);
        u pieces=0,tiles=0,intervals=0,live=0,memory=0,roots=0;
        V<u> cum={0},names={0},count={0};
        for(auto a:reader.trace){
            tiles+=a.active;pieces+=a.pieces;intervals+=a.intervals;roots+=a.resets;
            live=std::max(live,a.high);
            memory=std::max(memory,(a.active+a.intervals)*u(sizeof(Tile))+4*a.high);
            cum.push_back(pieces);names.push_back(names.back()+a.hits+a.marked);count.push_back(count.back()+a.letters);
        }
        assert(count.back()==z.n&&names.back()==accept.dest.k);
        std::cout<<i;
        auto index=sizeof(RunLF)*reader.idx.tab.size()+sizeof(Dir)*reader.idx.dir.size();
        for(u v:{z.n,u(runs.size()),u(index),accept.nam.acount,accept.dest.k,accept.head,u(accept.dest.lines.size()),
                 u(reader.trace.size()),tiles,pieces,intervals,roots,accept.saved,live,memory})std::cout<<'\t'<<v;
        for(u j:{1u,2u,4u,8u,16u,32u,64u,128u,256u,512u,1024u}){
            u d=*std::max_element(first.begin(),first.begin()+std::min(j,u(first.size())));
            for(u a:{d,count[d],cum[d],names[d]})std::cout<<'\t'<<a;
        }
        std::cout<<'\t'<<build<<'\t'<<draw<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    ReturnStudy s;
    std::cout<<"i\tn\truns\tindex\tanchors\tk\theads\tlines\tlevels\ttiles\tpieces\tintervals\treturns\tordinary\tlive\ttemp";
    for(u j=1;j<=1024;j*=2)for(auto k:{"depth","weight","step","link"})std::cout<<'\t'<<k<<j;
    std::cout<<"\tbuild\tdraw\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){s.test(i,z,l);});
    assert(s.total*4==2207528678264994632ULL);std::cerr<<4*s.total<<'\n';
}

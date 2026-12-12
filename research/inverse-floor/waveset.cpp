#include "waveset.hpp"
#include <chrono>
using namespace waveset;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point a){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-a).count();}
struct Pass{
    Walker w;
    std::ifstream mask;
    std::ofstream programs[2];
    wide sum[2]{};
    void run(u i,const Block&z,const Lap&l){
        u n;mask.read((char*)&n,4);assert(mask&&n==z.n);
        Bytes bits((n+7)/8);mask.read((char*)bits.data(),bits.size());assert(mask);
        auto a=Clock::now();w.base.select(z.l,z.p,bits);auto init=ns(a);
        auto&p=w.base.p;
        for(u d=1;d<=2;d++){
            w.power=d;
            a=Clock::now();w.initial();auto format=ns(a);
            a=Clock::now();auto c=w.repeat(0);auto cost=ns(a);
            a=Clock::now();w.link();auto links=ns(a);
            auto id=w.id;
            for(u j=1;j<3;j++){w.repeat(j);assert(w.id==id);}
            u start[2]{id[z.p],id[p.to(z.p)]};
            u q[2]{start[0],start[1]},x=z.p;
            Bytes raw,out;u count=0,last=256,crc=~0u;
            for(u j=0;j<p.k;j++){
                auto&y=q[j%d];assert(y==id[x]&&y<n);
                auto&line=w.table[y/16];
                auto v=decode(line,y&15,y>>4,1);
                assert(v.d==p.d[x]&&v.high(v.d)==p.spell[x]>>(8*(3-v.d)));
                for(u h=0;h<v.d;h++){
                    auto letter=b(v.word>>16);v.word<<=8;raw.push_back(letter);
                    if(count==4){
                        for(u m=0;m<letter;m++){out.push_back(b(last));crc=feed(crc,b(last));}
                        count=0;last=256;
                    }else{
                        out.push_back(letter);crc=feed(crc,letter);
                        count=letter==last?count+1:1;last=letter;
                    }
                }
                y=line.a[y&15]&0x3fffffff;x=p.to(x);
            }
            for(u j=0;j<d;j++)assert(q[j]==start[(p.k+j)%d]);
            assert(z.p==x&&raw==l.raw&&out==l.decoded&&count!=4&&~crc==z.crc);
            sum[d-1]+=consume(out);
            auto&f=programs[d-1];u head[]{i,n,start[0],start[1],p.k,z.crc};
            f.write((const char*)head,sizeof(head));
            f.write((const char*)w.table.data(),64*p.L);assert(f);
            std::cout<<i;
            for(u v:{n,p.k,d,w.active,w.visits,u(w.parts.size())})std::cout<<'\t'<<v;
            for(u j=0;j<7;j++)std::cout<<'\t'<<(j<c.size()?c[j]:0);
            for(auto t:{init,format,cost,links})std::cout<<'\t'<<t;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==5);Pass q;q.mask.open(argv[2],std::ios::binary);
    for(u j=0;j<2;j++)q.programs[j].open(argv[3+j],std::ios::binary);
    std::cout<<"i\tn\tk\tpower\tactive\tvisits\tgroups\tc1\tc2\tc3\tc4\tc5\tc6\tc7\tinit\tformat\tsettle\tlinks\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){q.run(i,z,l);});
    assert(q.mask.peek()==EOF);
    for(auto x:q.sum){assert(x*4==2207528678264994632ULL);std::cerr<<"fold "<<x*4<<'\n';}
}

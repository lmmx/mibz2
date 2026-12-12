#include "joinwords.hpp"
#include "room.hpp"
using namespace fitted;
struct Test {
    Build maker;
    Route d;
    Linked reference,answer;
    Construction run;
    Bytes decoded;
    std::ofstream f;
    wide total[5]{};
    void verify(const Block&z,const Lap&l){
        auto&v=answer;
        for(u j=1;j+1<v.ends.size();j++){
            auto a=v.pool.begin()+v.ends[j-1],b=v.pool.begin()+v.ends[j],c=v.pool.begin()+v.ends[j+1];
            assert(std::lexicographical_compare(a,b,b,c));
        }
        for(u x=0;x<v.edge.size();x++){
            auto e=v.edge[x];u j=e>>16,y=x;
            for(u k=v.ends[j];k<v.ends[j+1];k++){
                y=l.psi[y];assert(z.l[y]==v.pool[k]);
                if(k+1<v.ends[j+1])assert(y>=v.edge.size());
            }
            assert(y==(e&65535)&&y<v.edge.size());
            if(x&&v.edge[x-1]>>16==j)assert((v.edge[x-1]&65535)<y);
        }
        decoded.clear();u crc=~0u,a=256,h=0,raw=0;
        auto put=[&](b f){decoded.push_back(f);crc=feed(crc,f);};
        v.emit([&](b c){
            assert(l.raw[raw++]==c);
            if(h==4){
                while(c--)put(a);
                a=256;h=0;
            }else{
                put(c);h=c==a?h+1:1;a=c;
            }
        });
        assert(raw==z.n&&h!=4&&~crc==z.crc&&decoded==l.decoded);
    }
    void block(u i,const Block&z,const Lap&l){
        auto r=from(z);
        for(u h:{1u,2u,4u,8u,16u}){
            maker.form(r,z.p,h,d);
            auto t=Clock::now();run.project(d,maker.a,answer);auto elapsed=ticks(t);
            if(h==1){reference=answer;answer.save(f,i,z.n,z.crc);}
            else assert(reference==answer);
            verify(z,l);
            total[std::countr_zero(h)]+=room::consume(decoded);
            std::cout<<i;
            for(u v:{h,z.n,maker.a,u(d.end.size()-1),u(d.spell.size()),run.raw,run.repeated,run.extra,
                       run.fan,run.alive,run.longest,u(answer.ends.size()-1),u(answer.pool.size()),answer.skip,answer.start})
                std::cout<<'\t'<<v;
            auto&w=maker.work;
            std::cout<<'\t'<<w.init<<'\t'<<w.claim<<'\t'<<w.link<<'\t'<<elapsed<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    Test t;t.f.open(argv[2],std::ios::binary);
    std::cout<<"i\th\tn\ta\tentries\tpool\traw\trepeated\textra\tfan\talive\tmax\twords\tfull\tskip\tstart\tinit\tclaim\tlink\tjoin\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){t.block(i,z,l);});
    for(wide x:t.total){assert(x*4==2207528678264994632ULL);std::cerr<<4*x<<'\n';}
}

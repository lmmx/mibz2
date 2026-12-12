#include "confluent.hpp"
#include "room.hpp"
using namespace confluent;
struct Test{
    Route d;
    Build build;
    Bytes seen,decoded;
    V<u> rawrank;
    wide fold[5]{};
    void check(const Block&z,const Lap&l){
        auto&k=build.keep;
        rawrank.clear();seen.assign(d.direct.size(),0);
        for(u x=0;x<z.n;x++)if(k.test(x)){
            assert(rawrank.size()==k.rank(x));rawrank.push_back(x);
        }
        assert(rawrank.size()==d.direct.size());
        u j=d.origin;assert(j<d.direct.size());
        auto opener=d.direct[j];
        if(d.skip)assert(opener>=Route::terminal&&d.skip<d.letters(opener));
        u where=l.when[rawrank[j]],n=0;
        assert(where==(z.n-d.skip)%z.n);
        for(u step=0;step<d.direct.size();step++){
            assert(j<rawrank.size()&&!seen[j]++);
            auto x=rawrank[j];u v=d.direct[j];
            auto letter=[&](b c){
                assert(l.when[x]==where&&c==l.raw[where]);
                x=l.psi[x];n++;if(++where==z.n)where=0;
            };
            if(v>=Route::terminal){
                auto m=d.tag(v);
                for(u q=d.end[m];q<d.end[m+1];q++){
                    if(q!=d.end[m])assert(!k.test(x));
                    letter(d.spell[q]);
                }
                assert(x<build.a);
            }else{
                letter(b(v>>20));assert(x>=build.a);
            }
            j=d.next(v);assert(j<rawrank.size()&&x==rawrank[j]);
        }
        assert(n==z.n&&j==d.origin);
        u last=256,h=0,crc=~0u,r=0;
        decoded.clear();
        auto send=[&](b c){decoded.push_back(c);crc=feed(crc,c);};
        d.expand([&](b f){
            assert(l.raw[r++]==f);
            if(h==4){
                while(f--)send(last);
                h=0;last=256;
            }else{
                send(f);h=f==last?h+1:1;last=f;
            }
        });
        assert(h!=4&&r==z.n&&~crc==z.crc&&decoded==l.decoded);
    }
    void one(u i,const Block&z,const Lap&l){
        auto runs=from(z);
        for(u h:{1u,2u,4u,8u,16u}){
            build.form(runs,z.p,h,d);
            check(z,l);
            fold[std::countr_zero(h)]+=room::consume(decoded);
            auto&w=build.work;
            std::cout<<i;
            for(u k:{h,w.n,w.a,w.occ,w.steps,w.levels,w.entries,w.unary,w.unary_mass,w.branch,w.unordered,w.rearrange,w.exception,w.tokens,w.pool_items,w.lit,
                   w.mixed,w.stopped,w.completed,w.dense_pieces,w.dense_skips,w.peak_tasks,w.max_depth,w.init_bytes,w.reserved,d.skip})std::cout<<'\t'<<k;
            for(wide k:{w.init,w.claim,w.link})std::cout<<'\t'<<k;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);Test t;
    std::cout<<"i\th\tn\ta\tocc\tsteps\tlevels\tentries\tunary\tunary_mass\tbranch\tunordered\trearrange\texception\ttokens\tpool\tlit\tmixed\tstopped\tcompleted\tdense_pieces\tdense_skips\tpeak\tdepth\tbytes\treserved\tskip\tinit\tclaim\tlink\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){t.one(i,z,l);});
    for(wide v:t.fold){std::cerr<<v*4<<'\n';assert(v*4==2207528678264994632ULL);}
}

#include "countsets.hpp"
using namespace countsets;
struct Test {
    Cyclic pred;
    Index idx;
    std::array<u,256> raw{},cnt{},hits{};
    void run(u i,const Block&z,const Lap&l){
        auto r=from(z);
        auto t=Clock::now();pred.fill(r);auto elapsed=ticks(t);
        auto p=pred.profile();
        idx.set(r);
        auto lf=[&](u x){return x+idx.tab[idx.locate(x)].add;};
        u close=0,before=0,final=0,desc=0,station=0,steps=0;
        auto a=(z.n+39)/40;
        for(u y:pred.d){
            u x=y;
            auto c=pred.letter(y);bool wrap=false;
            cnt[c]++;hits[c]+=l.when[y]>=4;
            for(u j=0;j<4;j++){
                if(x==z.p)wrap=true;
                x=lf(x);
                close+=pred.has(x);
            }
            assert(wrap==(l.when[y]<4));
            before+=wrap;final+=y==z.p;
            x=y;
            while(x>=a){x=lf(x);steps++;}
            station+=x==y;
            desc+=z.l[y]>c;
        }
        auto sorted=pred.d;
        auto t2=Clock::now();
        pred.d.erase(std::remove_if(pred.d.begin(),pred.d.end(),[&](u x){
            for(u j=0;j<4;j++){if(x==z.p)return true;x=lf(x);}
            return false;
        }),pred.d.end());
        auto clean_ns=ticks(t2);
        auto clean=pred.profile();
        u events=0,h=0,b=256,d=0;
        for(u x=z.p,k=0;k<z.n;k++){
            u y=l.psi[x],c=z.l[y];
            raw[c]++;
            assert(pred.has(x)==(h==4));
            if(k<4&&std::binary_search(sorted.begin(),sorted.end(),x))d++;
            if(h==4){events++;h=0;b=256;}
            else{h=c==b?h+1:1;b=c;}
            x=y;
        }
        assert(h!=4&&d==before&&events+before==sorted.size());
        std::cout<<i;
        for(u v:{z.n,a,u(sorted.size()),p.prefix,p.end,p.holes,p.ranges,p.hist,p.mixed,p.exceptions,close,before,final,desc,station,steps,events,
                  clean.prefix,clean.end,clean.holes,clean.ranges,clean.hist,clean.mixed,clean.exceptions})std::cout<<'\t'<<v;
        std::cout<<'\t'<<elapsed<<'\t'<<clean_ns<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);Test t;
    std::cout<<"i\tn\ta\tcyc\tstart\tend\tholes\tranges\thist\tmixed\texceptions\tclose\tbefore\tfinal\tdesc\tfirst\tsteps\tevents\tprefix\tstop\tgaps\truns\tclasses\tconflict\tmiss\tfromruns\tclean\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){t.run(i,z,l);});
    std::cerr<<"letter raw_count cyclic_count actual_count\n";
    for(u i=0;i<256;i++)if(t.raw[i])std::cerr<<i<<' '<<t.raw[i]<<' '<<t.cnt[i]<<' '<<t.hits[i]<<'\n';
}

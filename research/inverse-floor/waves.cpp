#include "inherit.hpp"
using namespace inherit;
struct Waves:FromRanks{
    Paths pr;Phase p;
    V<u> loc,dep,arrive,route,tmp;
    V<u> seen;
    void priced(u i,u mode,bool space){
        auto&h=pr.kept;h.n=h.offers=0;h.rows.clear();
        auto&t=mode>=4?arrive:mode?dep:tmp;
        u na=0,names=0,lines=0,slots=0;
        Rack deck(4);loc.resize(k);
        bool last=false;
        auto end=[&](){
            if(space){
                if(deck.total){names+=deck.total;lines+=deck.f+1;deck=Rack(4);}
            }else{lines+=(slots+15)/16;slots=0;}
        };
        for(u j:t){
            auto x=rows[j];bool reset=dist[x]==0;
            if(reset&&mode==2&&space){
                loc[j]=na++/8;lines=(na+7)/8;names++;
                continue;
            }
            if(mode==5&&reset!=last)end();
            last=reset;
            if(space){
                auto id=deck.add(token[x]).code;loc[j]=lines+Rack::link(id)/16;
            }else loc[j]=lines+slots++/16;
        }
        end();
        h.lines=lines;
        for(auto x:route)h.see(loc[x],true);
        u f=pr.optimal(h,512),g=pr.optimal(h,4096);
        std::cout<<i;
        for(u v:{mode,u(space),k,names,lines,f,g,4*k+8*f+24*g})std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
    void run(u i,const Block&z,const Lap&l){
        p.read(z,l);make(p.rank,p.raw,(z.n+39)/40,0);
        dep.resize(k);arrive.resize(k);route.clear();tmp.resize(k);
        std::iota(tmp.begin(),tmp.end(),0u);
        auto arrival=[&](u x){return dist[rows[src[x]]]+(token[rows[x]]>>24);};
        u max=*std::max_element(dist.begin(),dist.end())+1;
        auto sorted=[&](V<u>&v,auto layer){
            seen.assign(max+1,0);for(u j:tmp)++seen[layer(j)];
            std::exclusive_scan(seen.begin(),seen.end(),seen.begin(),0u);
            for(u j:tmp)v[seen[layer(j)]++]=j;
        };
        sorted(dep,[&](u j){return dist[rows[j]];});
        sorted(arrive,arrival);
        for(u r=0,x=s.entry;r<k;r++,x=src[x]){
            assert(!r||x!=s.entry);route.push_back(x);
            if(auto d=dist[rows[x]])assert(d==arrival(x));
        }
        for(u m=0;m<6;m++){
            if(m==3){
                u j=0;for(auto x:arrive)if(!dist[rows[x]])dep[j++]=x;
                assert(j==low+u(z.p>=low));
            }
            for(u a=0;a<2;a++)priced(i,m,a);
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);Waves h;
    std::cout<<"i\tmode\tdata\tk\theads\tlines\tm1\tm2\twork\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){h.run(i,z,l);});
}

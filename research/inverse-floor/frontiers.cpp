#include "rootline.hpp"
using namespace rooted;
struct Span {u lo,hi;};
struct Totals{
    u lvl=0,visits=0,translated=0,clipped=0,merged=0,peak=0,source=0;
};
struct Frontiers{
    using Bucket=V<Span>;
    V<Bucket> bank=V<Bucket>(256);
    Bucket live;
    V<u> end,lf,depth;
    Bytes previous;
    Constructor c;
    Totals count(const Bytes&l,bool join){
        Totals t;
        live={{0,c.low}};
        if(c.origin==c.low)live[0].hi++;
        if(c.origin>c.low)live.push_back({c.origin,c.origin+1});
        depth.assign(c.n,~0u);
        while(!live.empty()){
            t.visits+=live.size();t.peak=std::max(t.peak,u(live.size()));
            for(auto r:live){
                for(auto v=r.lo;v<r.hi;){
                    auto h=std::min(r.hi,end[v]);
                    auto a=lf[v],b=a+(h-v);
                    auto&g=bank[l[v]];
                    auto append=[&](u x,u y){
                        if(x>=y)return;
                        assert(!c.anchor(x)&&!c.anchor(y-1));
                        t.clipped++;
                        if(!g.empty()){
                            assert(g.back().hi<=x);
                            if(join&&g.back().hi==x){g.back().hi=y;t.merged++;return;}
                        }
                        g.push_back({x,y});
                    };
                    u x=std::max(a,c.low);
                    append(x,std::min(b,c.origin));
                    append(std::max(x,c.origin+1),b);
                    t.translated++;t.source+=h-v;
                    // Oracle-free check of the traversal itself.
                    for(u i=v;i<h;i++){
                        assert(depth[i]==~0u&&lf[i]==a+i-v);
                        depth[i]=t.lvl;
                    }
                    v=h;
                }
            }
            live.clear();
            for(auto&v:bank)if(!v.empty()){
                for(auto r:v){
                    if(!live.empty()){
                        assert(live.back().hi<=r.lo);
                        if(join&&live.back().hi==r.lo){
                            t.merged++;live.back().hi=r.hi;continue;
                        }
                    }
                    live.push_back(r);
                }
                v.clear();
            }
            t.lvl++;
        }
        assert(t.source==c.n);
        return t;
    }
    void run(u i,const Block&z){
        c.load(z.l,z.p);lf.resize(c.n);end.resize(c.n);
        for(auto r:z.runs)for(u j=r.x;j<r.x+r.w;j++){
            lf[j]=c.row[j].link&0xfffff;end[j]=r.x+r.w;
        }
        c.discover();
        auto a=count(z.l,false);auto d=depth;
        auto b=count(z.l,true);
        assert(d==depth&&a.lvl==b.lvl);
        u col=1,selected=1,nz=0,minus=0,delta=1,reset=0,forward=0,moved=0,sameD=1,sameL=1,sameC=1,sameM=1;
        previous.resize(c.n);
        for(u y=0;y<c.n;y++){
            previous[y]=d[y]%3;
            assert((d[y]==0)==c.anchor(y));
            assert((previous[y]==0)==(c.row[y].other!=0));
            auto x=lf[y];assert(d[x]==(c.anchor(x)?0:d[y]+1));
        }
        auto diff=[&](u y){return (u(previous[y])+3-previous[y-1])%3;};
        for(u y=1;y<c.n;y++){
            u v=diff(y);bool eq=previous[y]==previous[y-1],hit=(!previous[y])==(!previous[y-1]);
            bool same=z.l[y]==z.l[y-1];
            sameD+=d[y]!=d[y-1];sameL+=!same||d[y]!=d[y-1];sameC+=!same||!eq;sameM+=!same||!hit;
            col+=!eq;selected+=!hit;
            nz+=v!=0;minus+=v==2;
            if(y>1)delta+=diff(y-1)!=v;
            auto x=lf[y];if(same){
                assert(lf[y-1]+1==x);
                if(c.anchor(x-1)||c.anchor(x)){
                    reset++;if(c.anchor(x-1)&&c.anchor(x))assert(!diff(x));
                }else{
                    assert(diff(x)==v);
                    forward++;moved+=v!=0;
                }
            }
        }
        assert(b.visits==sameD&&b.translated==sameL);
        std::cout<<i;
        for(u v:{c.n,c.k,u(z.runs.size()),a.lvl,a.visits,a.translated,a.peak,b.visits,b.translated,b.merged,b.peak,
                 col,selected,nz,minus,delta,reset,forward,moved,sameC,sameM})std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);Frontiers f;
    std::cout<<"i\tn\tk\truns\tlevels\tvisits\tpieces\tpeak\tdepth\tbydepth\tmerges\tmaxactive\tcolour\tmask\tnz\tnegative\tdelta\treset\tforward\tmoved\tbycolour\tbymask\n";
    each(argv[1],[&](u i,const Block&z,const Lap&,const Bytes&){f.run(i,z);});
}

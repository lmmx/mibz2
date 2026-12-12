#include "hyper.hpp"
namespace groupcuts{
struct Combined{
    Engine d;
    Limit g;
    Index idx;
    Widths w;
    void measure(u i,const Block&z,const Lap&l,u a,bool tiny){
        idx.set(from(z));g.split(idx,a,1,w);
        for(u unit:{2u,4u}){
            u split=unit==2?1:7,run=unit==2?5:48;
            d.build(z,l,w,a,unit,split,run);
            auto t=d.solve(1);d.check(z,l,w,t);
            if(tiny){
                u best=~0u;
                for(u b=0;b<(1u<<(z.n-a));b++){
                    auto on=[&](u x){return x<a||((b>>(x-a))&1);};
                    bool legal=true;
                    u jumps=0,mix=0,loss=0;
                    for(u x=a;x<z.n;x++){
                        if(on(x))legal&=w.budget[x]>1&&on(l.psi[x]);
                        else loss+=w.budget[x]>1;
                        jumps+=x>a&&z.l[x]==z.l[x-1]&&on(x)!=on(x-1);
                    }
                    if(!legal)continue;
                    for(auto r:z.runs){
                        bool lit=false,dead=false;
                        for(u x=std::max(a,r.x);x<r.x+r.w;x++){
                            if(on(x))lit=true;
                            else dead=true;
                        }
                        mix+=lit&&dead;
                    }
                    best=std::min(best,run*mix+split*jumps+unit*loss);
                }
                assert(best==t.bound);continue;
            }
            std::cout<<i;
            for(u v:{unit,split,run,d.k+a,t.loss,t.mixed,t.cuts,t.bound,t.phases,t.max})std::cout<<'\t'<<v;
            std::cout<<'\t'<<t.touched<<'\n';
        }
    }
    void exhaust(){
        Block z;Lap l;u total=0;
        for(u k:{2u,3u})for(u n=1,limit=k;n<=(k==2?11u:7u);n++,limit*=k){
            z.n=n;z.l.resize(n);l.psi.resize(n);
            for(u t=0;t<limit;t++){
                z.runs.clear();
                for(u x=0,b=t;x<n;x++,b/=k){
                    z.l[x]=b%k;
                    if(!x||z.l[x-1]!=z.l[x])z.runs.push_back({x,1,0});
                    else z.runs.back().w++;
                }
                for(u c=0,i=0;c<k;c++)for(u x=0;x<n;x++)if(z.l[x]==c)l.psi[i++]=x;
                u len=1;for(u y=l.psi[0];y;y=l.psi[y])len++;
                if(len!=n)continue;
                for(u a=1;a<=n;a++){measure(0,z,l,a,true);total+=2;}
            }
        }
        std::cerr<<total<<" joint cut exhaustive checks\n";
    }
};
}
int main(int argc,char**argv){
    assert(argc==3);groupcuts::Combined t;unsigned lane=std::atoi(argv[2]);
    if(lane==1)t.exhaust();
    std::cout<<"i\tunit\tboundary\trun\tstart\tloss\tmixed\tcuts\tbound\trounds\tdeep\tvisited\n";
    payload::each(argv[1],[&](auto i,const auto&z,const auto&l,const auto&){if(i%3+1==lane)t.measure(i,z,l,(z.n+39)/40,false);});
}

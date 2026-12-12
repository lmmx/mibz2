#include "membrane.hpp"
using namespace membrane;
struct CaseStudy {
    Dual d;Widths w;Limit g;Index idx;
    void test(u i,const Block&z,const V<u>&psi,u a,bool tiny){
        auto r=from(z);idx.set(r);
        g.split(idx,a,1,w);
        for(u h=1;h<=8;h*=tiny?2:8){
            d.load(w,h,z.l,psi,a);
            for(u p=1;p<=128;p*=2){
                auto v=d.solve(p);d.verify(w,h,z.l,psi,v);
                if(p==1)assert(v.removed==0&&v.cost==d.sources.size());
                if(tiny){
                    u best=~0u,inter=~0u;
                    for(u pattern=0;pattern<(1u<<(z.n-a));pattern++){
                        u bad=0,cuts=0,loss=0,deleted=0;
                        auto live=[&](u x){return x<a||((pattern>>(x-a))&1);};
                        for(u x=a;x<z.n;x++){
                            if(live(x))bad+=w.budget[x]<=h||!live(psi[x]);
                            else if(w.budget[x]>h){loss++;deleted|=1u<<x;}
                            cuts+=x>a&&z.l[x]==z.l[x-1]&&live(x)!=live(x-1);
                        }
                        if(bad)continue;
                        u score=loss+cuts*p;
                        if(score<best){best=score;inter=deleted;}
                        else if(score==best)inter&=deleted;
                    }
                    assert(best==v.cost);
                    for(u x=a;x<z.n;x++)assert(bool((inter>>x)&1)==bool(d.row[x].depth));
                    continue;
                }
                std::cout<<i;
                for(u k:{z.n,a,h,p,d.full,u(d.sources.size()),v.count,v.cuts,v.removed,v.cost,v.rounds,v.deep})std::cout<<'\t'<<k;
                std::cout<<'\t'<<v.visited<<'\n';
            }
        }
    }
    void tiny(){
        u count=0;
        Block z;
        for(u k:{2u,3u})for(u n=1,max=k;n<=(k==2?10u:7u);n++,max*=k){
            z.n=n;z.l.resize(n);
            V<u> psi(n);
            for(u x=0;x<max;x++){
                u cur=0;
                for(u j=0,p=x;j<n;j++,p/=k){
                    z.l[j]=b(p%k);
                    if(!j||z.l[j]!=z.l[j-1])cur++;
                }
                u prev=0;z.runs.clear();
                for(u j=1;j<=n;j++)if(j==n||z.l[j]!=z.l[j-1]){
                    z.runs.push_back({prev,j-prev,0});prev=j;
                }
                assert(cur==z.runs.size());
                for(u i=0,q=0;i<k;i++)for(u j=0;j<n;j++)if(z.l[j]==i)psi[q++]=j;
                u size=1;for(u j=psi[0];j;j=psi[j])size++;
                if(size!=n)continue;
                for(u a=1;a<=n;a++){test(0,z,psi,a,true);count+=32;}
            }
        }
        std::cerr<<count<<" small exact objectives and intersections of optimal deletion sets\n";
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    CaseStudy t;
    u modulus=std::atoi(argv[2]);
    if(!modulus)t.tiny();
    std::cout<<"i\tn\ta\th\tp\tstart\tsplits\tlive\tcuts\tremoved\tdual\twaves\tdeep\tvisited\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        if((i%3)+1==modulus)t.test(i,z,l.psi,(z.n+39)/40,false);
    });
}

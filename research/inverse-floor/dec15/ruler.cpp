// Compressed input -> reference return map -> local sparse classifier. No cyclic order used by census().
#include "../payload.hpp"
#include <set>
#include <map>
using namespace payload;
using Hat=std::pair<u,u>;  // retained rank and offset
struct Graph {
    V<u> h,next,begin; // offset into spelling pool
    Bytes pool;
    u m,n,root;
    struct Band{u l,r;};
    V<Band> bands;
    std::array<V<u>,256> q;
    void build(const Block&z,const Lap&l,u limit){
        n=z.n;
        V<u> rho(n,inf);m=0;
        for(auto r:z.runs)
            for(u x=r.x;x<r.x+r.w;++x)if(r.w<=limit||x==z.p)rho[x]=m++;
        root=rho[z.p];assert(root!=inf);next.resize(m);
        // This reference grants no data about visitation order to census.
        for(u i=0;i<n;i++)if(rho[i]!=inf){
            u x=i;
            auto start=pool.size();
            begin.push_back(start);
            do{x=l.psi[x];pool.push_back(z.l[x]);}while(rho[x]==inf);
            next[rho[i]]=rho[x];q[z.l[x]].push_back(rho[i]);
        }
        begin.push_back(pool.size());assert(pool.size()==z.n);
        for(u i=0;i<m;){
            u j=i+1;
            while(j<m&&size(i)==size(j)&&next[j]>next[j-1]&&
                  !memcmp(ptr(i),ptr(j),size(i)))j++;
            bands.push_back({i,j});i=j;
        }
        for(auto&v:q)std::sort(v.begin(),v.end(),[&](u x,u y){return next[x]<next[y];});
    }
    u size(u i)const{return begin[i+1]-begin[i];}
    const b* ptr(u i)const{return pool.data()+begin[i];}
    u at(u i,u j)const{return ptr(i)[j];}
};
struct Test {
    Graph g;
    u probes=0,jumps=0,same=0,interior=0,quart=0,cross=0,tails=0,heavy=0,ss=0;
    u hit[6]{},hitsize[6]{},qs[6]{};
    struct Mark {u key,x,j,a,c;};
    V<Mark> marks;
    // Prefix b^k only. Equivalent alphabet characters form an interval.
    int cmp(u x,int a,u k){
        while(1){
            probes++;
            u d=g.size(x);
            for(u j=0;j<d&&k;j++,k--)if(g.at(x,j)!=u(a))return int(g.at(x,j))-a;
            if(!k)return 0;
            jumps++;x=g.next[x];
        }
    }
    using Range=std::pair<u,u>;
    Range narrow(Range r,int a,u k){
        auto [lo,hi]=r;
        auto split=[&](u l,u h,int key){
            while(l<h){
                u mid=(l+h)/2;
                if(cmp(mid,a,k)<key)l=mid+1;else h=mid;
            }
            return l;
        };
        u l=split(lo,hi,0);
        return {l,split(l,hi,1)};
    }
    // Acquire one candidate at offset i after the command's start.
    void add(u x,u i,u a,u orig){
        auto first=x;
        while(i>=g.size(x)){i-=g.size(x);x=g.next[x];}
        marks.push_back({first,x,i,a,g.at(x,i)});
        hit[orig]++;hitsize[orig]+=g.size(x);
    }
    void census(){
        std::array<std::array<Range,4>,256> r{};
        for(u a=0;a<256;a++)if(!g.q[a].empty()){
            r[a][0]={0,g.m};
            for(u k=1;k<=3;k++)r[a][k]=narrow(r[a][k-1],a,k);
            auto&v=g.q[a];
            auto bound=[&](u y){return std::lower_bound(v.begin(),v.end(),y,[&](u x,u u2){return g.next[x]<u2;});};
            for(u k=1;k<=3;k++)qs[k]+=bound(r[a][k].second)-bound(r[a][k].first);
            // Only the final letter in a command participates to the left of this seam.
            auto end=bound(r[a][3].second);
            for(auto it=bound(r[a][3].first);it!=end;++it)add(g.next[*it],3,a,1);
        }
        for(auto [l,h]:g.bands){
            auto s=g.ptr(l);auto d=g.size(l);same+=d;
            if(d<2)continue;
            ss+=d;
            u j=1;while(j<std::min(d,4u)&&s[d-j-1]==s[d-1])j++;
            if(j>1)tails++;
            // All wholly interior hits with a real count in this word.
            for(u t=0;t+4<d;t++)if(s[t]==s[t+1]&&s[t]==s[t+2]&&s[t]==s[t+3]){
                interior++;
                for(u x=l;x<h;x++)add(x,t+4,s[t],5);
            }
            for(u t=2;t<=j;t++){
                u a=s[d-1];
                auto [lo,hi]=r[a][4-t];
                auto bound=[&](u v){
                    auto it=g.next.begin();
                    return std::lower_bound(it+l,it+h,v)-it;
                };
                auto end=bound(hi);
                for(u x=bound(lo);x<end;x++)add(g.next[x],4-t,a,t);
            }
        }
    }
    void check(u id,const Block&z,const Lap&lap){
        g.build(z,lap,16);
        census();
        V<u> pos(g.m);
        u x=g.root,j=0;
        for(u i=0;i<g.m;i++){
            pos[x]=j;j+=g.size(x);x=g.next[x];
        }
        assert(j==g.n&&x==g.root);
        std::map<u,Mark> full;
        for(auto m:marks){
            u p=pos[m.x]+m.j;
            assert(!full.count(p));
            full.emplace(p,m);
            assert(lap.raw[p]==m.c);
        }
        u count=0,prev=257,hits=0,distinct=0,zero=0,zerofirst=0,zerosingle=0,allfirst=0,allsingle=0;
        std::array<u,256> cv{},all{},ch{};
        std::set<u> labels;
        for(u i=0;i<g.n;++i){
            b a=lap.raw[i];
            bool cyc=true;
            for(u t=1;t<=4;t++)cyc&=lap.raw[(i+g.n*4-t)%g.n]==lap.raw[(i+g.n*4-1)%g.n];
            assert(cyc==bool(full.count(i)));
            if(count==4){
                hits++;
                auto m=full.at(i);assert(m.a==prev);
                cv[a]++;ch[a]|=1u<<(prev%32);labels.insert(a);
                zero+=!a;zerofirst+=!a&&!m.j;zerosingle+=!a&&g.size(m.x)==1;allfirst+=!m.j;allsingle+=g.size(m.x)==1;
                count=0;prev=257;
            }else{count=a==prev?count+1:1;prev=a;}
            all[a]++;
        }
        u impure=0,poly=0;
        for(auto a:labels){distinct++;impure+=all[a]!=cv[a]?cv[a]:0;poly+=a&&(ch[a]&(ch[a]-1))?cv[a]:0;}
        std::cout<<id;
        for(u v:{g.n,g.m,u(g.bands.size()),same,ss,probes,jumps,qs[1],qs[2],qs[3],tails,interior,hit[1],hit[2],hit[3],hit[4],hit[5],hits,zero,zerofirst,zerosingle,allfirst,allsingle,distinct,impure,poly})
            std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
};
#ifndef RULER_TEST
int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"i\tn\tm\tbands\tbandbytes\tnonsingle\treads\tdependent\tq1\tq2\tq3\ttails\tinterior\tj1\tj2\tj3\tj4\tj5\taccepted\tzero\tzero_at_head\tzero_single\tcount_at_head\tcount_single\tlabels\tmixed\tpoly_lower\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){Test().check(i,z,l);});
}
#endif

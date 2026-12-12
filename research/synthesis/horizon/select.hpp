#pragma once
#include "stable.hpp"
namespace stable {
struct Cut {
    struct Arc {int v,next,w;};
    int src,sink,n;
    vector<int> head,dist,edge,q;
    vector<Arc> a;
    explicit Cut(int k):src(k),sink(k+1),n(k+2),head(n,-1),dist(n),q(n){}
    void add(int i,int j,int w){
        if(i==j)return;
        int id=a.size();a.push_back({j,head[i],w});a.push_back({i,head[j],0});head[i]=id;head[j]=id+1;
    }
    bool layers(){
        fill(dist.begin(),dist.end(),-1);
        dist[src]=0;q[0]=src;int end=1;
        for(int j=0;j<end;j++){
            int i=q[j];
            for(int p=head[i];p>=0;p=a[p].next){
                auto t=a[p];
                if(t.w>0&&dist[t.v]<0){q[end++]=t.v;dist[t.v]=dist[i]+1;}
            }
        }
        return dist[sink]>=0;
    }
    int send(int i,int left){
        if(i==sink)return left;
        for(int& p=edge[i];p>=0;p=a[p].next){
            auto& t=a[p];
            if(!t.w||dist[t.v]!=dist[i]+1)continue;
            int d=send(t.v,min(left,t.w));
            if(d){
                t.w-=d;a[p^1].w+=d;
                return d;
            }
        }
        return 0;
    }
    int solve(){
        int r=0;
        while(layers()){
            edge=head;
            while(int d=send(src,INT_MAX))r+=d;
        }
        return r;
    }
};
struct Choice {
    int n,all=0,potential=0,weight=0,selected=0,frames=0,F=0,B=0,both=0,conflicts=0;
    vector<int> f,b,parent,side;
    const Front& c;
    int bruteforce()const{
        // Compare every assignment of single-parent colours.
        vector<int> hot(n);
        for(int i=0;i<n;i++){if(f[i]>=0)hot[f[i]]|=1;if(b[i]>=0)hot[b[i]]|=2;}
        vector<int> bits;
        for(int i=0;i<n;i++)if(hot[i]==3)bits.push_back(i);
        int best=0;assert(bits.size()<=20);
        for(unsigned j=0;j<(1u<<bits.size());j++){
            for(int h=0;h<int(bits.size());h++)hot[bits[h]]=1+((j>>h)&1);
            int v=0;
            for(int i=0;i<n;i++)
                if((f[i]>=0&&hot[f[i]]==1)||(b[i]>=0&&hot[b[i]]==2))v+=c.r[i].w;
            best=max(best,v);
        }
        return best;
    }
    // mode 0 optimizes contracted width, 1 or 2 takes just
    // one orientation, 3 allows a mixed vertex for every clash.
    explicit Choice(const Cert& z,int mode,bool ties=false):n(z.f.size()),f(z.f),b(z.b),parent(n,-1),side(n),c(z.c){
        Cut cut(n);
        for(int i=0;i<n;i++){
            auto v=c.r[i];
            if(v.x==c.p){assert(v.w==1);f[i]=b[i]=-1;}
            if(f[i]>=0&&c.r[f[i]].x==c.p)f[i]=-1;
            if(f[i]>=0&&c.r[f[i]].w==v.w&&!ties)f[i]=-1;
            if(f[i]>=0&&b[i]>=0)++both;
            if(f[i]>=0||b[i]>=0){
                ++potential;all+=v.w;
                if(!mode)cut.add(b[i]<0?cut.src:b[i],f[i]<0?cut.sink:f[i],v.w);
            }
        }
        int loss=!mode?cut.solve():0;
        auto allow=[&](int i,int t){return i>=0&&(mode==3||mode==t||(!mode&&(cut.dist[i]>=0)==(t==1)));};
        for(int i=0;i<n;i++){
            int s;
            if(allow(f[i],1)){++F;s=1;parent[i]=f[i];}
            else if(allow(b[i],2)){++B;s=2;parent[i]=b[i];}
            else continue;
            int j=parent[i];side[j]|=s;side[i]|=s;
            ++selected;weight+=c.r[i].w;
        }
        if(!mode)assert(weight==all-loss);
        for(int i=0;i<n;i++)if(side[i]==3){
            assert(mode==3&&parent[i]<0);
            frames+=c.r[i].w;conflicts++;
        }
    }
};
}

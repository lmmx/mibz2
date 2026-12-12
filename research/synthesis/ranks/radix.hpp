#pragma once
#include "cells.hpp"
namespace ordercode {
// Each node has an index 2^depth + value of the suffix read as
// ordinary binary. Its child on bit t prepends t to the suffix.
struct Job {int at,k,tag,channel;};
struct Cell {int chain,k,start;};
struct Report {int groups=0,streams=0,small=0,keys=0,queries=0,work=0;};
struct Layout {
    int m=0,depth=0,base=0,n=0;
    vector<int> rev,loc[2];
    vector<Cell> order;
    vector<Job> jobs;
    int key(int b,int k)const{
        int j=(k-1)/2,h=(k-1)%2;
        int x=(h^b)?rev[j]:j;
        return ((2*b+h)<<(depth-4))+x;
    }
    int stage(int key)const{
        int h=key>>(depth-4),x=key&((1<<(depth-4))-1);
        return 1+(h&1)+2*((h/2^(h&1))?rev[x]:x);
    }
    explicit Layout(const vector<int>& d){
        m=d.size();
        int l=0;
        while((1<<l)<(m+1)/2)++l;
        depth=l+4;base=1<<depth;
        rev.resize(1<<l);
        for(int j=1;j<(1<<l);j++)rev[j]=(rev[j>>1]>>1)|((j&1)<<(l-1));
        for(auto& a:loc)a.resize(m+1);
        int channel=-1,prev=-1;
        for(int key0=0;key0<4*(1<<l);key0++){
            int b=key0>>(l+1),k=stage(key0);if(k>m)continue;
            assert(key(b,k)==key0);
            order.push_back({b,k,n});loc[b][k]=n;
            int cls=key0>>l;
            if(cls!=prev|| (b&&k==m))++channel;
            prev=cls;
            auto put=[&](int y,int j,int part,int w){
                if(!w)return;
                assert(j>0&&j<=m&&channel<6&&w>0);
                jobs.push_back({n,w,key(y,j)*4+part,channel});n+=w;
            };
            if(!b){
                int u=d[m-k];
                put(0,k-1,0,u);put(1,k,1,1);put(0,k-1,2,k-1-u);
            }else if(k<m){
                int u=d[m-1-k];put(1,k+1,0,u);put(1,k+1,2,k-u);
            }else{
                put(0,m,2,m-1);put(0,m,0,1);++channel;
            }
        }
        assert(n==m*(m+1));
    }
    // Read the labels of the macro steps in LF order. Each word
    // specifies a type of destination without any position address.
    vector<int> recover(const Bytes& z)const{
        int x=z.size(),phase=0,lane=0,k=m;
        bool rising=false;
        vector<int> p(m,-1);
        while(x){
            ++phase;int tag=0;
            for(int i=0;i<depth;i++){
                assert(x>=2&&z[x-1]==3&&(z[x-2]==1||z[x-2]==2));
                tag+=(z[x-2]-1)<<i;x-=2;
            }
            assert(x&&z[x-1]==0);--x;
            int j=stage(tag>>2),b=tag>>(depth-1),letter=tag&3;
            if(!rising){
                if(b){
                    assert(j==k&&letter==1&&p[m-k]<0);
                    p[m-k]=lane;rising=true;
                }else{assert(j==k-1&&letter!=1);--k;}
            }else if(k<m){
                assert(b&&j==k+1&&letter!=1);++k;
            }else{
                assert(!b&&j==m);++lane;rising=false;
            }
        }
        assert(phase==n&&lane==m);
        return p;
    }
};
struct Mass {
    int w=0,first=1000000001;
    void take(const Mass& x){
        w+=x.w;first=std::min(first,x.first);
    }
};
struct Lift {
    const Layout& a;Report r;
    struct Node {std::array<Mass,6> channel;int w=0;};
    vector<Node> v;
    explicit Lift(const Layout& layout):a(layout),v(2*a.base){}
    void weights(){
        for(auto x:a.jobs){
            auto& z=v[a.base+x.tag];
            assert(!z.w);
            z.w=x.k;z.channel[x.channel]={x.k,x.at};
        }
        for(int h=a.base/2;h;h/=2)for(int j=0;j<h;j++){
            auto& z=v[h+j];
            for(int x:{2*h+j,3*h+j}){
                z.w+=v[x].w;
                for(int i=0;i<6;i++)z.channel[i].take(v[x].channel[i]);
            }
        }
        assert(v[1].w==a.n);
    }
    Column render(bool ref=false){
        weights();
        long long size=(1+2*a.depth)*1ll*a.n;
        if(size>1000000000)throw std::runtime_error("fixture too long");
        Column c;c.n=size;c.primary=a.loc[0][a.m];int x=0;
        auto put=[&](int y,int w){
            if(!w)return;
            if(c.runs.empty()||c.runs.back().symbol!=y)c.runs.push_back({x,0,w,y});
            else c.runs.back().len+=w;
            x+=w;++r.work;
        };
        // Lexical order with terminal strictly lower than both bits.
        for(int u:{0,1}){
            auto visit=[&](auto self,int h,int j)->void{
                if(!v[h+j].w){
                    if(h<a.base){self(self,h*2,j*2);self(self,h*2,j*2+1);}
                    return;
                }
                if(!u){put(h<a.base?3:0,v[h+j].w);++r.groups;}
                else if(h<a.base){
                    if(h<4||ref){
                        for(auto z:a.jobs){
                            ++r.queries;
                            if((z.tag&(h-1))==j){++r.small;put((z.tag&h)?2:1,z.k);}
                        }
                    }else{
                        for(int k=0;k<6;k++){
                            auto l=v[2*h+j].channel[k],w=v[3*h+j].channel[k];
                            if(!l.w&&!w.w)continue;
                            ++r.streams;r.keys+=bool(l.w&&w.w);
                            if(l.first<w.first){put(1,l.w);put(2,w.w);}
                            else{put(2,w.w);put(1,l.w);}
                        }
                    }
                }
                if(h<a.base){self(self,h*2,j*2);self(self,h*2,j*2+1);}
            };
            visit(visit,1,0);
        }
        assert(x==c.n);
        auto f=counts(c);
        for(auto& y:c.runs){y.dest=f[y.symbol];f[y.symbol]+=y.len;}
        return c;
    }
};
}

#pragma once
#include "bounds.hpp"
namespace gauge {
using std::max;
using std::min;
struct Local {
    const Bounds& b;
    const Net& g;
    long long visits=0;
    int moves=0;
    explicit Local(const Bounds& z):b(z),g(b.g){}
    // The number of tight incoming arcs is maximized only at
    // the upper extreme, tight outgoing only at the lower.
    bool improve(vector<int>& h,int u,int cap){
        int l=b.lo[u],r=b.hi[u],lw=0,rw=0;
        auto lower=[&](int p,int w){
            if(l<p){l=p;lw=0;}
            if(l==p)lw+=w;
        };
        auto upper=[&](int p,int w){
            if(r>p){r=p;rw=0;}
            if(r==p)rw+=w;
        };
        g.each(u,OUT,[&](int i){
            auto x=g.e[i];int v=x.at[IN];
            if(u!=v){lower(h[v]-1,x.w);upper(h[v]+cap-1,0);}
            ++visits;
        });
        g.each(u,IN,[&](int i){
            auto x=g.e[i];int v=x.at[OUT];
            if(u!=v){upper(h[v]+1,x.w);lower(h[v]-cap+1,0);}
            ++visits;
        });
        assert(l<=h[u]&&h[u]<=r);
        int p=lw>rw?l:r;
        if(l==r||max(lw,rw)<=(l==h[u]?lw:0)+(r==h[u]?rw:0))return false;
        ++moves;h[u]=p;return true;
    }
    void settle(vector<int>& h,int cap){
        vector<int> q;
        vector<char> live(g.order());
        for(int i=0;i<g.order();i++)if(b.lo[i]!=b.hi[i]){q.push_back(i);live[i]=1;}
        for(size_t t=0;t<q.size();t++){
            int u=q[t];live[u]=0;
            if(improve(h,u,cap))g.incident(u,[&](int k){
                int v=g.e[k].peer(u);if(!live[v]){live[v]=1;q.push_back(v);}
            });
        }
    }
};
struct Sliding {
    const Bounds& b;
    long long paid=0;
    explicit Sliding(const Bounds& o):b(o){}
    static uint32_t priority(const Byte* x,int k){
        uint32_t s=0;
        for(int j=0;j<k;j++)s=(s<<8)|x[j];
        s^=s>>16;s*=0x7feb352du;s^=s>>15;s*=0x846ca68bu;return s^(s>>16);
    }
    vector<int> select(int k){
        Bytes word;vector<int> h;
        for(int i=0;i<b.g.order();i++){
            int l=b.lo[i],r=b.hi[i];
            int n=r-l;
            if(n<k){
                // short windows use their leftmost cut
                h.push_back(r);continue;
            }
            word.clear();
            b.h[IN].append(i,0,r,word);
            b.h[OUT].append(i,0,-l,word);
            paid+=n;
            int best=0;auto score=priority(word.data(),k);
            for(int i=1;i<=n-k;i++){
                auto s=priority(word.data()+i,k);
                if(s<score){score=s;best=i;}
            }
            h.push_back(r-best);
        }
        return h;
    }
};
struct Orbit {
    vector<int> es;
    Bytes reference;
    explicit Orbit(const Net& g){
        Table a(g);
        int i=a.mark;
        do{
            int e=a.owner[i];es.push_back(e);reference.push_back(Byte(g.e[e].label-1));
            i=a.to[i];
        }while(i!=a.mark);
    }
    // Give each visit a separate cut in the common interval.
    // Return the least number of positive actions with this relaxation.
    int optimum(const Bounds& b,int cap)const{
        int n=es.size();assert(n==b.g.n);
        vector<int> m(n+1);m[n]=n;
        for(int j=n-1;j>=0;j--){
            int u=b.g.e[es[j]].at[OUT];
            m[j]=max(j-b.hi[u],m[j+1]-cap);
        }
        int r=0,c=0;
        for(int j=1;j<=n;j++)if(m[j]>c){
            int right=j==n?n:j-b.lo[b.g.e[es[j]].at[OUT]];
            c=min(c+cap,right);++r;
            assert(c>=m[j]);
        }
        assert(c==n);return r;
    }
};
struct WordsBefore {
    int records=0,writes=0,past=0,future=0,active=0,volume=0,largest=0,cap8=0,cap16=0;
    long long skipped=0;
    vector<int> first;
    Bytes buf;
    void compile(const Bounds& b,const vector<int>& h){
        assert(b.valid(h));
        auto& g=b.g;first.push_back(0);
        for(int i=0;i<g.size();i++){
            auto e=g.e[i];int x=h[e.at[0]],y=h[e.at[1]],d=1+x-y;
            if(d){
                ++records;active+=e.w;volume+=d;
                if(y>0){++past;skipped+=y-1;}
                if(x<0){++future;skipped+=-1-x;}
                largest=max(largest,d);writes+=d*e.w;
                if(d>8)cap8+=e.w;
                if(d>16)cap16+=e.w;
                b.emit(h,i,buf);
            }
            first.push_back(buf.size());assert(first.back()-first[i]==d);
        }
        assert(writes==g.n);
    }
    void verify(const Orbit& a)const{
        int n=0;
        for(int i:a.es){
            int j=first[i],k=first[i+1]-j;
            assert(n+k<=int(a.reference.size()));
            if(k)assert(!std::memcmp(buf.data()+j,a.reference.data()+n,k));
            n+=k;
        }
        assert(n==int(a.reference.size()));
    }
};
}

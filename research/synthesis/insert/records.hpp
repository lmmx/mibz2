#pragma once
#include "add.hpp"
namespace disclose {
// Dense census only. Names supplied in disclosure order. Arrays are
// indexed by gap coordinate. The special value m denotes no seed.
struct Counts {
    int l=0,f=0,s=0,t=0;
    int meet()const{return l+f;}
    int total()const{return s+t;}
};
struct Census {
    int n,m;
    vector<int> start,finish,real,back,head,tail,left,right;
    vector<Counts> hit;
    int arrows=0,paths=0,seeds=0,cost=0,both=0,with=0,marked=0,twice=0;
    explicit Census(int size,const vector<Wire>& w):n(size),m(w.size()),
        start(n,m),finish(n,m),real(n,m),back(n,m),head(n,-1),tail(n,-1),
        left(n),right(n),hit(m){
        for(int j=0;j<m;j++){
            auto e=w[j];arrows+=e.w-1;
            for(int x:{e.l,e.l+e.w})if(x>0&&x<n)start[x]=std::min(start[x],j);
            for(int x:{e.f,e.f+e.w})if(x>0&&x<n)finish[x]=std::min(finish[x],j);
            for(int t=1;t<e.w;t++){
                int x=e.f+t,y=e.l+t;
                assert(real[x]==m&&back[y]==m);
                real[x]=back[y]=j;
                tail[x]=y;head[y]=x;
            }
        }
        int got=0;
        for(int i=1;i<n;i++)if(back[i]==m){
            ++paths;
            int x=i,t=start[i],before=-1,prev=-1,at=m;
            for(;;){
                ++got;
                int j=real[x];if(j==m)break;
                int o=x-w[j].f;
                if(j>t)++hit[j].f;
                if(t!=m&&(j>before||(j==before&&o<at))&&(j>start[i]||(j==start[i]&&i==w[j].l+w[j].w))){
                    ++hit[j].t;left[x]=1;
                }
                t=std::max(t,j);
                if(j>before){before=j;at=o;}else if(j==before)at=std::min(at,o);
                prev=x;x=tail[x];
            }
            seeds+=(start[i]<m)+(finish[x]<m);
            if(start[i]<m||finish[x]<m)++marked;
            t=finish[x];int last=t;
            before=-1;at=m;
            while(prev>=0){
                int j=real[prev],o=prev-w[j].f;
                if(j>t)++hit[j].l;
                if(last!=m&&(j>before||(j==before&&o<at))&&(j>last||(j==last&&x==w[j].f+w[j].w))){
                    ++hit[j].s;right[prev]=1;
                }
                t=std::max(t,j);
                if(j>before){before=j;at=o;}else if(j==before)at=std::min(at,o);
                prev=head[prev];
            }
        }
        assert(got==n-1);
        for(int x=1;x<n;x++){
            cost+=left[x]||right[x];twice+=left[x]&&right[x];
        }
        for(auto a:hit){both+=a.meet();with+=a.total();}
        assert(with==cost+twice);
    }
};
inline void verify(const Builder& a,const Wire& w,const Counts& c){
    int q[2]{};
    for(auto z:a.v)if(z.w){
        q[0]+=z.l>w.l&&z.l<w.l+w.w;
        q[1]+=z.f>w.f&&z.f<w.f+w.w;
    }
    assert(c.l==q[0]&&c.f==q[1]);
}
inline void compare(const Builder& a,const vector<Wire>& old){
    auto sorted=old;std::sort(sorted.begin(),sorted.end(),[](Wire x,Wire y){return x.l<y.l;});
    Bands h(a.n,sorted);bool ok=h.run();assert(ok);audit(h);
    auto get=[](const Book& b,const vector<Vertex>& z){
        std::map<int,std::tuple<int,int,Bytes>> m;
        for(auto u:z)if(u.w){
            Bytes t;if(u.word)b.spell(u.word,t);m[u.l]={u.f,u.w,t};
        }
        return m;
    };
    assert(get(a.book,a.v)==get(h.book,h.v));
}
}

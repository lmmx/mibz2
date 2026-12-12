#pragma once
#include "../exterior/check.hpp"
namespace disclose {
using namespace exterior;
struct Bill {
    int step=0,unit=0,zero=0,peak=0;
    int cuts=0,first=0,heads=0,pairs=0,hits=0,twice=0;
    int feedback=0,inside=0,external=0,repeat=0,power=0;
    int call=0,steady=0,front=0,back=0;
    int outer=0,alone=0,test=0,widest=0,top=0;
};
struct Builder {
    frozen::Directory d[2];
    frozen::Meter probes;
    Bill b;
    vector<Vertex> v;
    Book book;
    int n,m,live;
    explicit Builder(int size):d{frozen::Directory(size),frozen::Directory(size)},n(size),m(n),live(0){
        start({0,0,n,0});
    }
    int start(Vertex a){
        int j=v.size();v.push_back(a);++live;
        d[0].add(a.l,j);d[1].add(a.f,j);
        return j;
    }
    int split(int j,int k){
        auto z=v[j];assert(k>0&&k<=z.w);
        if(k==z.w)return j;
        ++b.cuts;
        int h=z.w-k;
        v[j].w=h;z.w=k;z.l+=h;z.f+=h;
        return start(z);
    }
    void trim(int s,int x){
        int j=d[s].prev(x-1,probes);auto z=v[j];
        int k=z.at(s)+z.w-x;
        assert(k>=0);if(k){split(j,k);++b.heads;}
    }
    int pair(int x,int y){return x?book.pair(x,y):y;}
    // Receive an original strip. The active exits immediately below
    // u are matched to the active entrances immediately below v.
    bool add(Wire a){
        int l=a.l,f=a.f,w=a.w;
        int was=live,before=b.step;
        trim(1,f+w);trim(0,l+w);
        int k=w,seen=0;
        while(k){
            int i=d[1].prev(f+k-1,probes),j=d[0].prev(l+k-1,probes);
            auto x=v[i],y=v[j];
            assert(x.f+x.w==f+k&&y.l+y.w==l+k);
            if(i==j)return false;
            int t=std::min({x.w,y.w,k});++b.step;b.unit+=t==1;
            i=split(i,t);j=split(j,t);
            auto z=v[i];auto& q=v[j];
            int end=z.l+t,next=q.f+t;
            int h=std::max(0,end-std::max(l,z.l)),r=std::max(0,next-std::max(f,q.f));
            assert(std::min(l+k,end)-std::max(l,z.l)<=0||end<=l+k-t);
            assert(std::min(f+k,next)-std::max(f,q.f)<=0||next<=f+k-t);
            bool left=z.l<l+k-t&&h>0,right=q.f<f+k-t&&r>0;
            b.inside+=left||right;b.external+=!left&&!right;
            if(left||right){seen=1;b.feedback+=(left?h:0)+(right?r:0);}
            assert(d[0].id[z.l]==i&&d[1].id[q.f]==j);
            d[1].id[z.f]=d[0].id[q.l]=-1;
            q.l=z.l;d[0].id[q.l]=j;
            q.word=pair(pair(z.word,a.a+1),q.word);v[i].w=0;
            k-=t;--live;
        }
        int cost=b.step-before;
        b.widest=std::max(b.widest,cost);b.top=std::max(b.top,live);
        b.alone+=cost==1;b.repeat+=seen;
        b.peak=std::max(b.peak,live-was);
        assert(live<=was+3);
        m-=w;return true;
    }
    vector<Vertex> physical()const{
        vector<Vertex> q;
        for(auto z:v)if(z.w)q.push_back(z);
        assert(int(q.size())==live);
        return q;
    }
    vector<Vertex> table()const{
        auto q=physical();
        for(int s:{1,0}){
            std::sort(q.begin(),q.end(),[&](auto x,auto y){return x.at(s)<y.at(s);});
            int i=0;
            for(auto& z:q){
                int& x=s?z.f:z.l;
                assert(x>=i);x=i;i+=z.w;
            }
            assert(i==m);
        }
        return q;
    }
};
}

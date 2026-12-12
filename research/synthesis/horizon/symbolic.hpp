#pragma once
#include "select.hpp"
namespace stable {
// Endpoint = b plus the final number of newly inserted letters < a.
// Use a=0 for a known absolute constant.
struct End {int b,a;};
struct Gap {
    int at,base,hi,lo;
    int len(const array<int,257>& late)const{return base+late[hi]-late[lo];}
    bool changing()const{return lo!=hi;}
};
struct Fold {
    const Choice& s;
    int n,parents=0,vars=0,extra=0,depth=0;
    vector<int> first,last,next,gapstart,orderX,orderY,bucket;
    vector<Gap> gaps;
    vector<int> level;
    // For an F tree the gap is exposed on X and nested on Y.
    // For a B tree it is exposed on Y and nested on X.
    void child(int i){
        int j=s.parent[i];
        assert(j>=0&&s.side[i]==s.side[j]);
        if(first[j]<0){first[j]=i;++parents;}
        else next[last[j]]=i;
        last[j]=i;
    }
    int add(int i,End u,End v){
        if(u.a==v.a){
            assert(v.b>=u.b);
            if(u.b==v.b)return -1;
        }else ++vars;
        int h=gaps.size();
        gaps.push_back({i,v.b-u.b,v.a,u.a});return h;
    }
    vector<int> slot,tail;
    void list(vector<int>& dest,int i,bool nested){
        if(!nested){
            for(int j=gapstart[i];j<gapstart[i+1];j++)dest.push_back(j);
            return;
        }
        if(s.parent[i]>=0)return;
        // Visit the ordered complement plus each child in its
        // position. A stackless traversal, no path expansion.
        int d=1;
        auto enter=[&](){
            level[i]=d;
            depth=max(depth,d);
        };
        enter();
        int j=first[i];
        for(;;){
            if(j>=0){
                if(slot[j]>=0)dest.push_back(slot[j]);
                i=j;j=first[i];++d;enter();
            }else{
                if(tail[i]>=0)dest.push_back(tail[i]);
                if(s.parent[i]<0)break;
                j=next[i];i=s.parent[i];--d;
            }
        }
    }
    Fold(const Cert& z,const Choice& a):s(a),n(s.n),first(n,-1),last(first),next(first),gapstart(n+1),bucket(257),level(n),slot(n,-1),tail(n,-1){
        assert(!s.conflicts);
        auto X=[&](int v){return End{s.c.r[v].x,0};};
        auto Y=[&](int v){auto x=z.y[v];return End{x.l,x.h==x.l?0:s.c.r[v].a};};
        for(int i:z.ord)if(s.parent[i]>=0&&s.side[i]==1)child(i);
        for(int i=0;i<n;i++)if(s.parent[i]>=0&&s.side[i]==2)child(i);
        for(int i=0;i<n;i++){
            gapstart[i]=gaps.size();
            bool b=s.side[i]==2;
            End at=b?Y(i):X(i),end=at;end.b+=s.c.r[i].w;
            for(int j=first[i];j>=0;j=next[j]){
                End to=b?X(j):Y(j);
                slot[j]=add(i,at,to);at=to;at.b+=s.c.r[j].w;
                if(slot[j]>=0&&first[i]!=j&&gaps.back().changing())++extra;
            }
            tail[i]=add(i,at,end);
        }
        gapstart[n]=gaps.size();
        for(int i=0;i<n;i++)list(orderX,i,s.side[i]==2);
        int h=0;
        for(int k=0;k<256;k++){
            while(h<n&&s.c.r[z.ord[h]].a==k){
                int i=z.ord[h++];list(orderY,i,s.side[i]!=2);
            }
            bucket[k+1]=orderY.size();
        }
        assert(orderX.size()==gaps.size()&&orderY.size()==gaps.size());
        assert(vars<=2*parents+extra&&extra<=255);
    }
};
}

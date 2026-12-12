#pragma once
#include "local.hpp"
namespace markers {
struct Cell {
    int side,k,channel,start;
};
struct Job {
    int source,w,key,r,f;
};
struct Physical {
    int m,b,q,l=0,d=0,cells=0,n=0;
    vector<int> rev,at[2],clock;
    vector<Cell> order;
    int width(int k)const{return k?m-(q-k)*b:0;}
    int key(int side,int k)const{
        int j=(k-1)>>1,p=(k-1)&1;
        return ((2*side+p)<<l)+((side^p)?rev[j]:j);
    }
    explicit Physical(int size,int group):m(size),b(group),q((m+b-1)/b){
        while((1<<l)<(q+1)/2)++l;
        d=l+2;cells=1<<d;
        rev.resize(1<<l);
        for(int j=1;j<(1<<l);j++)rev[j]=(rev[j>>1]>>1)|((j&1)<<(l-1));
        for(auto& x:at)x.resize(q+1);
        int channel=-1,prev=-1;
        for(int i=0;i<cells;i++){
            int s=i>>(l+1),p=(i>>l)&1,z=i&mask(l);
            int k=1+p+2*((s^p)?rev[z]:z);
            if(k>q)continue;
            assert(key(s,k)==i);
            if(i>>l!=prev||(s&&k==q))++channel;
            prev=i>>l;
            order.push_back({s,k,channel,n});
            assert(channel<6);
            if(s&&k==q)++channel;
            at[s][k]=n;n+=width(k);
            if(!s)for(int j=0;j<width(k)-width(k-1);j++)clock.push_back((q-k)*b+j);
        }
        assert(int(clock.size())==m);
    }
    // Given only positions of 5 and 8 in original output order.
    vector<int> read(const vector<int>& x,const vector<int>& y)const{
        assert(int(x.size())==m&&x.size()==y.size());
        vector<int> p(m,-1);
        for(int lane=0;lane<m;lane++){
            int j=m-1-lane,span=x[j]-y[j];
            assert(span>0&&(span&1)&&span/2<m);
            int t=clock[span/2];assert(p[t]<0);p[t]=lane;
        }
        return p;
    }
};
struct Route {
    const Physical& a;
    vector<int> data; // restoration order in each packet
    vector<Job> jobs;
    vector<int> starts;
    vector<int> first,second;
    Work w;
    int letters=0;
    explicit Route(const Physical& u):a(u){}
    void compile(const vector<int>& d){
        auto y=packets(d,a.b,w);
        int n=0;
        for(auto x:a.order){
            int k=x.k;
            assert(x.start==n);
            starts.push_back(jobs.size());
            auto put=[&](int s,int j,int r,int f,int h){
                if(!h)return;
                assert(h>0&&j>=1&&j<=a.q);
                jobs.push_back({n,h,a.key(s,j),r,f});
                n+=h;
                letters+=h*(2*(a.d+2+r)+1);
            };
            if(!x.side){
                // The marked lanes in physical order form one packet
                // with its local order restored by two rank deletions.
                int j=0,ordinal=0,z=y[k].lost.size();
                vector<int> bytime(z);U live=mask(z),undo=live;
                for(auto hit:y[k].lost){
                    put(0,k-1,0,0,hit.rank-j);
                    put(1,k,2*ordinal+1,1,1);
                    bytime[hit.time]=ordinal++;
                    second.push_back(pop(undo&mask(hit.time)));
                    undo^=U(1)<<hit.time;
                    j=hit.rank+1;
                }
                put(0,k-1,0,0,y[k].n-j);
                for(int ix:bytime){
                    first.push_back(pop(live&mask(ix)));
                    live^=U(1)<<ix;
                }
                assert(!live&&!undo);
            }else if(k==a.q){
                put(0,k,1,0,a.m-1);put(0,k,0,0,1);
            }else{
                int j=0,next=0;
                for(auto hit:y[k+1].lost){
                    put(1,k+1,2*next++,0,hit.rank-j);j=hit.rank+1;
                }
                put(1,k+1,2*next,0,y[k+1].n-j);
            }
            assert(n==x.start+a.width(k));
        }
        starts.push_back(jobs.size());
        assert(int(first.size())==a.m&&n==a.n);
    }
};
}

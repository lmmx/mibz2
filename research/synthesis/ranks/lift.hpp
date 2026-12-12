#pragma once
#include "cells.hpp"
namespace ordercode {
// Emit output intervals in order. Each pulls its width at once
// from the indicated rank in the surviving input sequence.
struct Remove {int rank,w,target;};
struct Script {
    int n=0;
    vector<Remove> d;
    void add(int rank,int width){
        if(!width)return;
        assert(rank>=0&&width>0);
        d.push_back({rank,width,n});n+=width;
    }
    // Two chains of cells A_k and B_k, interleaved in ascending k.
    // Each A_k loses one item, each B_k gains one.
    void inverse_pair(const vector<int>& digits){
        int m=digits.size();
        for(int k=1;k<=m;k++){
            int u=digits[m-k];
            if(k<m){
                int t=digits[m-k-1];
                add(2*k,t);add(2*k+1,k-t);
            }else{
                add(2*m-1,1);add(m,m-1);
            }
            add(0,u);add(k-1-u,1);add(0,k-1-u);
            assert(n==k*(k+1));
        }
    }
    Column render(int mark)const{
        long long total=n;
        for(auto e:d)total+=2ll*(n-e.target);
        if(total>1000000000)throw std::runtime_error("fixture too long");
        Column c;c.primary=mark;c.n=int(total);
        int x=0;
        auto put=[&](int a,int k){
            assert(k>=0);
            if(!k)return;
            if(!c.runs.empty()&&c.runs.back().symbol==a)c.runs.back().len+=k;
            else c.runs.push_back({x,0,k,a});
            x+=k;
        };
        put(2,n); // C0
        for(auto e:d){
            put(2,e.rank);put(0,e.w);put(2,n-e.target-e.w-e.rank);
        }
        put(1,(c.n-n)/2);
        assert(x==c.n);
        auto cnt=counts(c);
        for(auto& u:c.runs){u.dest=cnt[u.symbol];cnt[u.symbol]+=u.len;}
        return c;
    }
    // Independent reference. Do not use to construct L.
    vector<int> materialize()const{
        vector<int> live(n),y(n,-1);std::iota(live.begin(),live.end(),0);
        for(auto t:d){
            assert(t.rank+t.w<=int(live.size()));
            for(int j=0;j<t.w;j++)y[live[t.rank+j]]=t.target+j;
            live.erase(live.begin()+t.rank,live.begin()+t.rank+t.w);
        }
        assert(live.empty());return y;
    }
};
inline int A(int k){return k*(k-1);}
inline int B(int k){return A(k)+k;}
inline vector<int> recover(const Bytes& bytes,const Script& s,int m){
    // In reverse reading there is one (21)^i 0 per induced step.
    // The first destination falling in a B cell identifies the
    // deletion time for an input lane. The age identifies the
    // destination interval, even when that interval is not a unit.
    vector<int> result(m,-1);
    int k=m,lane=0,y=0,phase=0;
    bool rising=false;
    for(int j=int(bytes.size());j>0;){
        ++phase;y=0;
        while(j>0&&bytes[j-1]==2){
            assert(j>=2&&bytes[j-2]==1);++y;j-=2;
        }
        assert(j>0&&bytes[j-1]==0&&y>0&&y<=int(s.d.size()));--j;
        auto a=s.d[y-1];
        if(!rising){
            if(a.target>=B(k)&&a.target<B(k)+k){
                assert(a.w==1&&result[m-k]<0);result[m-k]=lane;rising=true;
            }else{assert(k>1&&a.target>=A(k-1)&&a.target<B(k-1));--k;}
        }else{
            if(k<m){++k;assert(a.target>=B(k)&&a.target<B(k)+k);}
            else{assert(a.target>=A(m)&&a.target<B(m));++lane;rising=false;}
        }
    }
    assert(phase==s.n&&lane==m);
    return result;
}
}

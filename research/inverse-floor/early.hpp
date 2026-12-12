#pragma once
#include "front.hpp"
namespace early{
using namespace front;
// Complete an interval at its right endpoint. Its earliest
// deadline takes priority over any as-yet unfinished interval.
struct Admission{
    u k=0;
    V<int> low,used;
    void reset(u n,u cap){
        k=std::bit_ceil(n);
        low.assign(2*k,int(cap));used.assign(2*k,0);
    }
    bool add(u a,u b){
        assert(a<b&&b<=k);
        if(range(1,0,k,a,b)==0)return false;
        hit(1,0,k,a,b);return true;
    }
    int range(u j,u lo,u hi,u l,u r)const{
        if(l<=lo&&hi<=r)return low[j];
        auto m=(lo+hi)/2;int v=1000000;
        if(l<m)v=range(2*j,lo,m,l,r);
        if(m<r)v=std::min(v,range(2*j+1,m,hi,l,r));
        return v-used[j];
    }
    void hit(u j,u lo,u hi,u l,u r){
        if(l<=lo&&hi<=r){low[j]--;used[j]++;assert(low[j]>=0);return;}
        auto m=(lo+hi)/2;
        if(l<m)hit(2*j,lo,m,l,r);
        if(m<r)hit(2*j+1,m,hi,l,r);
        low[j]=std::min(low[2*j],low[2*j+1])-used[j];
        assert(low[j]>=0);
    }
};
struct Profile{
    V<u> psi,active,last,seen,limits,route;
    Bytes costs;
    Admission l1,l2;
    u size=0,m=0,steps=0,raw=0,contacts=0,slot=0,fall=0;
    void init(const Bytes&l,const Bytes&mask){
        u n=l.size();
        assert(mask.size()==(n+7)/8);
        size=(n+15)/16;active.clear();m=0;
        for(u j=0;j<n;j+=16){
            u v=mask[j/8];if(j+8<n)v|=u(mask[j/8+1])<<8;
            m+=std::popcount(v);
            if(v)active.push_back(j/16);
        }
        assert(m&&m<=n);
        std::array<u,256> freq{};
        for(b c:l)freq[c]++;
        std::exclusive_scan(freq.begin(),freq.end(),freq.begin(),0u);
        psi.resize(n);
        for(u j=0;j<n;j++)psi[freq[l[j]]++]=j;
    }
    void prepare(const Bytes&l,u primary,const Bytes&mask,bool hot,u setup=2){
        auto f=u(active.size());
        // No prefix can require more than m positions. The simple
        // reference implementation explicitly provisions this.
        l1.reset(m,512);l2.reset(m,4096);
        last.assign(size,0);limits.clear();seen.clear();route.clear();costs.clear();
        steps=raw=contacts=fall=0;slot=setup;
        u x=primary,previous=256,count=0,queued=0;
        auto keep=[&](u y){return (mask[y>>3]>>(y&7))&1;};
        assert(keep(x));
        while(steps<m&&slot<2*f){
            u h=x/16,z=last[h];
            route.push_back(h);steps++;
            if(!z){
                limits.push_back(slot/2);seen.push_back(h);contacts++;
                assert(limits.back()>=contacts);
                if(contacts>1&&limits[contacts-1]<=limits[contacts-2])fall++;
            }
            auto a=(hot&&!z)||l1.add(z,steps);
            auto y=(hot&&!z)||l2.add(z,steps);
            assert(!a||y);
            u cost=a?4:y?12:36;
            costs.push_back(b(cost));last[h]=steps;
            assert(queued<=cost);
            slot+=cost-queued;
            u out=0,len=0;
            do{
                x=psi[x];u c=l[x];raw++;len++;
                if(count==4){out+=c;previous=256;count=0;}
                else{out++;count=c==previous?count+1:1;previous=c;}
            }while(!keep(x));
            assert(len<=3);queued=out/32+std::popcount(out&31);
        }
        assert(contacts==limits.size()&&slot>=2*f);
    }
    void confirm(const Delivery&d,const Bytes&service)const{
        assert(d.m==m&&d.active==active.size());
        for(u i=0;i<steps;i++){
            assert(route[i]==(d.cursor[i]>>4));
            assert(costs[i]==service[i]);
        }
        for(u j=0;j<contacts;j++)assert(seen[j]==(d.cursor[d.first[j]]>>4));
    }
    // Maximize the last arbitrary group. The suffix after all
    // profile-constrained lines can be supplied in lexical order.
    V<u> backward(bool relax=false)const{
        auto f=u(active.size());V<u> cuts;
        V<u> cap=limits;
        if(relax)for(u j=1;j<contacts;j++)cap[j]=std::max(cap[j],cap[j-1]+1);
        u end=f,start=contacts;cuts.push_back(end);
        while(end){
            while(start&&cap[start-1]>=end)start--;
            assert(start<end);
            cuts.push_back(start);
            end=start;
        }
        std::reverse(cuts.begin(),cuts.end());return cuts;
    }
    double cost(const V<u>&cuts)const{
        double total=std::lgamma(active.size()+1);
        for(u j=1;j<cuts.size();j++)total-=std::lgamma(cuts[j]-cuts[j-1]+1);
        return total/std::log(2.0);
    }
};
// Elias-Fano sorted set over [0,U). Low fields fixed width,
// high fields a zero-terminated sequence of unary differences.
struct BinWriter{
    Bytes stream;u bits=0;
    void put(u v,u n){
        while(n--){
            if(!(bits&7))stream.push_back(0);
            stream.back()|=(v&1)<<(bits&7);bits++;v>>=1;
        }
        assert(!v);
    }
    void run(const Profile&p,const V<u>&cuts){
        stream.clear();bits=0;
        u groups=cuts.size()-2;assert(groups<65536);
        put(groups,16);
        V<u> labels;
        for(u j=0;j<groups;j++){
            auto n=cuts[j+1]-cuts[j];assert(n&&n<=p.size);
            put(n,16);auto w=std::bit_width(p.size/n)-1;
            labels.assign(p.seen.begin()+cuts[j],p.seen.begin()+cuts[j+1]);
            std::sort(labels.begin(),labels.end());
            for(auto x:labels)put(x&((1u<<w)-1),w);
            u prev=0;
            for(auto x:labels){
                u high=x>>w;
                while(prev<high){put(1,1);prev++;}
                put(0,1);
            }
        }
    }
};
struct BinReader{
    u at=0;
    u get(const Bytes&data,u n){
        u x=0;
        for(u j=0;j<n;j++){
            assert(at<data.size()*8);
            x|=((data[at/8]>>(at&7))&1)<<j;at++;
        }
        return x;
    }
    V<u> order;
    Bytes used;
    void run(const Bytes&data,u size,const V<u>&active){
        used.assign(size,0);
        for(u x:active)used[x]=1;
        at=0;order.clear();
        auto g=get(data,16);
        for(u j=0;j<g;j++){
            auto n=get(data,16);assert(n&&n<=size);
            u w=std::bit_width(size/n)-1,old=u(order.size());
            for(u i=0;i<n;i++)order.push_back(get(data,w));
            u high=0;
            for(u i=0;i<n;i++){
                while(get(data,1)){high++;assert(high<=size);}
                auto&x=order[i+old];x|=high<<w;
                assert(x<size&&used[x]);used[x]=0;
                assert(!i||order[i+old-1]<x);
            }
        }
        for(u x:active)if(used[x])order.push_back(x);
        assert(order.size()==active.size()&&(at+7)/8==data.size());
    }
};
}

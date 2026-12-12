#pragma once
#include "forest.hpp"
#include <map>
namespace towers {
// The constructor receives only the two orders of the heavy wires
// and the thin coordinate gaps. Neither input includes any return words.
struct Descend {
    struct Ticket {
        int k,lo,w,p,r; // wire and lane, width, paid parent, opposite-gap rank
    };
    struct Paid {int k,lo,w,p,r,len;};
    struct Join {int x,y,w,u,v;};
    struct Index {std::map<int,int> cells;};
    vector<Join> bands;
    vector<Paid> paid[2];
    int work[2]{},proposals[2]{},dropped[2]{},cuts=0,probes=0,inserts=0;
    int hits=0,cross=0,pend=0,peak=0,n=0,area=0,leaves=0,maxlen=0;
    bool good=false;
    void join(int x,int y,int w,int u,int v){
        int len=paid[0][u].len+paid[1][v].len;
        maxlen=std::max(maxlen,len);
        assert(len>=0&&w>0&&(!len||w<=(n-area)/len));
        area+=w*len;leaves+=w;
        bands.push_back({x,y,w,u,v});
    }
    Descend(const Atlas&g,int shift,int fav=0):n(g.n) {
        // shift < 0 is exact width. Otherwise group log2 widths.
        auto level=[&](int w){return shift<0?w:((31-__builtin_clz(unsigned(w)))>>shift);};
        int cap=1;
        for(auto t:g.thick)cap=std::max(cap,t.w);
        vector<std::array<vector<Ticket>,2>> tickets(level(cap)+1);
        vector<Index> seen[2];
        Partition part[2]={Partition(g,0),Partition(g,1)};
        auto send=[&](int d,int x0,int w,int p,int r){
            auto& t=part[d];
            int x=x0;++hits;
            for(int j=t.find(x);x<x0+w;++j){
                auto l=t.part[j];
                int h=std::min(x0+w,l.right);
                assert(x>=l.left&&h>x);
                if(l.wire<0){
                    if(!d)join(r+x-x0,x+l.shift,h-x,p,0);
                }else{
                    tickets[level(h-x)][d].push_back({l.wire,x-l.left,h-x,p,r+x-x0});
                    ++proposals[d];++pend;peak=std::max(peak,pend);
                }
                cuts+=h<x0+w;
                x=h;
            }
        };
        for(int d:{0,1}){
            seen[d].resize(g.thick.size());
            paid[d].push_back({-1,0,0,-1,0,0});
        }
        for(int d:{0,1}){
            int r=0;
            for(auto z:g.gap[d]){send(d,z.row,z.w,0,r);r+=z.w;}
            assert(r==g.ports);
        }
        for(int b=level(cap);b>=0;b--)for(int d:{fav,fav^1}){
            int s=1-d;
            auto& q=tickets[b][d];
            while(!q.empty()){
                auto t=q.back();q.pop_back();--pend;
                auto& other=seen[s][t.k].cells;
                auto at=other.upper_bound(t.lo);
                if(at!=other.begin())--at;
                int z=t.lo;
                for(auto it=at;it!=other.end()&&z<t.lo+t.w;it++) {
                    ++probes;
                    auto h=paid[s][it->second];
                    if(h.lo>z)break;
                    z=std::max(z,h.lo+h.w);
                }
                if(z>=t.lo+t.w){
                    ++dropped[d];
                    if(!d) {
                        int x=t.lo;
                        for(;x<t.lo+t.w;at++){
                            auto h=paid[s][at->second];
                            int y=std::min(h.lo+h.w,t.lo+t.w);assert(y>x&&x>=h.lo);
                            join(t.r+x-t.lo,h.r+x-h.lo,y-x,t.p,at->second);
                            cross+=x!=t.lo;x=y;
                        }
                    }
                    continue;
                }
                int id=paid[d].size(),len=paid[d][t.p].len+1;
                paid[d].push_back({t.k,t.lo,t.w,t.p,t.r,len});
                ++work[d];
                auto put=seen[d][t.k].cells.emplace(t.lo,id);assert(put.second);
                ++inserts;
                auto f=g.thick[t.k];
                send(d,(d?f.f:f.l)+t.lo,t.w,id,t.r);
            }
        }
        assert(leaves==g.ports&&pend==0);
        good=area==n-g.ports;
    }
    int steps()const{return work[0]+work[1];}
    void spells(const Atlas& g,Join h,Bytes& rev)const {
        rev.clear();
        for(int j=h.v;j;j=paid[1][j].p)rev.push_back(g.thick[paid[1][j].k].a);
        std::reverse(rev.begin(),rev.end());
        for(int j=h.u;j;j=paid[0][j].p)rev.push_back(g.thick[paid[0][j].k].a);
    }
    void check(const Atlas&g,const Chart& o){
        assert(o.good==good);
        if(!good)return;
        std::sort(bands.begin(),bands.end(),[](auto a,auto b){return a.y<b.y;});
        assert(o.b.size()==bands.size());
        int y=0,j=0;
        Bytes rev;
        for(auto b:bands){
            auto q=o.b[j++];
            assert(y==b.y&&q.x==b.x&&q.w==b.w);y+=b.w;
            spells(g,b,rev);
            assert(int(rev.size())==q.n);
            assert(std::equal(rev.begin(),rev.end(),o.bytes.begin()+q.s));
        }
        assert(y==g.ports);
    }
};
}

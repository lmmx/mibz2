#pragma once
#include "../diagonal/projection.hpp"
namespace valueq {
using namespace diag;
struct Hit {
    int x,byte,count,other; // if byte=count use immediate successor
    bool clipped,terminal;
    int next=-1,prior=-1;
};
struct Edit {int x,a,b;};
struct Cost {
    int reads=0,records=0,queries=0,follow=0,peak=0,up=0,down=0,clipped=0;
    int conflict=0,updates=0,moves=0,zeros=0;
};
struct Plan {
    vector<Edit> fix;
    int len=0;
    bool overflow=false,error=false;
    vector<Hit> raw;
    Cost bill;
    bool add(Hit h,int bound,bool up){
        if(int(raw.size())>=bound){overflow=true;return false;}
        raw.push_back(h);
        bill.up+=up;bill.down+=!up;bill.clipped+=h.clipped;
        return true;
    }
    void resolve(int n){
        if(overflow)return;
        std::sort(raw.begin(),raw.end(),[](auto a,auto b){return a.x<b.x;});
        for(int j=0;j<int(raw.size());j++){
            auto& s=raw[j];
            if(s.clipped||s.terminal||s.other<0)continue;
            auto it=std::lower_bound(raw.begin(),raw.end(),s.other,[](auto r,int x){return r.x<x;});
            if(it!=raw.end()&&it->x==s.other&&!it->clipped){
                if(it->prior>=0){overflow=true;return;}
                s.next=it-raw.begin();it->prior=j;++bill.conflict;
            }
        }
        len=n;int seen=0;
        for(int i=0;i<int(raw.size());i++)if(raw[i].prior<0&&!raw[i].clipped){
            int wait=0;
            for(int j=i;j>=0;j=raw[j].next){
                auto& s=raw[j];++seen;
                if(!wait) {
                    if(s.terminal)error=true;
                    else {
                        len+=s.count-1;fix.push_back({s.x,s.byte,s.count});
                        bill.zeros+=s.count==0;
                    }
                    wait=5;
                }
                wait=std::max(0,wait-(s.byte==s.count?1:4));
            }
        }
        if(seen+bill.clipped!=int(raw.size()))overflow=true;
        std::sort(fix.begin(),fix.end(),[](auto a,auto b){return a.x<b.x;});
    }
};
// One a-queue. Send only a forward sequence of target ranges, never an
// inverse table. Cumulative source x is inferred from the input order.
struct ReaderQ {
    struct Point {int start,first,next;bool crossed;};
    struct West {int x,next;};
    int C,H,a,p,x,bound,remain,lo=-1,idx=-1,pc=-1,last=-1;
    const Cuts& cuts;
    Plan& result;
    std::array<vector<int>,5> h;
    vector<West> d;
    vector<Point> wait[3];
    int ptr[3]{};
    vector<int> old;
    explicit ReaderQ(int byte,int primary,const Cuts& bins,int cap,Plan& out):
        C(bins[byte]),H(bins[byte+1]),a(byte),p(primary),x(C),bound(cap),
        remain(cap+1),cuts(bins),result(out) {
        auto& b=h[0];
        for(int z:bins)if(z<=C)b.push_back(z);
        b.push_back(p);b.push_back(p+1);
        for(auto s:result.raw){
            b.push_back(s.x);b.push_back(s.x+1);old.push_back(s.x);
        }
        std::sort(old.begin(),old.end());
        std::sort(b.begin(),b.end());
        b.erase(std::unique(b.begin(),b.end()),b.end());
        idx=where(C);pc=where(p);assert(b[pc+1]==p+1);
        for(int i=1;i<=4;i++)h[i].reserve(b.size());
        result.bill.queries+=b.size();
    }
    int where(int z)const{
        auto& v=h[0];
        auto j=std::lower_bound(v.begin(),v.end(),z);
        assert(j!=v.end()&&*j==z);
        return j-v.begin();
    }
    // As each threshold becomes known, it is no earlier than the one
    // producing it. Values in (last,y] are in the gap before this range.
    void advance(int y,int w,bool flush=false) {
        for(int j=1;j<=4;j++){
            auto& t=h[j];auto& u=h[j-1];
            while(t.size()<u.size()){
                int z=u[t.size()];
                if(!flush&&z>y+w)break;
                int g=x+(flush?0:std::clamp(z-y,0,w));
                t.push_back(std::max(z,g));
                ++result.bill.updates;
            }
        }
    }
    bool below(int k,int v,int pos)const{return v<h[k][pos];}
    bool mark(int k,int v)const{return !below(k,v,pc)&&below(k,v,pc+1);}
    void finish_down(){
        advance(0,0,true);assert(h[0].size()==h[4].size());
        for(auto w:d) {
            int v=w.x;
            // v>=h^4(cut) exactly for cuts at most the count. The
            // largest relevant cut need not be the position of that row.
            auto i=std::upper_bound(h[4].begin(),h[4].end(),v);
            int floor=h[0].at(i-h[4].begin()-1);
            int b=int(std::upper_bound(cuts.begin(),cuts.end(),floor)-cuts.begin())-1;
            assert(b<=a);
            int other=(b==a?w.next:std::binary_search(old.begin(),old.end(),floor)?floor:-1);
            if(!result.add({v,a,b,other,mark(1,v)||mark(2,v)||mark(3,v),mark(4,v)},bound,false))return;
        }
    }
    void feed(int y,int w) {
        if(result.overflow)return;
        assert(w>0&&x+w<=H&&y>last);
        last=y+w-1;
        result.bill.reads+=w;++result.bill.records;
        if(x==y){result.overflow=true;return;}
        if(x>y){
            assert(lo<0);
            advance(y,w);
            if(int(h[3].size())>idx)
                for(int v=std::max(x,h[3][idx]);v<x+w;v++){
                    if(int(result.raw.size()+d.size())>=bound){result.overflow=true;return;}
                    d.push_back({v,y+v-x});
                }
        } else {
            if(lo<0){lo=x;finish_down();if(result.overflow)return;}
            int keep=std::min({remain,w,std::max(0,H-y)});
            for(int i=0;i<keep;i++)wait[0].push_back({x+i,y+i,y+i,y+i==p});
            remain-=keep;
            for(int j=0;j<3;j++){
                auto& list=wait[j];
                while(ptr[j]<int(list.size())&&list[ptr[j]].next<x+w){
                    auto s=list[ptr[j]++];
                    assert(s.next>=x);
                    ++result.bill.follow;
                    int z=y+(s.next-x);
                    if(j<2){
                        if(z<H)wait[j+1].push_back({s.start,s.first,z,s.crossed||z==p});
                    }else{
                        int b=int(std::upper_bound(cuts.begin(),cuts.end(),z)-cuts.begin())-1;
                        if(!result.add({s.start,a,b,b==a?s.first:z,s.crossed,z==p},bound,true))return;
                    }
                }
            }
        }
        x+=w;
    }
    void close(){
        if(result.overflow)return;
        assert(x==H);
        if(lo<0)finish_down();
        for(int j=0;j<3;j++)assert(ptr[j]==int(wait[j].size()));
        result.bill.peak=std::max(result.bill.peak,int(wait[0].size()+wait[1].size()+wait[2].size()));
    }
};
template<class Scan> Plan solve(int primary,const Cuts& bins,int bound,Scan scan){
    Plan z;int n=bins.back();
    if(n>=4)for(int a=0;a<256;a++)if(bins[a]<bins[a+1]){
        ReaderQ r(a,primary,bins,bound,z);
        scan(a,[&](int y,int w){r.feed(y,w);});
        r.close();
        if(z.overflow)break;
    }
    z.resolve(n);return z;
}
}

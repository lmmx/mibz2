#pragma once
#include "../couples/prewire.hpp"

namespace release {
using namespace adjacent;
struct Order {
    int m,n,mark;
    vector<int> B,Q,inv,place,T,Z,raw,bytes,part,index,codes;
    vector<int> seg; // segment ends in order, excluded
    int first=0;
    Bytes output;
    // Prepare the test oracle and cross-check it with the operational u16 reader.
    void load(const Data&d){
        m=d.m;n=d.n;mark=d.mark;
        T.resize(m);B.resize(m);Q.resize(m);inv.resize(m);place.resize(m);
        index.resize(m);part.resize(m);codes.resize(m);
        Z.resize(m);raw.assign(1,0);bytes.assign(1,0);seg.clear();output.clear();
        Colour f{8,4096};
        int t=0;
        auto put=[&](int x,int s,int h,int a,int w){
            assert(d.dict[w].back()==a);first+=!t?h:0;
            for(int i=0;i<h;i++){
                codes[t]=w;B[t]=s;T[s]=t;index[t]=x+i;part[t]=t+h-i;
                t++;s++;
            }
        };
        first=0;
        [[maybe_unused]]bool ok=allocate(d.bands,count(d.letters,f),f,8,96,true,put);
        assert(ok&&t==m);
        std::array<int,256> freq{};
        for(int a:d.letters)++freq[a];
        int s=0;
        for(auto&k:freq){int h=k;k=s;s+=h;}
        for(int i=0;i<m;i++)Q[freq[d.letters[i]]++]=i;
        std::vector<bool> anchor(m);
        for(int i=0;i<96;i++)anchor[(mark+i*m/96)%m]=true;
        Forward model;
        if(!model.build(d,f,8,96,true))throw std::runtime_error("naming failed");
        int cnt=0;
        s=mark;
        int e=model.start;
        for(int j=0;j<m;j++){
            if(j&&anchor[s])seg.push_back(j);
            assert(!j||s!=mark);
            int z=T[s];
            Z[j]=z;inv[z]=j;place[s]=j;
            if(index[z]!=e || model.label.at(e/8)!=codes[z])throw std::logic_error("bad name");
            e=model.step(e,model.link[e]);
            auto&w=d.dict[codes[z]];
            raw.push_back(raw.back()+int(w.size()));
            for(Byte c:w){
                if(cnt==4){Byte v=output.back();output.insert(output.end(),c,v);cnt=0;continue;}
                cnt=cnt&&output.back()==c?cnt+1:1;output.push_back(c);
            }
            bytes.push_back(output.size());
            s=Q[z];
        }
        seg.push_back(m);
        if(s!=mark||e!=model.start||raw.back()!=n||cnt==4||seg.size()!=96)throw std::logic_error("incomplete");
    }
};
struct Curve {
    const Order&o;
    vector<int> ready;
    int groups=0;
    vector<int> prefix,suffix,complete;
    Curve(const Order&ord):o(ord){}
    void set(const vector<int>&d){
        int m=o.m;
        assert(int(d.size())==m);
        ready=d;
        prefix.assign(m+1,0);
        suffix.assign(m+1,0);
        for(int i=1;i<=m;i++){
            prefix[i]=i==1?0:std::max(prefix[i-1],ready[o.Z[i-2]]);
            suffix[i]=std::max(suffix[i-1],ready[o.Z[m-i]]);
        }
        complete.clear();
        for(int j=0;j<m;){
            int k=o.seg[complete.size()],at=0;
            for(;j<k;j++)at=std::max(at,ready[o.Z[j]]);
            complete.push_back(at);
        }
        std::sort(complete.begin(),complete.end());
    }
    // Demand order by T group or whole part. The simulated requester only
    // asks for the group of its current state after reaching it. A real
    // implementation owes an inverse from the state to this group.
    void ask(int h){
        vector<int>d(o.m);
        groups=0;int issued=0;
        for(int j=0;j<o.m;j++){
            int t=o.Z[j];
            if(d[t])continue;
            int l=h?t/h*h:t,r=h?std::min(o.m,l+h):o.part[t];
            if(!h)while(l>0&&o.part[l-1]==r)l--;
            issued+=r-l;groups++;
            std::fill(d.begin()+l,d.begin()+r,issued);
        }
        assert(issued==o.m);set(d);
    }
    void fixed(bool T){
        vector<int>d(o.m);
        groups=o.m;
        for(int k=0;k<o.m;k++)d[k]=(T?k:o.Q[k])+1;
        set(d);
    }
    static int at(const vector<int>&v,int b){
        return int(std::upper_bound(v.begin(),v.end(),b)-v.begin());
    }
    int reaches(int d)const{return at(prefix,d)-1;}
    int before(int d)const{return at(suffix,d)-1;}
    int last()const{return prefix.back();}
    int first(int amount)const{
        if(!amount)return 0;
        auto it=std::lower_bound(o.bytes.begin(),o.bytes.end(),amount);
        return it==o.bytes.end()?-1:prefix[it-o.bytes.begin()];
    }
};
} // namespace release

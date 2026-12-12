#pragma once
#include "geometry.hpp"

namespace adjacent {
// No per-word tally or individual matching.
template<class Allocator>
bool allocate(const vector<Band>&bs,const Tallies&c,Colour f,int g,int reserve,
              bool pack,Allocator&put){
    const int width=65536/f.r;
    vector<int> last(f.r*f.r,-1),used(f.r*f.r);
    size_t j=0;
    int k=c.at(j).n,t=0;
    for(auto b:bs){
        int s=b.source;
        while(t<b.end){
            int h=std::min({k,b.end-t,f.right(s)-s});
            int p=f(s),q=c[j].p,z=p*f.r+q;
            assert(h>0);
            int &a=used[z];
            if(!pack||last[z]!=b.code){a=(a+g-1)&-g;last[z]=b.code;}
            if(a+h>width-(q==f.r-1?reserve:0))return false;
            put(p*65536+q*width+a,s,h,c[j].a,b.code);
            a+=h;
            k-=h;
            if(k==0&&++j<c.size())k=c[j].n;
            t+=h;s+=h;
        }
    }
    assert(j==c.size());
    return true;
}
struct Queue{
    int x,len;
};
struct Forward{
    vector<H> link,label,N;
    std::array<vector<Queue>,256> heads;
    int start=0,width=0,parts=0,spent=0,code=0,room=0;
    int step(int prev,int low)const{return (prev&65535)/width*65536+low;}
    bool build(const Data&d, Colour f,int g,int reserve,bool pack){
        if(d.dict.size()>65536)return false;
        width=65536/f.r;
        assert(width*f.r==65536);
        link.resize(65536*f.r);
        label.resize(65536*f.r/g);
        N.resize(d.m);
        for(auto&v:heads)v.clear();
        // Account for occupied aligned ranges independently of dead space.
        vector<int> extent(f.r*f.r,0);
        parts=0;
        auto put=[&](int x,int s,int n,int c,int w){
            assert(c==d.dict[w].back());
            std::iota(N.begin()+s,N.begin()+s+n,H(x));
            std::fill(label.begin()+x/g,label.begin()+(x+n+g-1)/g,H(w));
            heads[c].push_back({x,n});
            parts++;
            extent[x/width]=x%width+n;
        };
        if(!allocate(d.bands,count(d.letters,f),f,g,reserve,pack,put))return false;
        start=f(d.mark)*65536+N[d.mark];
        // Only now reveal any individual letter occurrences.
        std::array<int,256> q{};
        for(int j=0;j<d.m;j++){
            int c=d.letters[j];auto&u=heads[c].at(q[c]);
            link[u.x++]=N[j];
            if(!--u.len)q[c]++;
        }
        spent=code=0;room=width;
        for(int z=0;z<f.r*f.r;z++){
            int n=extent[z];
            spent+=(n+31)/32;
            code+=(n+g*32-1)/(g*32);
            if(z%f.r==f.r-1)room=std::min(room,width-n);
        }
        return true;
    }
    void verify(const Data&d,Colour f,int g)const{
        // Independently resolve Q. Test every state and the exact name.
        vector<int> Q(d.m);
        std::array<int,256> freq{};
        for(int c:d.letters)freq[c]++;
        int total=0;
        for(int&h:freq){int i=h;h=total;total+=i;}
        for(int i=0;i<d.m;i++)Q[freq[d.letters[i]]++]=i;
        vector<Byte> used(link.size(),0);
        int t=0;
        auto addr=[&](int s){return f(s)*65536+N.at(s);};
        for(auto b:d.bands){
            int s=b.source;
            for(;t<b.end;t++,s++){
                int x=addr(s);
                assert(!used[x]);used[x]=1;
                assert(label.at(x/g)==b.code);
                assert(step(x,link[x])==addr(Q[t]));
            }
        }
        int l=0,r=0;
        for(size_t j=0;j<used.size();j+=32)l+=std::count(used.begin()+j,used.begin()+j+32,1)>0;
        for(size_t j=0;j<used.size();j+=g*32)r+=std::count(used.begin()+j,used.begin()+j+g*32,1)>0;
        assert(t==d.m&&addr(d.mark)==start&&l==spent&&r==code);
    }
    Bytes spell(const Data&d,int g)const{
        vector<H> tape;int x=start;
        do{
            tape.push_back(x&65535);x=step(x,link[x]);
        }while(x!=start&&tape.size()<=size_t(d.m));
        assert(int(tape.size())==d.m);
        H prev=tape.back();
        Bytes out;
        int cnt=0;
        for(auto v:tape){
            for(Byte c:d.dict[label[step(prev,v)/g]]){
                if(cnt==4){out.insert(out.end(),c,out.back());cnt=0;continue;}
                cnt=cnt&&out.back()==c?cnt+1:1;
                out.push_back(c);
            }
            prev=v;
        }
        assert(cnt!=4);return out;
    }
};
}

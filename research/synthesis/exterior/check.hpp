#pragma once
#include "band.hpp"
#include "../anonymous/test_tape.hpp"
namespace exterior {
using dilate::Section;
// Pay for establishing the missing exterior transitions, their
// lookup, expansion, run handling and final closure separately.
struct Decode {
    const Section& s;
    const Book& a;
    vector<Vertex> t;
    vector<int> lookup;
    Decode(const Section& u,const Book& book,vector<Vertex> d):s(u),a(book),t(std::move(d)),lookup(u.queue.size(),-1){
        int i=0;
        for(auto z:t){
            for(int j=0;j<z.w;j++){
                assert(lookup.at(z.l+j)<0);lookup[z.l+j]=i;
            }
            ++i;
        }
    }
    std::optional<Bytes> emit(int n)const{
        int r=s.root,last=-1,k=0,total=0;
        vector<int> stack;Bytes b;
        auto put=[&](int x){
            ++total;
            if(k==4){b.insert(b.end(),x,Byte(last));k=0;last=-1;}
            else{k=last==x?k+1:1;last=x;b.push_back(x);}
        };
        for(int j=0;j<int(s.queue.size());j++){
            if(j&&r==s.root)return {};
            auto x=t.at(lookup.at(r));
            if(x.word)stack.push_back(x.word);
            while(!stack.empty()){
                int i=stack.back();stack.pop_back();
                if(i<=256){assert(i>0);put(i-1);}
                else{auto y=a.rules[i];stack.push_back(y.rest);stack.push_back(y.first);}
            }
            int f=x.f+r-x.l;
            put(s.terminal.at(f));r=s.queue.at(f);
        }
        if(r!=s.root||total!=n||k==4)return {};
        return b;
    }
};
// Dense partial paths, deliberately using the identity of *each*
// internal strip as well as the emitted letter. Compare all
// physical starts and maximality on both sides.
inline void audit(const Bands& h){
    int n=h.n;
    vector<int> in(n,-1),out(n,-1),entry(n,-1),exit(n,-1);
    int r=0;
    for(auto e:h.a[0].e){
        for(int k=0;k<e.next-e.x;k++){
            assert(in[e.x+k]<0&&out[e.other+k]<0);
            in[e.x+k]=out[e.other+k]=r;
        }
        ++r;
    }
    for(int i=0;i<int(h.v.size());i++){
        auto z=h.v[i];if(!z.w)continue;
        for(int k=0;k<z.w;k++){
            assert(entry[z.l+k]<0&&exit[z.f+k]<0);
            entry[z.l+k]=exit[z.f+k]=i;
        }
    }
    vector<vector<int>> names(n);
    vector<char> seen(n);
    int area=0;
    for(int i=0;i<n;i++){
        assert((entry[i]<0)==(in[i]>=0)&&(exit[i]<0)==(out[i]>=0));
        if(in[i]>=0)continue;
        int x=i;Bytes b;
        while(out[x]>=0){
            assert(!seen[x]);seen[x]=1;++area;
            int j=out[x];auto e=h.a[0].e[j];
            names[i].push_back(j);b.push_back(e.word-1);
            x+=e.x-e.other;
        }
        auto z=h.v[entry[i]];assert(x==z.f+i-z.l);
        Bytes y;if(z.word)h.book.spell(z.word,y);assert(y==b);
        if(i&&in[i-1]<0)
            assert((names[i]==names[i-1])==(entry[i]==entry[i-1]));
    }
    assert(area==n-h.m);
}
}

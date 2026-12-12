#pragma once
#include "height.hpp"
namespace turns {
// An edit inserts w copies of letter a just before old place k.
// Equal k are applied in order, counting only old places.
struct Edit {int k,w,a;};
using Edits=vector<Edit>;
struct Group {int letter,height,sign;};
struct Invert {
    Measures& b;
    ColumnWord out;
    vector<Group> abc;
    vector<vector<suffix::Run>> slot;
    vector<int> label,breaks;
    explicit Invert(Measures& b):b(b){}
    // Insert X into the result of inserting Y. Advancing within a
    // survivor-free interval in Y costs no old places.
    Edits merge(const Edits& x,const Edits& y){
        int j=0,used=0,extra=0;
        Edits z;z.reserve(x.size()+y.size());
        auto copy=[&](int k){
            if(!k)return;
            auto u=y[j];
            z.push_back({u.k,k,u.a});extra+=k;used+=k;
            if(used==u.w){used=0;++j;}else ++b.splits;
        };
        for(auto u:x){
            while(j<int(y.size())&&y[j].k+extra<u.k)
                copy(std::min(u.k-y[j].k-extra,y[j].w-used));
            assert(u.k>=extra);
            z.push_back({u.k-extra,u.w,u.a});
        }
        while(j<int(y.size()))copy(y[j].w-used);
        b.work+=z.size();
        return z;
    }
    Edits inverse(const Side& s,int l,int r){
        if(l+1<r){
            int t=(l+r)/2;
            auto left=inverse(s,l,t);
            return merge(left,inverse(s,t,r));
        }
        Edits z;
        for(int i=breaks[l];i<breaks[r];i++){
            auto v=s.code[i];
            assert(z.empty()||z.back().k<=v.rank);
            z.push_back({v.rank,v.w,label[i]});
        }
        return z;
    }
    void side(int a,const Side& s){
        if(!s.entries)return;
        label.resize(s.code.size());
        int last=-1;
        for(int i=0;i<int(s.code.size());i++){
            int j=s.reversed?s.code.size()-1-i:i;
            auto u=s.code[j];
            if(last!=u.height){
                abc.push_back({a,u.height,s.reversed?1:-1});
                out.size.push_back(0);last=u.height;
            }
            out.size.back()+=u.w;label[j]=abc.size()-1;
        }
        breaks.clear();
        for(int i=0;i<int(s.code.size());i++)
            if(!i||label[i]!=label[i-1])breaks.push_back(i);
        breaks.push_back(s.code.size());
        auto v=inverse(s,0,int(breaks.size())-1);
        assert(v.size()<=2*s.code.size()-1);
        b.pieces+=v.size();
        if(s.reversed)std::reverse(v.begin(),v.end());
        auto& z=slot[a];
        for(auto h:v){
            assert(!h.k);
            if(!z.empty()&&z.back().a==h.a)z.back().w+=h.w;
            else{z.push_back({h.a,h.w});++b.orders;}
        }
    }
    void apply(const Plateau& p){
        out.p=p.root;out.offset=p.offset;
        slot.resize(p.z.size());
        for(const auto& a:p.z){
            side(a.letter,a.left);side(a.letter,a.right);
        }
        vector<int> next(slot.size());
        for(auto r:p.external){
            int& j=next[r.a];
            while(r.w){
                auto& z=slot[r.a].at(j);
                int k=std::min(r.w,z.w);out.add(z.a,k);
                if(!(z.w-=k))++j;
                r.w-=k;++b.assign;
            }
        }
        for(int a=0;a<int(slot.size());a++)assert(next[a]==int(slot[a].size()));
        assert(out.n==p.m&&abc.size()==size_t(b.groups));
    }
};
}

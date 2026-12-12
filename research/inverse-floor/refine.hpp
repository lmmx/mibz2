#pragma once
#include "variable.hpp"
namespace refinement{
using namespace variable;
// Cell and fibre masks use the local index within a group of at most
// sixteen vertices. No explicit edges are needed outside the event list.
struct Partition{
    const Spectrum*s=nullptr;
    V<u> bit,root,image,cell,scratch,vertices,bases;
    u n=0,p=0;
    void init(const Spectrum&v){
        s=&v;n=v.n;
        bit.assign(n,0);root.resize(n);image.resize(n);
        scratch.resize(n);
        for(auto&t:v.positions){
            assert(t.size()<=16);
            for(u j=0;j<t.size();j++)bit[t[j]]=1u<<j;
        }
        cell=bit;root=bit;
    }
    u plus(u x)const{return (x+p)%n;}
    u minus(u x)const{return (x+n-p)%n;}
    u distance(u x,bool back)const{
        u y=x,k=0;
        for(;;){
            y=back?minus(y):plus(y);
            if(s->label[y]!=s->label[x])return k;
            if(y==x)return 16;
            k++;
        }
    }
    void setup(const V<variable::Pair>&pairs,u from,u end,u mode){
        p=pairs[from].p;
        vertices.clear();bases.clear();
        // Test immutable tags only when the plain targets tie.
        auto admit=[&](u x){
            if(root[x]==bit[x]){
                vertices.push_back(x);
                image[x]=bit[plus(x)];
            }
        };
        for(u j=from;j<end;j++){
            auto [step,a,b]=pairs[j];assert(step==p);
            if((mode&1)&&distance(a,false)!=distance(b,false))continue;
            if((mode&2)&&distance(a,true)!=distance(b,true))continue;
            admit(a);admit(b);
            root[a]|=bit[b];root[b]|=bit[a];
            image[a]|=bit[plus(b)];image[b]|=bit[plus(a)];
        }
        for(u x:vertices){
            assert(std::popcount(root[x])==std::popcount(image[x]));
            cell[x]=root[x];
            if(bit[x]==(root[x]&-root[x]))bases.push_back(x);
        }
    }
    template<class F> void each(u x,F&&f)const{
        auto&t=s->positions[s->label[x]];
        for(auto m=root[x];m;m&=m-1){
            auto y=t[std::countr_zero(m)];
            assert(root[y]==root[x]&&image[y]==image[x]);
            f(y);
        }
    }
    struct Result{u initial=0,left=0,depth=0,cells=0;};
    Result solve(bool weak){
        Result a;a.initial=vertices.size();
        for(u x:vertices)cell[x]=root[x];
        for(;;){
            bool changed=false;
            for(u x:bases){
                bool legal=true;
                each(x,[&](u y){
                    auto z=plus(y);scratch[y]=cell[y];
                    if(weak?cell[z]!=bit[z]:(cell[z]&~image[x])!=0)legal=false;
                });
                if(!legal)continue;
                each(x,[&](u y){
                    u mask=0;
                    each(x,[&](u z){
                        if(cell[plus(y)]==cell[plus(z)])mask|=bit[z];
                    });
                    assert((mask&cell[y])==mask);
                    changed|=scratch[y]!=mask;scratch[y]=mask;
                });
            }
            if(!changed)break;
            for(u x:vertices)cell[x]=scratch[x];
            a.depth++;
        }
        for(u x:vertices)if(cell[x]!=bit[x]){
            a.left++;a.cells+=bit[x]==(cell[x]&-cell[x]);
        }
        return a;
    }
    void release(){for(u x:vertices)cell[x]=root[x]=bit[x];}
};
}

#pragma once
#include "query.hpp"
namespace previous{
// Independent dense audit from the original raw geometry.
struct Gaps{
    int n,r;
    VI link,owner;
    Bytes inner,arrive;
    explicit Gaps(const Search&s):n(s.n),r(s.base.size()),link(n),owner(n),inner(n),arrive(n){
        for(int j=0;j<r;j++){
            auto a=s.base[j];
            for(int i=a.begin;i<a.end;i++){
                owner[i]=j;link[i]=i+a.delta;
                if(i>a.begin)inner[i]=arrive[link[i]]=1;
            }
        }
    }
    struct Totals{int chains=0,one=0,literal=0,calls=0,record=0,parent=0,most=0;};
    Totals count(const Search&s)const{
        Totals z;z.literal=r;z.calls=r;
        VI word,stack;Bytes right;
        int all=0;
        for(int j=0;j<n;j++)if(inner[j]&&!arrive[j]){
            int x=j;word.clear();z.chains++;
            do{
                word.push_back(s.base[owner[x]].priority);
                x=link[x];all++;
            }while(inner[x]);
            z.most=max(z.most,int(word.size()));
            int high=-1;right.resize(word.size());
            z.one+=word.size()==1;
            for(int i=int(word.size());i-->0;){
                right[i]=word[i]>high;
                z.literal+=right[i];
                high=max(high,word[i]);
            }
            stack.clear();
            for(int i=0;i<int(word.size());i++){
                int h=word[i];
                while(!stack.empty()&&word[stack.back()]<=h)stack.pop_back();
                if(stack.empty()){z.record++;z.calls++;}
                else if(right[stack.back()]){z.parent++;z.calls++;}
                stack.push_back(i);
            }
        }
        assert(all==n-r);
        return z;
    }
};
}

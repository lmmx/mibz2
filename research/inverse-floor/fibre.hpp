#pragma once
#include "confluent.hpp"
namespace boundary {
using namespace confluent;
struct Rule{
    bool tail=false;u cut=0;
    bool stop(u y)const{return (y<cut)!=tail;}
};
struct First{
    std::array<Rule,256> table;
    bool stop(u x,b c)const{return table[c].stop(x);}
    // For unequal lengths, a completed word is compared to a
    // continuation using just its own final letter.
    int compare(const Bytes&v,const Bytes&w)const{
        u a=std::min(v.size(),w.size());
        for(u j=0;j<a;j++)if(v[j]!=w[j])return v[j]<w[j]?-1:1;
        if(v.size()==w.size())return 0;
        return ((v.size()<w.size())!=table[v[a-1]].tail)?-1:1;
    }
};
struct Bounds {
    struct Entry{u x,y;};
    // Increasing L run starts with cumulative letter count.
    std::array<V<Entry>,256> runs;
    std::array<u,256> c,h,first,last,num;
    V<u> alphabet;
    u n=0;
    u count(u letter,u x)const{
        const auto&v=runs[letter];
        auto it=std::lower_bound(v.begin(),v.end(),x,[](auto r,u t){return r.x<t;});
        if(it==v.begin())return 0;
        auto r=it[-1];
        return std::min(it==v.end()?h[letter]:it->y,r.y+x-r.x);
    }
    u at(u letter,u x)const{
        const auto&v=runs[letter];u p=x-c[letter];
        assert(p<h[letter]);
        auto r=std::upper_bound(v.begin(),v.end(),p,[](u t,auto r){return t<r.y;})[-1];
        return r.x+p-r.y;
    }
    void make(const V<layers::Input>&r){
        for(u b:alphabet)runs[b].clear();
        h.fill(0);alphabet.clear();n=0;
        for(auto e:r){
            auto b=e.letter;
            if(!h[b])alphabet.push_back(b);
            runs[b].push_back({n,h[b]});h[b]+=e.length;n+=e.length;
        }
        std::exclusive_scan(h.begin(),h.end(),c.begin(),0u);
        num.fill(0);first.fill(n);last.fill(0);
        for(u b:alphabet){
            u lo=c[b],hi=lo+h[b];
            for(u i=1;i<4;i++){
                lo=c[b]+count(b,lo);hi=c[b]+count(b,hi);
            }
            assert(lo<=hi);num[b]=hi-lo;
            if(hi==lo)continue;
            --hi;
            for(u i=0;i<4;i++){lo=at(b,lo);hi=at(b,hi);}
            first[b]=lo;last[b]=hi+1;
        }
    }
    First policy(u style,bool tail,u qty)const{
        First v;
        for(u b=0;b<256;b++){
            auto t=tail?n-qty:qty;
            if(style>=1)t=tail?std::max(t,c[b]+h[b]):std::min(t,c[b]);
            if(style>=2)t=tail?std::max(t,last[b]):std::min(t,first[b]);
            v.table[b]={tail,t};
        }
        return v;
    }
    void verify(const Bytes&l,const V<u>&lf)const{
        decltype(num) amount{},f,g{};f.fill(n);
        for(u y=0;y<n;y++){
            auto t=y;auto b=l[t];u j=0;
            while(j<4&&l[t]==b){j++;t=lf[t];}
            if(j==4){
                amount[b]++;f[b]=std::min(f[b],y);g[b]=y+1;
            }
        }
        assert(amount==num&&f==first&&g==last);
    }
};
struct Raw{
    V<u> psi,lf;
    Bytes l,in;
    V<layers::Input> r;
    Bounds rules;
    void assign(const Bytes&letters){
        l=letters;u n=l.size();
        std::array<u,256> c{};
        for(u a:l)c[a]++;
        std::exclusive_scan(c.begin(),c.end(),c.begin(),0u);
        psi.resize(n);lf.resize(n);
        r.clear();
        for(u j=0;j<n;j++){
            lf[j]=c[l[j]]++;psi[lf[j]]=j;
            if(!r.empty()&&r.back().letter==l[j])r.back().length++;
            else r.push_back({1,l[j]});
        }
        rules.make(r);rules.verify(l,lf);
    }
    bool single()const{
        u q=1;for(u i=psi[0];i;i=psi[i])++q;
        return q==l.size();
    }
    u select(const First&f){
        in.resize(l.size());u amount=0;
        for(u y=0;y<l.size();y++)amount+=(in[y]=f.stop(y,l[y]));
        return amount;
    }
};
}

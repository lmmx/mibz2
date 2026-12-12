#pragma once
#include "phrases.hpp"
#include <string_view>
#include <map>
namespace burst {
// Destination order is suffix order. Reading only the words reaching
// depth k gives the sorted list of length-k prefixes for free.
struct Lexical {
    struct Class {u at,n,copies,first;};
    struct Hit {u at,id;};
    struct Stat {
        u words=0,separate=0,covered=0,single=0,refs=0,unresolved=0,
          literal=0,extra=0,ops=0,bytes=0,spans=0;
    };
    V<Class> word;
    V<Hit> hits;
    V<u> last,rep,parent,work,chain;
    Bytes pool;
    u seen=0,compare=0,checked=0,maybe=0;
    std::string_view view(u key)const{
        auto z=word[key];
        return {reinterpret_cast<const char*>(pool.data()+z.at),z.n};
    }
    // Materialised comparison strings are construction scratch only.
    void prepare(const Meridian&b,bool terminal,bool verify,bool class_only=false){
        seen=compare=checked=maybe=0;
        pool.clear();word.clear();hits.clear();last.clear();rep.assign(b.bands.size(),inf);
        u i=0;
        while(i<b.q.m){
            auto id=b.perm[i].band;
            auto&t=b.bands[id];
            assert(t.dst==i&&t.width);
            i+=t.width;
            if(t.begin==t.end)continue;
            u at=pool.size();
            for(u j=t.end;j>t.begin;){
                auto&z=b.q.p[b.direct[--j]];
                auto p=b.z.pool.data()+z.start;
                pool.insert(pool.end(),p,p+z.len);
            }
            if(terminal)pool.push_back(burst::b(t.label));
            u length=pool.size()-at;
            ++seen;
            if(length>=last.size())last.resize(length+1,inf);
            auto&k=last[length];bool same=false;
            if(k!=inf){
                ++compare;maybe+=length;
                auto before=pool.data()+word[k].at,after=pool.data()+at;
                int cmp=std::memcmp(before,after,length);
                assert(cmp<=0);
                same=cmp==0;
            }
            if(!same){k=word.size();word.push_back({at,length,t.width,inf});}
            else word[k].copies+=t.width;
            rep[id]=k;
        }
        if(class_only)return;
        u pos=0,x=b.q.mark;
        for(u j=0;j<b.q.m;j++){
            auto t=b.perm[x];x=t.next;
            u k=rep[t.band];
            if(k!=inf){
                hits.push_back({pos,k});
                word[k].first=std::min(word[k].first,pos);
                pos+=word[k].n+u(!terminal);
            }else ++pos;
        }
        assert(pos==b.q.n);
        if(verify){
            std::map<std::string_view,u> check;
            for(u id=0;id<word.size();id++)assert(check.emplace(view(id),id).second);
            V<u> mult(word.size(),0);
            for(auto h:hits){
                ++mult[h.id];
                auto w=view(h.id);
                assert(h.at+w.size()<=b.q.n);
            }
            for(u k=0;k<word.size();k++)assert(mult[k]==word[k].copies);
        }
    }
    bool selected(u id,bool rate,u gate)const{
        auto t=word[id];
        return Phrases::choose(t.n,t.copies,false,rate,gate);
    }
    void select(bool rate,u gate,bool prefix,bool singles,bool verify){
        parent.resize(word.size());
        for(u k=0;k<word.size();k++)
            parent[k]=selected(k,rate,gate)?k:inf;
        if(!prefix)return;
        auto candidate=[&](u i){auto t=word[i];return singles&&t.copies==1&&t.n>=8;};
        for(u side=0;side<2;side++){
            work.clear();
            for(u j=0;j<word.size();j++){
                u i=side?word.size()-1-j:j;
                u n=word[i].n,k=inf;bool keep=selected(i,rate,gate);
                if(keep){
                    while(!work.empty()&&word[work.back()].n<=n)work.pop_back();
                    if(!work.empty())k=work.back();
                    work.push_back(i);
                }else if(candidate(i)){
                    auto u0=std::lower_bound(work.begin(),work.end(),n,[&](u id,u v){return word[id].n>v;});
                    if(u0!=work.begin())k=*std::prev(u0);
                }else continue;
                if(k!=inf&&(parent[i]==inf||parent[i]==i)&&view(k).starts_with(view(i)))
                    parent[i]=k;
            }
        }
        if(verify){
            std::map<std::string_view,u> selected_words;
            for(u i=0;i<word.size();i++)if(selected(i,rate,gate))selected_words.emplace(view(i),i);
            for(u i=0;i<word.size();i++)if(selected(i,rate,gate)||candidate(i)){
                auto q=selected_words.upper_bound(view(i));
                bool exists=q!=selected_words.end()&&q->first.starts_with(view(i));
                assert(exists==(parent[i]!=inf&&parent[i]!=i));++checked;
            }
        }
        for(u k=0;k<word.size();k++)if(parent[k]!=inf&&parent[k]!=k){
            chain.clear();auto i=k;
            while(parent[i]!=i){
                auto y=parent[i];assert(y!=inf&&word[y].n>word[i].n);
                chain.push_back(i);i=y;
            }
            for(auto x:chain)parent[x]=i;
            if(verify)assert(view(i).starts_with(view(k)));
        }
    }
    Stat price(const Meridian&b,bool first)const{
        Stat s;
        for(u k=0;k<word.size();k++){
            if(parent[k]==inf)continue;
            ++s.words;
            if(parent[k]!=k){
                ++s.covered;s.single+=word[k].copies==1;
            }else{
                ++s.separate;
                if(!first)s.extra+=word[k].n;
            }
        }
        u i=0,cut=0;
        auto pay=[&](u n){
            if(!n)return;
            s.spans++;
            s.ops+=(n+31)/32;
            while(cut<b.edits.size()&&b.edits[cut]<i+n){
                u v=b.edits[cut++]-i;assert(v<n);
                if(v%32)s.ops++;
                if(v%32!=31&&v+1<n)s.ops++;
                --s.ops;
            }
            i+=n;
        };
        for(auto t:hits){
            u r=parent[t.id];
            if(r==inf)continue;
            if(first){
                if(r==t.id&&word[r].first==t.at)continue;
                s.unresolved+=word[r].first>t.at;
            }
            ++s.refs;
            assert(t.at>=i);
            s.literal+=t.at-i;pay(t.at-i);pay(word[t.id].n);
        }
        s.literal+=b.q.n-i;pay(b.q.n-i);
        assert(cut==b.edits.size());
        s.bytes=s.literal+s.extra+4*s.ops+32+8*b.edits.size();
        return s;
    }
};
}

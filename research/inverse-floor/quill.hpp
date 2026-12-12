#pragma once
#include "lexical.hpp"
namespace burst {
// All BG arms include the last (thin) letter. Spelling equality does
// not determine the marker, which stays attached to its original band.
struct Quill {
    struct Stop {u command,at;};
    V<u> itinerary,home,ops;
    V<Stop> cuts;
    Bytes src;
    u ahead=0,pos=0;
    bool order(Meridian&b,Lexical&p){
        itinerary.clear();p.hits.clear();b.edits.clear();
        u x=b.q.mark,at=0,candidates=0;
        for(u j=0;j<b.q.m;j++){
            if(j&&x==b.q.mark)return false;
            auto t=b.perm[x];x=t.next;itinerary.push_back(t.band);
            auto k=p.rep[t.band];
            if(k!=inf){
                p.hits.push_back({at,k});
                auto&w=p.word[k];w.first=std::min(w.first,at);
                at+=w.n;
            }else ++at;
            if(b.bands[t.band].label&512){
                ++candidates;
                u start=at-1;
                if((b.edits.empty()||start>b.edits.back())&&start+4<=b.q.n){
                    if(start+4==b.q.n)return false;
                    b.edits.push_back(start+4);
                }
            }
        }
        return x==b.q.mark&&candidates==b.ord.starts&&at==b.q.n;
    }
    void prepare(const Lexical&p,bool cover){
        home.assign(p.word.size(),inf);
        if(!cover)return;
        u deleted=0;
        for(auto t:p.hits){
            auto i=t.id,k=p.parent[i];
            if(k==inf)continue;
            if(k==i&&home[i]==inf)home[i]=t.at-deleted;
            else deleted+=p.word[i].n;
        }
    }
    void send(const V<u>&edits,u at,u n){
        while(n){
            u w=std::min(32u,n),end=pos+w,tail=at+w;
            n-=w;
            while(cuts.size()<edits.size()&&edits[cuts.size()]<end){
                auto l=edits[cuts.size()]-pos;
                assert(l<32);
                if(l)ops.push_back((at<<6)|l);
                cuts.push_back({u(ops.size()),at+l});
                pos+=l+1;at+=l+1;
            }
            if(end>pos)ops.push_back((at<<6)|(end-pos));
            pos=end;at=tail;
        }
    }
    void issue(const Meridian&b,const Lexical&p,bool cover){
        pos=ahead=0;
        cuts.clear();src.clear();ops.clear();
        u first=0;
        for(auto band:itinerary){
            u k=p.rep[band];
            if(k==inf){src.push_back(burst::b(b.bands[band].label));continue;}
            auto w=p.word[k];u root=p.parent[k],at=pos+(src.size()-first);
            if(root!=inf){
                if(!cover){
                    // No hit list, future position or covering word is
                    // consulted in this branch. The first use pays itself.
                    assert(root==k);
                    if(home[root]==inf){home[root]=src.size();}
                    else{
                        send(b.edits,first,src.size()-first);first=src.size();
                        send(b.edits,home[root],w.n);continue;
                    }
                }else if(root==k&&w.first==at)assert(home[k]==src.size());
                else{
                    ahead+=p.word[root].first>at;
                    assert(home[root]!=inf);
                    send(b.edits,first,src.size()-first);first=src.size();
                    send(b.edits,home[root],w.n);continue;
                }
            }
            auto s=p.pool.data()+w.at;src.insert(src.end(),s,s+w.n);
        }
        send(b.edits,first,src.size()-first);
        src.resize(src.size()+32);
        assert(pos==b.q.n&&cuts.size()==b.edits.size());
    }
    void check(const Input&s,const Meridian&b,const Lexical&p)const{
        auto predicted=p.price(b,true);
        assert(src.size()==32+predicted.literal&&ops.size()==predicted.ops);
        assert(ahead==predicted.unresolved);
        u at=0,i=0;
        for(u j=0;j<=ops.size();j++){
            while(i<cuts.size()&&cuts[i].command==j){
                auto v=cuts[i].at;
                assert(v<src.size()-32&&b.edits[i]==at&&src[v]==s.truth[at]);++i;++at;
            }
            if(j==ops.size())break;
            auto y=ops[j],x=y>>6,n=y&63;
            assert(x+n<=src.size()-32&&n&&n<=32&&at+n<=s.n);
            assert(!std::memcmp(src.data()+x,s.truth.data()+at,n));at+=n;
        }
        assert(at==s.n&&i==cuts.size());
    }
    void write(std::ostream&out,u index)const{
        auto put=[&](u v){out.write(reinterpret_cast<char*>(&v),4);};
        put(index);put(pos);put(src.size());put(ops.size());put(cuts.size());
        static_assert(sizeof(Stop)==8);
        out.write(reinterpret_cast<const char*>(src.data()),src.size());
        out.write(reinterpret_cast<const char*>(ops.data()),4*ops.size());
        out.write(reinterpret_cast<const char*>(cuts.data()),8*cuts.size());
        assert(out);
    }
    wide size()const{return src.size()+ops.size()*4+cuts.size()*8;}
};
}

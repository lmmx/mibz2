#pragma once
#include "blinds.hpp"
#include "weighted.hpp"
namespace switches{
using namespace blinds;
struct Pair{
    u j,x; // entropy symbol and L row
    bool get(const Tape&t)const{return t[j]>=t[j+1];}
    static void reflect(u&v,u&w,u&h){
        bool low=v<w;
        std::swap(v,w);
        if(low)++w;else --v;
        h=5-h;
    }
    void flip(Tape&t)const{reflect(t[j],t[j+1],t[j+3]);}
    static bool eligible(u j,const Block&z,const Tape&t){
        u a=t[j],b=t[j+1],d=t[j+3];
        if(a<2||b<3||t[j+2]<3||(d!=2&&d!=3))return false;
        auto equal=[&](u k,u other){
            const auto&tab=z.book(j+k);
            return tab.len[t[j+k]]==tab.len[other];
        };
        reflect(a,b,d);return equal(0,a)&&equal(1,b)&&equal(3,d);
    }
    bool sibling(const Block&z,const Tape&t)const{
        u a=t[j],b=t[j+1],d=t[j+3];reflect(a,b,d);
        auto share=[&](u k,u other){
            const auto&tab=z.book(j+k);
            return (tab.code[t[j+k]]^tab.code[other])==1;
        };
        return b==t[j+1]&&share(0,a)&&share(3,d);
    }
    bool operator==(const Pair&)const=default;
};
inline void column(const Front&alphabet,const Tape&symbols,Bytes&l){
    Front live=alphabet;u power=1;l.clear();
    for(u i=0;i+1<symbols.size();i++){
        u v=symbols[i];
        if(v<2){l.insert(l.end(),power*(v+1),live.s[0]);power*=2;}
        else{power=1;l.push_back(live.pop(v-1));}
    }
    assert(symbols.back()==alphabet.n+1);
}
struct Hidden{
    V<Pair> pairs;
    Tape known;
    u eligible=0,common=0,safe=0,equal=0,shortcuts=0;
    // Inputs: primary and Huffman header from z, *only* the
    // supplied symbols from t. No z.l, bits, runs, decoded truth.
    // First normalise all locally flippable pairs under identity.
    // Restore unsafe choices in two phases to ensure the filter
    // itself is invariant under every retained switch.
    Bytes project(const Block&z,const Tape&t,u cap,bool verify){
        known=t;V<Pair> local;
        for(u j=0;j+4<t.size();j+=4){
            bool ok=Pair::eligible(j,z,t);
            if(verify){
                Choice c;c.classify(z,j,0,std::span(t).subspan(j,4));
                assert(ok==(c.items.size()==2));
                if(ok){
                    auto v=c.items[c.actual].words;
                    Pair{0,0}.flip(v);
                    assert(v==c.items[c.actual^1].words);
                }
            }
            if(!ok)continue;
            Pair p{j,0};local.push_back(p);if(p.get(t))p.flip(known);
        }
        Bytes l;column(z.used,known,l);
        Basis r;r.build(l,known);
        auto restore=[&](Pair p){
            if(p.get(t)){
                p.flip(known);std::swap(l[p.x],l[p.x+1]);
                std::swap(r.lf[p.x],r.lf[p.x+1]); // distinct adjacent letters
            }
        };
        V<Pair> distinct,viable;Choice c;
        for(auto p:local){
            c.x=p.x=r.where[p.j];
            if(c.common(z.p,r.f,l))distinct.push_back(p);else restore(p);
        }
        for(auto p:distinct){
            c.x=p.x;
            if(c.safe(l,r.lf))viable.push_back(p);
        }
        eligible=local.size();common=distinct.size();safe=viable.size();
        equal=shortcuts=0;
        for(auto p:viable){equal+=p.sibling(z,t);shortcuts+=t[p.j]+1==t[p.j+1]||t[p.j]==t[p.j+1];}
        pairs.clear();Bytes side;
        if(viable.size()>=cap)pairs.assign(viable.end()-cap,viable.end());
        known=t;
        for(auto p:pairs){
            bool high=p.get(t);side.push_back(high);if(high)p.flip(known);
            assert(!p.get(known));
        }
        return side;
    }
    Tape reconstruct(const Bytes&side)const{
        assert(pairs.size()==side.size());Tape t=known;
        for(u j=0;j<side.size();j++)if(side[j])pairs[j].flip(t);
        return t;
    }
};
struct Render{
    struct Slice{u x,start,stop,next;weighted::Summary s;};
    Bytes loan;
    V<Slice> slices;
    Tape root; // slot 0 = primary, 2i+1 and 2i+2 for pair i
    u visits=0,maxspan=0,shorts=0,shortmass=0,empty=0;
    void make(const Front&alphabet,u p,const Tape&t,const V<Pair>&pairs){
        Bytes l;column(alphabet,t,l);Basis r;r.build(l,t);
        // Canonical Psi as a partial successor with all the unknown
        // ports opened. A code >=n says which slot enters next, up
        // to the unresolved switch, terminating at slot zero.
        u n=l.size();Tape go(n),starts{p};
        for(u x=0;x<n;x++)go[r.lf[x]]=x;
        for(auto v:pairs){
            assert(v.x==r.where[v.j]&&!v.get(t));
            starts.push_back(v.x);starts.push_back(v.x+1);
        }
        for(u k=0;k<starts.size();k++)go[r.lf[starts[k]]]=n+k;
        Tape order(starts.size());std::iota(order.begin(),order.end(),0u);
        std::sort(order.begin(),order.end(),[&](u i,u j){return starts[i]<starts[j];});
        loan.clear();slices.clear();root.resize(starts.size());visits=maxspan=shorts=shortmass=empty=0;
        for(u k:order){
            u x=starts[k],begin=loan.size(),span=0,height=0,last=256;
            weighted::Summary h;
            while(x<n){
                visits++;assert(visits<=n);span++;b a=r.f[x];x=go[x];
                if(height==4){h.emit(loan,b(last),a);height=0;last=256;}
                else{h.emit(loan,a,1);height=last==a?height+1:1;last=a;}
            }
            assert(height!=4&&h.raw==span);
            root[k]=slices.size();
            slices.push_back({starts[k],begin,u(loan.size()),x-n,h});
            if(span<32){shorts++;shortmass+=span;}
            empty+=begin==loan.size();
            maxspan=std::max(maxspan,span);
        }
        assert(visits==n);
    }
    // Consume a choice vector. No occurrence ranks, L or complete Psi.
    void take(const Bytes&side,const Bytes&truth,u crc,Tape&pos)const{
        u next=0;weighted::Summary h;pos.assign(root.size(),inf);
        for(u k=0;k<root.size();k++){
            u i=root[next];assert(pos[i]==inf);pos[i]=h.count;
            auto&r=slices[i];
            assert(h.count+r.s.count<=truth.size());
            assert(std::equal(loan.begin()+r.start,loan.begin()+r.stop,truth.begin()+h.count));
            h.append(r.s);next=r.next;
            if(next&&side.at((next-1)/2))next=((next-1)^1)+1;
        }
        assert(!next&&h.count==truth.size()&&h.final_crc()==crc);
    }
};
}

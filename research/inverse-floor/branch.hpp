#pragma once
// Build the first return to left-special contexts without an LF table,
// a primary, a sorted text orbit, or a collection of all contexts.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <cstring>
#include <numeric>
#include <vector>
namespace branch {
using namespace std;
using u=uint32_t;
using byte_t=uint8_t;
constexpr u none=~u(0), K=32;
template<class T>using V=vector<T>;
using Key=array<byte_t,K>;
struct Strip {u first,last;byte_t a;}; // half-open L run
struct Word {u len,left,right;Key head;};
struct Arc {u source,width,word,dst,slot;byte_t a;};
struct State{
    u lo,hi,left,right; // rank interval; inclusive runs at its ends
    u begin,end,in,past,base;
    Key key;
};
struct Graph {
    V<State> node;
    V<Arc> arc;
    V<u> incoming;
    u mass=0;
    void clear(){node.clear();arc.clear();incoming.clear();mass=0;}
};
struct Child{
    u lo,hi,left,right;
    u prior,first,last;  // parent; group of old arrivals
    u begin,end,in,past; // outgoing and incoming parts
    u keep;
    byte_t letter;
};
struct Part{u source,prior,width,link,output;};
struct Frame{u index,stop,label;};
struct Ring{u root,period;V<u> words;u width=0;};
// Rank interval moves forward in LF by 'delay' steps to another interval.
// Its orientation and the offsets of its members are unchanged.
struct Bridge{u lo,hi,to,delay;};
struct Position{u row;uint64_t shift;};
struct Stats{
    u depth,d,next,m,active,arcs,runs,spell,longest,children,parts,scanned,visits,new_nodes;
    uint64_t weighted;
};
struct Scratch{
    V<Child> kids;
    V<Part> part;
    V<u> front,back,instant;
    V<Frame> dfs;
    V<byte_t> seen;
    array<u,256> head{},rem{},touched{},amount{};
};
struct Builder{
    V<Strip> l;
    Graph g,aux;
    V<Word> pool;
    V<Ring> circuits;
    // Each layer retained only for a late mark or audit.
    V<V<Bridge>> moves;
    V<Stats> stats;
    Scratch tmp;
    u n=0,k=0,d=1,spent=0,letter_visits=0;
    explicit Builder(const V<u>&runs){
        array<u,256> c{};
        for(u p:runs){
            u w=p>>8;byte_t a=byte_t(p);
            assert(w>0);
            l.push_back({n,n+w,a});
            c[a]+=w;n+=w;
        }
        assert(n>0);
        pool.resize(257);
        for(u a=0;a<256;a++){pool[a+1].len=1;pool[a+1].head[0]=byte_t(a);}
        for(u a=0;a<256;++a)if(c[a]){
            g.incoming.push_back(u(g.arc.size()));
            g.arc.push_back({0,c[a],a+1,g.mass,g.mass,byte_t(a)});
            g.mass+=c[a];
        }
        auto count=u(g.arc.size());
        if(count>1)g.node.push_back({0,n,0,u(l.size()-1),0,count,0,count,0,{}});
        else{circuits.push_back({0,1,{g.arc[0].word},n});g.clear();}
        record(0,0,0,0,0);
    }
    u join(u left,u right){
        if(left==0)return right;
        assert(right);
        auto &a=pool[left],&b=pool[right];
        Word w{a.len+b.len,left,right,a.head};
        if(a.len<K)memcpy(w.head.data()+a.len,b.head.data(),min(K-a.len,b.len));
        auto i=u(pool.size());
        pool.push_back(w);
        return i;
    }
    void record(u children,u parts,u scanned,u visits,u made){
        Stats x{};
        x.depth=k;x.d=d;
        x.active=g.node.size();x.arcs=g.arc.size();x.m=g.mass;
        x.next=d+x.arcs-x.active;
        assert(x.arcs>=2*x.active&&x.next<=n);
        assert(x.arcs<=2*(x.next-x.d));
        x.children=children;x.parts=parts;x.scanned=scanned;x.visits=visits;x.new_nodes=made;
        for(auto &v:g.node)x.runs+=v.right-v.left+1;
        for(auto &e:g.arc){
            auto len=pool[e.word].len;
            x.longest=max(x.longest,len);
            x.spell+=len;x.weighted+=uint64_t(len)*e.width;
        }
        assert(x.weighted<=n);
        stats.push_back(x);
    }
    u split_children(u parent){
        auto& v=g.node[parent];
        auto& kid=tmp.kids;
        auto& s=tmp;
        const u begin=kid.size();
        u wide=begin;
        u q=v.lo;
        // B U = V T. Incoming packet e is entirely within child V c,
        // with c=T[0], the kth byte (zero-based) of the left-hand side.
        for(u j=v.in;j<v.past;++j){
            auto&e=g.arc[g.incoming[j]];
            auto&w=pool[e.word];
            byte_t c=k<w.len?w.head[k]:g.node[e.source].key[k-w.len];
            assert(e.dst==q);
            if(kid.size()==begin||kid.back().letter!=c){
                assert(kid.size()==begin||kid.back().letter<c);
                kid.push_back({q,q,0,0,parent,j,j,0,0,0,0,none,c});
            }
            q+=e.width;
            kid.back().hi=q;kid.back().last=j+1;
            if(q-kid.back().lo>kid[wide].hi-kid[wide].lo)wide=kid.size()-1;
        }
        assert(q==v.hi&&begin<kid.size());
        for(u j=v.begin;j<v.end;++j){
            auto&e=g.arc[j];
            s.head[e.a]=j;s.rem[e.a]=e.width;
        }
        u done=0;
        auto slice=[&](Child&z){
            u count=0;
            for(u i=z.left;i<=z.right;i++){
                auto r=l[i];
                u a=r.a;
                if(!s.amount[a])s.touched[count++]=a;
                s.amount[a]+=min(z.hi,r.last)-max(z.lo,r.first);
                ++done;
            }
            z.begin=s.part.size();
            for(u j=0;j<count;j++){
                u a=s.touched[j],w=s.amount[a];
                assert(s.rem[a]>=w&&w);
                s.rem[a]-=w;s.amount[a]=0;
                s.part.push_back({u(&z-kid.data()),s.head[a],w,none,none});
            }
            z.end=s.part.size();
        };
        // Touch only smaller children. Maintain rank pointers from both ends.
        u left=v.left,right=v.right;
        for(u j=begin;j<wide;++j){
            auto&z=kid[j];
            z.left=left;
            while(l[left].last<z.hi)++left;
            z.right=left;
            slice(z);
            if(l[left].last==z.hi)++left;
        }
        for(u j=u(kid.size()-1);j>wide;--j){
            auto&z=kid[j];
            z.right=right;
            while(l[right].first>z.lo)--right;
            z.left=right;
            slice(z);
            if(l[right].first==z.lo)--right;
        }
        auto&w=kid[wide];
        w.left=left;w.right=right;
        w.begin=s.part.size();
        for(u j=v.begin;j<v.end;++j){
            u h=s.rem[g.arc[j].a];
            if(h)s.part.push_back({wide,j,h,none,none});
        }
        w.end=s.part.size();
        // Visit children left to right to inherit each old packet's order.
        for(u j=begin;j<kid.size();j++){
            auto&z=kid[j];assert(z.end>z.begin);
            if(z.end-z.begin>1){
                z.keep=aux.node.size();
                Key key=v.key;key[k]=z.letter;
                u a=aux.arc.size();
                aux.node.push_back({z.lo,z.hi,z.left,z.right,a,a+z.end-z.begin,0,0,aux.mass,key});
                aux.mass+=z.hi-z.lo;
            }
            for(u i=z.begin;i<z.end;++i){
                auto&p=s.part[i];
                u j0=p.prior;
                if(s.front[j0]==none)s.front[j0]=i;else s.part[s.back[j0]].link=i;
                s.back[j0]=i;
                if(z.keep!=none){
                    p.output=aux.arc.size();
                    aux.arc.push_back({z.keep,p.width,0,0,0,g.arc[j0].a});
                }
            }
        }
        return done;
    }
    void advance(){
        assert(k<K);
        auto&s=tmp;
        s.kids.clear();s.part.clear();s.instant.clear();
        s.front.assign(g.arc.size(),none);
        s.back.resize(g.arc.size());
        aux.clear();
        moves.emplace_back();
        auto& lift=moves.back();
        u scanned=0,made=pool.size();
        for(u i=0;i<g.node.size();++i)scanned+=split_children(i);
        assert(s.kids.size()<=g.arc.size());
        // Each incoming list is a concatenation of cut-up old packets.
        for(auto&z:s.kids){
            z.in=s.instant.size();
            for(u j=z.first;j<z.last;++j)
                for(u p=s.front[g.incoming[j]];p!=none;p=s.part[p].link)s.instant.push_back(p);
            z.past=s.instant.size();
        }
        assert(s.instant.size()==s.part.size());
        s.seen.assign(s.part.size(),0);
        u visits=0;
        for(const auto&root:s.kids)if(root.keep!=none){
            auto& v=aux.node[root.keep];
            v.in=aux.incoming.size();
            u cursor=v.lo;
            s.dfs.push_back({root.in,root.past,0});
            while(!s.dfs.empty()){
                auto& f=s.dfs.back();
                if(f.index==f.stop){s.dfs.pop_back();continue;}
                u p=s.instant[f.index++];
                assert(!s.seen[p]);s.seen[p]=1;visits++;
                auto& e=s.part[p];
                const auto& z=s.kids[e.source];
                // For source --e--> ... --f--> target, prepend B_f before B_e.
                u label=join(f.label,g.arc[e.prior].word);
                if(z.keep==none){
                    assert(e.width==z.hi-z.lo);
                    lift.push_back({z.lo,z.hi,cursor,pool[label].len});
                    s.dfs.push_back({z.in,z.past,label});
                }else{
                    auto &r=aux.arc[e.output];
                    r.dst=cursor;r.slot=v.base+(cursor-v.lo);r.word=label;
                    aux.incoming.push_back(e.output);
                    cursor+=e.width;
                }
            }
            v.past=aux.incoming.size();
            assert(cursor==v.hi);
        }
        // Positive balanced mass precludes a proper tributary into a unary cycle.
        for(u i=0;i<s.part.size();i++)if(!s.seen[i]){
            u p=i;
            Ring ring{s.kids[s.part[i].source].lo,0,{}};
            do{
                assert(!s.seen[p]);s.seen[p]=1;visits++;
                auto&e=s.part[p];
                const auto&z=s.kids[e.source];
                assert(z.keep==none&&z.past-z.in==1&&e.width==z.hi-z.lo);
                ring.words.push_back(g.arc[e.prior].word);
                p=s.instant[z.in];
            }while(p!=i);
            // Incoming traversal is backwards on this circle. Reverse all but
            // the first arc to start in the named root and go in LF order.
            reverse(ring.words.begin()+1,ring.words.end());
            u w=s.part[i].width;
            u len=0;
            p=i;
            do{
                auto&z=s.kids[s.part[p].source];
                if(p!=i)lift.push_back({z.lo,z.hi,ring.root,len});
                p=s.instant[z.in];
                len+=pool[g.arc[s.part[p].prior].word].len;
            }while(p!=i);
            ring.period=len;
            // A member offset belongs to a parallel equal-spelling orbit.
            // All of them use the representative root at the same phase.
            ring.width=w;
            circuits.push_back(move(ring));
        }
        assert(visits==s.part.size()&&aux.arc.size()==aux.incoming.size());
        d=stats.back().next;++k;
        swap(g,aux);
        record(s.kids.size(),s.part.size(),scanned,visits,u(pool.size())-made);
        assert(s.part.size()==s.kids.size()+stats.back().next-d);
        spent+=scanned;
        letter_visits+=visits;
    }
    Position move_mark(u layer,Position p)const{
        for(auto e:moves[layer])if(e.lo<=p.row&&p.row<e.hi)return {e.to+(p.row-e.lo),p.shift+e.delay};
        return p;
    }
    void emit_lf(u word,V<byte_t>&ans)const{
        V<u> st{word};
        while(!st.empty()){
            u i=st.back();st.pop_back();
            if(i<=256){ans.push_back(byte_t(i-1));continue;}
            auto&w=pool[i];
            st.push_back(w.left);st.push_back(w.right);
        }
    }
};
}

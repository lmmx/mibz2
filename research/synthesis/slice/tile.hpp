#pragma once
#include "../dilate/repair.hpp"
namespace slicer {
using namespace diag;
using dilate::Section;
using Len=int64_t;
struct Bill {
    int init=0,steps=0,cut=0,unmatched=0,closures=0,multi=0,paired=0,side=0;
    int same=0,refuse=0,thin=0,changed=0,maxlist=0,clips=0,partial=0,initial=0;
    long long copy=0,both=0,pairs=0,total=0,exits=0,project=0,split=0,groups=0;
    Len longest=0;
};
struct Term {int a,b;Len length;};
struct Words {
    vector<Term> v;
    Words(){
        v.resize(257,{-1,-1,1});v[0].length=0;
    }
    Len len(int i)const{return v[i].length;}
    int product(int a,int b){
        if(!a||!b)return a+b;
        int i=v.size();v.push_back({a,b,len(a)+len(b)});return i;
    }
    struct Task {int w;Len l,h;};
    template<class F> void slice(int word,Len l,Len n,vector<Task>& stack,F add)const{
        assert(l>=0&&n>=0&&l+n<=len(word));
        if(n)stack.push_back({word,l,l+n});
        while(!stack.empty()){
            auto k=stack.back();stack.pop_back();
            if(k.w<=256){assert(k.w>0&&!k.l&&k.h==1);add(k.w-1);continue;}
            auto x=v[k.w];
            Len m=len(x.a);
            if(k.h>m)stack.push_back({x.b,std::max<Len>(0,k.l-m),k.h-m});
            if(k.l<m)stack.push_back({x.a,k.l,std::min(m,k.h)});
        }
    }
};
struct Band {
    int w,id;Len len;
    bool hole()const{return id>=0;}
    void consume(int n){w-=n;if(id>=0)id+=n;}
};
struct Side {
    vector<Band> v;
    int size=0,live=0;
    void add(int w,int id=-1,Len len=0){
        if(w<=0)return;
        size+=w;live+=id<0?w:0;
        if(!v.empty()){
            auto& b=v.back();
            if(b.len==len&&((id<0&&b.id<0)||(id>=0&&b.id>=0&&id==b.id+b.w))){
                b.w+=w;return;
            }
        }
        v.push_back({w,id,len});
    }
    void cut(Side& dst,int k,bool matches,Bill& b){
        assert(k>=0&&k<=(matches?live:size));
        while(k){
            auto& a=v.back();++b.split;
            int w=matches&&a.hole()?a.w:std::min(a.w,k);
            int id=a.hole()?a.id+a.w-w:-1;
            dst.v.push_back({w,id,a.len});size-=w;dst.size+=w;
            if(!a.hole()){live-=w;dst.live+=w;}
            if(!matches||!a.hole())k-=w;
            if(!(a.w-=w))v.pop_back();
        }
        std::reverse(dst.v.begin(),dst.v.end());
    }
};
struct Edge {
    Side q[2];
    int word=0,prev[2]={-1,-1},next[2]={-1,-1};
};
struct Path {int src,dst,w,word;Len l,len;};
struct Cursor {
    const Side& s;
    int i=0;
    Band h{0,-1,0};
    explicit Cursor(const Side& z):s(z){if(!z.v.empty())h=z.v[0];}
    void pop(int w){
        assert(w>0&&w<=h.w);
        h.consume(w);
        if(!h.w&&++i<int(s.v.size()))h=s.v[i];
    }
    void skip(Side& z,Bill& b){
        while(h.w&&h.hole()){
            z.add(h.w,h.id,h.len);++b.copy;
            pop(h.w);
        }
    }
    // Among the surviving throughs of an OUTSIDE list replace the
    // next w by this new kind. All older holes keep their values.
    void take(Side& z,int k,int id,Len len,Bill& b){
        while(k){
            skip(z,b);
            int w=std::min(k,h.w);assert(w>0);
            z.add(w,id,len);++b.project;
            pop(w);k-=w;if(id>=0)id+=w;
        }
    }
};
struct Tile {
    vector<Edge> cell;
    int tail[2]={-1,-1};
    Words book;
    vector<Path> paths;
    Bill b;
    int create(int w){
        int j=cell.size();cell.emplace_back();cell.back().word=w;return j;
    }
    void insert(int s,int p,int j){
        assert(cell[j].q[s].size>0&&p!=j);
        int h=p>=0?cell[p].next[s]:-1;
        if(p>=0)cell[p].next[s]=j;
        cell[j].prev[s]=p;cell[j].next[s]=h;
        if(h>=0)cell[h].prev[s]=j;else tail[s]=j;
    }
    void remove(int s,int j){
        int p=cell[j].prev[s],h=cell[j].next[s];
        if(p>=0)cell[p].next[s]=h;
        if(h>=0)cell[h].prev[s]=p;
        else{assert(tail[s]==j);tail[s]=p;}
        cell[j].prev[s]=cell[j].next[s]=-1;
    }
    void replace(int s,int j,int i){
        int p=cell[j].prev[s],h=cell[j].next[s];
        if(p>=0)cell[p].next[s]=i;
        if(h>=0)cell[h].prev[s]=i;else tail[s]=i;
        cell[i].prev[s]=p;cell[i].next[s]=h;
        cell[j].prev[s]=cell[j].next[s]=-1;
    }
    int suffix(int s,int k){
        int j=tail[s];
        if(cell[j].q[s].size==k)return j;
        ++b.cut;
        int h=create(cell[j].word);
        auto& q=cell[j];auto& t=cell[h];
        q.q[s].cut(t.q[s],k,false,b);insert(s,j,h);
        int match=t.q[s].live;
        if(match){
            if(match==q.q[1-s].live){
                t.q[1-s]=std::move(q.q[1-s]);q.q[1-s]={};
                replace(1-s,j,h);
            }else{
                q.q[1-s].cut(t.q[1-s],match,true,b);
                insert(1-s,j,h);
            }
        }else ++b.unmatched;
        assert(t.q[0].live==t.q[1].live&&q.q[0].live==q.q[1].live);
        return h;
    }
    void compose(int i,int j){
        // Incoming i meets outgoing j at the right boundary.
        assert(i==tail[1]&&j==tail[0]&&i!=j);
        auto& a=cell[i];auto& c=cell[j];
        assert(a.q[1].size==c.q[0].size);
        Len one=book.len(a.word),two=book.len(c.word);
        int y=book.product(a.word,c.word);
        b.longest=std::max(b.longest,one+two);
        Cursor u(a.q[1]),v(c.q[0]),l(a.q[0]),r(c.q[1]);
        Side s,t;
        while(u.h.w){
            int k=std::min(u.h.w,v.h.w);assert(k>0);
            ++b.pairs;
            if(!u.h.hole()&&!v.h.hole()){
                ++b.both;
                l.take(s,k,-1,0,b);r.take(t,k,-1,0,b);
            }else if(u.h.hole()&&v.h.hole()){
                ++b.closures;b.total+=k;
                b.partial+=u.h.len!=one||v.h.len!=two;
                paths.push_back({u.h.id,v.h.id,k,y,one-u.h.len,u.h.len+v.h.len});
            }else if(u.h.hole()){
                ++b.exits;
                r.take(t,k,u.h.id,u.h.len+two,b);
            }else{
                ++b.exits;
                l.take(s,k,v.h.id,one+v.h.len,b);
            }
            u.pop(k);v.pop(k);
        }
        l.skip(s,b);r.skip(t,b);
        assert(!v.h.w&&!l.h.w&&!r.h.w&&s.size==a.q[0].size&&t.size==c.q[1].size&&s.live==t.live);
        b.maxlist=std::max(b.maxlist,int(s.v.size()+t.v.size()));
        b.groups+=s.v.size()+t.v.size();
        remove(1,i);remove(0,j);a.q[1]={};c.q[0]={};
        a.q[0]=std::move(s);a.word=c.word=y;
        if(t.live){
            ++b.paired;a.q[1]=std::move(t);replace(1,j,i);c.q[1]={};
        }else{c.q[1]=std::move(t);++b.side;}
    }
    bool run(int n){
        while(n){
            int i=tail[1],j=tail[0];
            assert(i>=0&&j>=0);
            if(i==j){
                ++b.same;
                // A last matched position on both sides is a closed
                // component. A trailing hole can be detached instead.
                int s=cell[i].q[1].v.back().hole()?1:0;
                auto v=cell[i].q[s].v.back();
                if(!v.hole()){++b.refuse;return false;}
                assert(v.w<cell[i].q[s].size);
                suffix(s,v.w);
                continue;
            }
            int k=std::min(cell[i].q[1].size,cell[j].q[0].size);
            assert(k>0&&k<=n);
            i=suffix(1,k);j=suffix(0,k);
            ++b.steps;
            compose(i,j);n-=k;
        }
        assert(tail[0]<0&&tail[1]<0);
        return true;
    }
};
}

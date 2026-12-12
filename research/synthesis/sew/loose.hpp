#pragma once
#include "scan.hpp"
namespace sew {
// Each paired path still has two mutually addressed queue entries.
// Singletons are independent handles with a central word index only.
struct End {int mate=-1,next=-1,width=0,id=0;};
struct Head {int first=-1,last=-1,sign=0;};
struct LooseStats {
    int live=0,peak=0,steps=0,split=0,bulk=0,loose=0,attach=0,joins=0,origin=0;
    int one=0,pending=0,conflict=0,alt=0,touched=0,shorts=0,longest=0;
    int span=0,literal=0,peakstack=0,shared=0,body=0,bare=0,high=0;
};
struct Ends {
    struct Part {int here=-1,id=0;bool free=false;};
    std::array<Head,256> q;
    vector<End> v;
    int first=-1;
    LooseStats b;
    int fresh(){
        ++b.live;b.peak=std::max(b.peak,b.live);
        if(first<0){v.emplace_back();return int(v.size())-1;}
        int j=first;first=v[j].next;v[j]={};return j;
    }
    void drop(int i){--b.live;v[i].next=first;first=i;}
    int append(int a,int sign){
        int j=fresh();auto& h=q[a];
        if(h.last<0){assert(!h.sign);h.sign=sign;h.first=j;}
        else{assert(h.sign==sign);v[h.last].next=j;}
        h.last=j;return j;
    }
    // Return the *opposite* place for a paired path, and just its
    // centre ID for a free arm. Never search an interior queue position.
    Part take(int a,int k){
        auto& h=q[a];int j=h.first;
        assert(j>=0);End x=v[j];assert(k>=1&&k<=x.width);
        if(k<x.width){
            ++b.split;
            int y=x.mate;assert(y>=0&&v[y].mate==j);
            int t=fresh();
            v[t]={j,v[y].next,x.width-k,x.id};
            v[j].width-=k;v[j].mate=t;
            v[y].next=t;
            // The opposite queue's tail can be this very cell.
            if(v[t].next<0)q[owner[y]].last=t;
            set_owner(t,owner[y]);
        }else{
            h.first=x.next;
            if(h.first<0){h.sign=0;h.last=-1;}
            drop(j);
        }
        return {x.mate,x.id,x.mate<0};
    }
    vector<Byte> owner;
    void set_owner(int j,int a){
        if(int(owner.size())<=j)owner.resize(j+1);
        owner[j]=a;
    }
    Part create(int a,int sign){
        int j=append(a,sign);set_owner(j,a);return {j,0,false};
    }
    void bind(int x,int y,int k,int z){
        assert(x>=0&&y>=0&&x!=y&&k>=1);
        v[x]={y,v[x].next,k,z};v[y]={x,v[y].next,k,z};
    }
    void arm(int x,int z){
        assert(x>=0);v[x]={-1,v[x].next,1,z};
    }
    int width(int a)const{return v[q[a].first].width;}
};
// A central word and two independently growing arms.
struct Hub {int pre,body,post,to,previous;};
struct Term {int x,y,n,c;};
struct Loose:Ends {
    vector<Hub> hubs;
    vector<Term> terms{{0,0,0,-1}};
    int p,root=-1,i=0,a=0;
    bool split_tail;
    Cuts cuts;
    Loose(int p,Cuts c,bool tails):p(p),split_tail(tails),cuts(c){}
    int letter(int x,int c,int y){
        int n=1+terms[x].n+terms[y].n;
        terms.push_back({x,y,n,c});return int(terms.size())-1;
    }
    int center(int z){
        hubs.push_back({0,z,0,-1,-1});b.body+=terms[z].n;
        return int(hubs.size())-1;
    }
    void link(int j,int k,int c){
        assert(hubs[j].to<0&&hubs[k].previous<0);
        hubs[j].to=k;hubs[k].previous=c;
    }
    // Optionally untie a width-one tail of a split at once.
    Part use(int a,int k){
        bool untie=split_tail&&width(a)==k+1;
        auto r=take(a,k);
        if(untie){
            int x=q[a].first,y=v[x].mate;
            int z=center(r.id);++b.origin;
            arm(x,z);arm(y,z);
        }
        return r;
    }
    void fuse(Part l,int c,Part r,int k){
        if(l.free||r.free)assert(k==1);
        if(i==p){
            int u=l.id,t=r.id;
            if(l.free)hubs[u].post=letter(hubs[u].post,c,0);
            else{u=center(letter(l.id,c,0));arm(l.here,u);}
            if(!r.free){t=center(r.id);arm(r.here,t);}
            link(u,t,c);root=t;return;
        }
        if(l.free&&r.free){
            ++b.joins;
            assert(c<a);
            hubs[l.id].post=letter(hubs[l.id].post,c,0);
            link(l.id,r.id,c);
        }else if(l.free){
            ++b.attach;
            hubs[l.id].post=letter(hubs[l.id].post,c,r.id);
            arm(r.here,l.id);
        }else if(r.free){
            ++b.attach;
            hubs[r.id].pre=letter(l.id,c,hubs[r.id].pre);
            arm(l.here,r.id);
        }else{
            int z=letter(l.id,c,r.id);
            if(k==1){
                ++b.loose;int h=center(z);
                arm(l.here,h);arm(r.here,h);
            }else{
                ++b.bulk;bind(l.here,r.here,k,z);
            }
        }
    }
    bool event(int c,int w){
        while(w){
            while(a<256&&i>=cuts[a+1])++a;
            assert(a<256);
            int k=std::min(w,cuts[a+1]-i);
            if(p>i)k=std::min(k,p-i);else if(p==i)k=1;
            bool old=q[c].sign<0,known=q[a].sign>0;
            if(c==a&&!old&&!known){
                if(cuts[256]!=1)return false;
                root=center(letter(0,c,0));link(root,root,c);++i;++b.steps;return true;
            }
            if(old)k=std::min(k,width(c));
            if(known)k=std::min(k,width(a));
            ++b.steps;b.one+=k==1;
            if(old&&known&&v[q[c].first].mate==q[a].first){
                // A closed coupled component never visited a free arm.
                if(i!=p||i+1!=cuts[256]||b.live!=2||!hubs.empty())return false;
                int z=v[q[c].first].id;
                take(c,1);take(a,1);
                root=center(letter(z,c,0));link(root,root,c);++i;return true;
            }
            Part l,r;
            if(old)l=use(c,k);
            if(known)r=use(a,k);
            if(!old)l=create(c,1);
            if(!known)r=create(a,-1);
            fuse(l,c,r,k);
            i+=k;w-=k;
        }
        return true;
    }
    bool run(const Raw& r,Bytes alpha){
        for(int j=0;j<int(r.rank.size());j++){
            int x=r.rank[j],c=alpha[x];
            std::memmove(alpha.data()+1,alpha.data(),x);alpha[0]=c;
            if(!event(c,r.width[j]))return false;
        }
        assert(i==r.n&&b.live==0&&root>=0);return true;
    }
    void spell(int z,Bytes& out,vector<int>& todo){
        if(z)todo.push_back(z);
        while(!todo.empty()){
            b.peakstack=std::max(b.peakstack,int(todo.size()));
            int j=todo.back();todo.pop_back();
            if(j<0){out.push_back(Byte(~j));continue;}
            auto t=terms[j];
            if(t.y)todo.push_back(t.y);
            todo.push_back(~t.c);
            if(t.x)todo.push_back(t.x);
        }
    }
    struct Item {int index[2]={-1,-1},n[2]={},last[2]={};};
    // The incoming state collapses to one bit at a join. Materialise the
    // ordinary action once per word first. Only exceptional pending
    // counts require alternate application. This version pays for raw
    // and decoded spellings, checking the strict rises independently.
    std::optional<Bytes> emit(){
        vector<Item> w(hubs.size());
        vector<int> start,todo;
        Bytes raw,ready;
        auto decode=[&](int j,int flag){
            int last=-1,k=0;
            int lo=start[j],hi=start[j+1],prior=ready.size();
            if(flag){assert(lo<hi&&j!=root);ready.insert(ready.end(),raw[lo++],Byte(hubs[j].previous));++b.alt;}
            for(int t=lo;t<hi;t++){
                int c=raw[t];
                if(k==4){ready.insert(ready.end(),c,Byte(last));last=-1;k=0;}
                else{k=last==c?k+1:1;last=c;ready.push_back(c);}
            }
            w[j].index[flag]=prior;w[j].n[flag]=int(ready.size())-prior;
            w[j].last[flag]=k==4;
            if(!flag)b.pending+=k==4;
        };
        start.push_back(0);
        for(int j=0;j<int(hubs.size());j++){
            auto u=hubs[j];
            assert(u.to>=0&&u.previous>=0);
            spell(u.pre,raw,todo);spell(u.body,raw,todo);spell(u.post,raw,todo);
            int len=int(raw.size())-start[j];
            assert(len>0);
            if(j!=root)assert(raw[start[j]]>u.previous);
            assert(raw.back()==hubs[u.to].previous);
            b.longest=std::max(b.longest,len);b.shorts+=len<=16;
            start.push_back(raw.size());
            decode(j,0);
        }
        assert(int(raw.size())==i);
        Bytes out;out.reserve(ready.size());
        int j=root,f=0;
        for(int e=0;e<int(hubs.size());e++){
            if(e&&j==root)return {};
            if(f&&w[j].index[1]<0)decode(j,1);
            int q=w[j].index[f],n=w[j].n[f];
            out.insert(out.end(),ready.begin()+q,ready.begin()+q+n);
            f=w[j].last[f];j=hubs[j].to;
        }
        if(f||j!=root)return {};
        return out;
    }
};
}

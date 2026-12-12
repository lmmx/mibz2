#pragma once
#include "fringe.hpp"
namespace masks {
// Names of terminal slots among the zeros in the respective bitvector.
struct Rank {
    vector<int> zero;
    const Bits& x;
    explicit Rank(const Bits& a):x(a){
        zero.resize(words(a.n)+1);
        for(int j=0;j<words(a.n);j++)zero[j+1]=zero[j]+64-pop(a[j]);
    }
    int operator()(int j)const{
        assert(j>=0&&j<x.n&&!x.get(j));
        int z=j>>6,b=j&63;return zero[z]+b-pop(x[z]&low(b));
    }
};
struct Leg {
    int next=-1,name=-1;
};
struct Layer {
    vector<Leg> enter,leave;
    void add(const Graph& g,const Graph& h,const Rim& r){
        enter.resize(g.slots()-g.n);leave.resize(h.slots()-h.n);
        Rank u(g.ports[IN]),v(g.ports[OUT]),p(h.ports[OUT]),q(h.ports[IN]);
        for(int s:{0,1})for(int t:{0,1}){
            for(auto a:r.part[s][t]){
                auto& f=s?leave:enter;
                int l=s?p(a.x):u(a.x),b=t?q(a.y):v(a.y);
                for(int i=0;i<a.k;i++){
                    assert(f[l+i].name<0);f[l+i]={t?~(b+i):b+i,a.word};
                }
            }
        }
    }
};
struct Solve {
    Words w;
    vector<Layer> frames;
    bool simple=true;
    int loops=0,powers=0,passed=0,vertices=0,arcs=0,names=0;
    int terms=0,labels=0,fringes=0,refs=0,joins=0;
    // No nonloop contacts. At most one loop per vertex in the
    // split forest. The two occupied slot sequences are matched
    // in order, so all non-constant iterates are strictly monotone.
    bool close(const Graph& g){
        Rank r(g.ports[OUT]);
        frames.emplace_back();
        auto& f=frames.back().enter;
        vector<int> next;
        for(int i=0;i<g.order();i++){
            int base=g.base[i],k=g.v[i].w;
            next.assign(k,-1);
            int e=g.v[i].l[OUT].a;
            if(e>=0){
                ++loops;assert(g.e[e].next[OUT]<0&&g.e[e].at[IN]==i);
                int j=0;
                for(int x=0;x<k;x++)if(g.ports[OUT].get(base+x)){
                    while(!g.ports[IN].get(base+j))++j;
                    if(j==x)return false;
                    next[x]=j++;
                }
            }
            for(int x=0;x<k;x++)if(!g.ports[IN].get(base+x)){
                int j=x,q=0;
                while(next[j]>=0){j=next[j];++q;}
                int label=!q?0:q==1?g.e[e].label:w.join(0,g.e[e].label,q,0);
                powers+=q>1;
                f.push_back({r(base+j),label});
            }
        }
        assert(int(f.size())==g.slots()-g.n);
        refs+=f.size();
        return true;
    }
    bool form(Graph g){
        terms=g.slots()-g.n;
        while(g.n){
            bool all=true;
            for(auto e:g.e)if(e.at[0]!=e.at[1]){all=false;break;}
            if(all)return close(g);
            if(frames.size()>=30){simple=false;return false;}
            Core s(g);Place t(s,w);
            Rim r;Fringe f(t,r);f.run();
            frames.emplace_back();
            frames.back().add(g,s.out,r);
            auto& layer=frames.back();refs+=layer.enter.size()+layer.leave.size();
            ++passed;
            vertices+=g.order();arcs+=g.size();labels+=f.b.words;
            names+=f.b.middle;joins+=f.b.pairs;
            fringes+=f.b.entries+f.b.exits+f.b.whole;
            g=std::move(s.out);
        }
        return true;
    }
    int write(int enter,Bytes& bytes,vector<int>& stack)const{
        int l=0,x=enter;
        while(l<int(frames.size())){
            auto a=frames[l].enter[x];
            assert(a.name>=0);
            w.spell(a.name,bytes,stack);
            if(a.next>=0){x=a.next;break;}
            x=~a.next;++l;
        }
        while(l){
            auto a=frames[--l].leave[x];
            assert(a.name>=0&&a.next>=0);
            w.spell(a.name,bytes,stack);
            x=a.next;
        }
        return x;
    }
};
// Force the LF step delivering every count row to be exterior.
// Reconstruct only selected spans, never an L-sized rank array.
inline groups::Plan exclude(const groups::Plan& p,const vector<Patch>& edits){
    vector<int> begin(p.g.size());
    int e=0;
    for(int i:p.order){
        while(e<int(edits.size())&&edits[e].row<p.g[i].left)++e;
        begin[i]=e;
    }
    groups::Plan y;
    y.n=p.n;y.mark=p.mark;std::array<int,257> freq{};
    for(int i=0;i<int(p.g.size());i++){
        auto g=p.g[i];int x=g.left,j=begin[i];
        bool first=true;
        for(int k=g.first;k<g.last;k++){
            auto a=p.chunks[k];
            while(a.start<a.end){
                if(j<int(edits.size())&&edits[j].row==x){++j;++x;++a.start;first=true;continue;}
                int w=a.end-a.start;
                if(j<int(edits.size()))w=std::min(w,edits[j].row-x);
                if(first){
                    int s=y.chunks.size();
                    y.g.push_back({s,s,x,0,g.a});++freq[g.a+1];first=false;
                }
                assert(w>0);
                y.g.back().w+=w;++y.g.back().last;y.mass+=w;
                y.chunks.push_back({a.start,a.start+w,int(y.g.size())-1});
                a.start+=w;x+=w;
            }
        }
        assert(x==g.left+g.w);
    }
    std::partial_sum(freq.begin(),freq.end(),freq.begin());
    y.order.resize(y.g.size());
    for(int i=0;i<int(y.g.size());i++)y.order[freq[y.g[i].a]++]=i;
    return y;
}
struct Letter {
    int next=-1;
    Byte a=0,k=1;
};
struct Outside {
    int root=-1;
    vector<Letter> move,exit;
    void prepare(const Column& c,const groups::Plan& p,const Graph& g,const vector<Patch>& edits){
        // Unselected L rows and unselected F rows, in their two
        // orders. Use the histogram restricted to unselected rows.
        int m=c.n-p.mass;
        move.resize(m);exit.resize(p.mass-g.n);
        std::array<int,257> count{};
        for(auto a:c.runs)count[a.symbol+1]+=a.len;
        for(auto a:p.g)count[a.a+1]-=a.w;
        std::partial_sum(count.begin(),count.end(),count.begin());
        vector<int> ids(m);
        int pos=0,j=0,z=0;
        for(auto a:c.runs){
            while(pos<a.source+a.len){
                if(j<int(p.chunks.size())&&pos==p.chunks[j].start){pos=p.chunks[j++].end;continue;}
                int end=a.source+a.len;
                if(j<int(p.chunks.size()))end=std::min(end,p.chunks[j].start);
                for(;pos<end;pos++){
                    if(pos==p.mark)root=z;
                    move[z].a=Byte(a.symbol);ids[count[a.symbol]++]=z++;
                }
            }
        }
        assert(root>=0&&z==m);
        // The common axis supplies entrances in group order by L.
        // Exits arrive in group order by F. Recover their ordinal
        // in group order by L with one offset per group.
        vector<int> death(g.order());
        int h=0;
        for(int i=0;i<g.order();i++){
            death[i]=h;h+=g.v[i].w-g.ports[OUT].count(g.base[i],g.v[i].w);
        }
        assert(h==int(exit.size()));
        int l=0,f=0,u=0,birth=0,v=0,r=0;
        pos=0;
        while(pos<p.n){
            int last=p.n,i=-1;
            bool selected=false;
            if(l<int(p.chunks.size())){
                auto a=p.chunks[l];selected=pos>=a.start;
                last=std::min(last,selected?a.end:a.start);
            }
            if(f<int(p.order.size())){
                auto a=p.g[p.order[f]];
                if(pos>=a.left){i=p.order[f];last=std::min(last,a.left+a.w);}
                else last=std::min(last,a.left);
            }
            assert(last>pos);
            if(i<0){
                for(int x=pos;x<last;x++){
                    auto& a=move[ids[v++]];a.next=selected?~(birth++):u++;
                    if(r<int(edits.size())&&edits[r].row==x){
                        a.a=Byte(edits[r].value);a.k=Byte(edits[r].copies);++r;
                    }
                }
            }else if(!selected){
                for(int x=pos;x<last;x++)exit[death[i]++]={u++,Byte(p.g[i].a),1};
            }
            pos=last;
            if(l<int(p.chunks.size())&&pos==p.chunks[l].end)++l;
            if(i>=0&&pos==p.g[i].left+p.g[i].w)++f;
        }
        assert(v==u&&u==m&&birth==int(exit.size())&&r==int(edits.size()));
    }
    std::optional<Bytes> generate(const Solve& s,int total)const{
        int x=root;
        vector<int> st;Bytes ans;
        ans.reserve(total);
        for(int i=0;i<int(move.size());i++){
            if(i&&x==root)return {};
            auto a=move[x];ans.insert(ans.end(),a.k,a.a);x=a.next;
            if(x<0){
                int k=s.write(~x,ans,st);
                auto b=exit[k];ans.push_back(b.a);x=b.next;
            }
        }
        if(x!=root||int(ans.size())!=total)return {};
        std::reverse(ans.begin(),ans.end());return ans;
    }
};
}

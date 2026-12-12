#pragma once
#include "words.hpp"
namespace trees {
struct List {
    int f=-1,l=-1;
    bool empty()const{return f<0;}
};
struct Segment {
    int u,begin,w,side;
    int prev=-1,next=-1;
    List left,right; // finished bands in this segment's own order
};
struct Link {int next[2]={-1,-1};};
struct Product {
    const Order& a;
    Graph h;
    Grammar& g;
    int base;
    Order out;
    vector<int> queue,parent,depth;
    vector<List> flow;
    vector<Segment> token;
    vector<Link> wire;
    explicit Product(const Order& in,int price,Grammar& lib):
        a(in),h(in,price),g(lib),base(g.nodes.size()){}
    // Peel the tree using incidence degrees and XOR of IDs, then
    // read the result backwards to initialize the two potentials.
    void root(){
        auto& e=h.edges;
        int r=h.r;auto& d=h.strip;
        parent.assign(r,-1);flow.resize(r);depth.resize(r);
        for(int i=0;i<r;i++)if(d[i].degree<=1)queue.push_back(i);
        for(int k=0;k<r;k++){
            int i=queue[k];
            if(!d[i].degree)continue;
            assert(d[i].degree==1);
            int m=parent[i]=d[i].sum;
            int v=e[m].peer(i);
            d[v].sum^=m;
            --d[v].degree;
            if(d[v].degree==1)queue.push_back(v);
        }
        assert(int(queue.size())==r);
        g.nodes.resize(base+r);
        for(int k=r-1;k>=0;k--){
            int i=queue[k],j=parent[i];auto& v=g.nodes[base+i];
            v.label=a.e[i].word;
            if(j<0)continue;
            int w=e[j].peer(i);depth[i]=1+depth[w];
            h.b.height=std::max(h.b.height,depth[i]);
            v.up=w+base;auto z=g.nodes[v.up];
            if(e[j].at[0]==i){v.h=z.h+g.len(z.label);v.d=z.d+1;}
            else{v.h=z.h-g.len(v.label);v.d=z.d-1;}
        }
    }
    void ports(){
        int old=0,last[2]={-1,-1};
        for(auto& e:h.edges){
            if(e.internal){old+=e.w;last[0]=last[1]=-1;continue;}
            if(old==a.p)out.p=out.n;
            for(int s:{0,1}){
                int u=e.at[s];int& j=last[s];
                if(j>=0&&token[j].u==u)token[j].w+=e.w;
                else{
                    e.slot[s]=j=token.size();
                    token.push_back({u,out.n,e.w,s,-1,-1,{},{}});
                    ++h.b.groups[s];
                }
            }
            out.n+=e.w;old+=e.w;
        }
        h.b.cap=token.size()-h.b.roots;
        assert(h.b.cap==h.r+h.b.both-h.b.equal-h.b.junction);
        assert(old==a.n&&out.p>=0&&out.p<out.n);
    }
    void append(List& x,List y){
        if(x.empty())x=y;
        else if(!y.empty()){
            token[x.l].next=y.f;token[y.f].prev=x.l;x.l=y.l;
        }
        ++h.b.transfers;
    }
    int extremity(List x,bool back)const{return back?x.l:x.f;}
    // Consume the segment from the same end as its current list.
    // Attach the band from that end of the final order as well.
    void pay(List& x,bool back,int w,int id){
        int k=extremity(x,back);auto& t=token[k];
        auto& a=back?t.right:t.left;int s=t.side;
        if(back){
            wire[id].next[s]=a.f;a.f=id;if(a.l<0)a.l=id;
        }else{
            if(a.empty())a.f=id;
            else wire[a.l].next[s]=id;
            a.l=id;t.begin+=w;
        }
        t.w-=w;
        if(!t.w){
            if(x.l==x.f)x={};
            else if(back){x.l=t.prev;token[x.l].next=-1;}
            else{x.f=t.next;token[x.f].prev=-1;}
        }
    }
    void sew(int u,List& input,List& output,bool back){
        while(!input.empty()&&!output.empty()){
            auto& i=token[extremity(input,back)];
            auto& j=token[extremity(output,back)];
            assert(i.side==0&&j.side==1);
            int w=std::min(i.w,j.w);
            int f=i.begin+(back?i.w-w:0),l=j.begin+(back?j.w-w:0);
            assert(w>0);
            int label=g.record(base+i.u,base+j.u,base+u,h.b);
            ++h.b.parts;h.b.area+=w*g.len(label);
            h.b.ties+=i.w==j.w;
            int k=out.e.size();out.e.push_back({f,l,w,label});wire.emplace_back();
            pay(input,back,w,k);pay(output,back,w,k);
        }
    }
    void evaluate(){
        for(int i:queue){
            List curr[2][2];
            int gap=-1;
            for(int s:{0,1}){
                int z=0;
                for(int j=h.strip[i].first[s];j<=h.strip[i].last[s];j++){
                    ++h.b.inspected;
                    auto& e=h.edges[j];
                    if(j==parent[i]){gap=s;z=1;continue;}
                    if(e.internal){
                        int v=e.peer(i);assert(!flow[v].empty());
                        append(curr[s][z],flow[v]);++h.b.carried;
                    }else if(e.slot[s]>=0)append(curr[s][z],{e.slot[s],e.slot[s]});
                }
            }
            sew(i,curr[0][0],curr[1][0],false);
            if(gap<0){assert(curr[0][0].empty()&&curr[1][0].empty());continue;}
            if(gap==1)sew(i,curr[0][0],curr[1][1],true);
            else sew(i,curr[0][1],curr[1][0],true);
            assert(curr[gap][0].empty()&&curr[gap][1].empty());
            flow[i]=curr[1-gap][0];
            assert(!flow[i].empty());
        }
        assert(h.b.ties>=h.b.roots&&h.b.parts+h.b.ties==int(token.size()));
        assert(h.b.parts<=h.b.cap&&h.b.inspected==h.b.edges*2);
    }
    void order(){
        int at[2]={};
        for(auto t:token){
            assert(!t.w);int s=t.side;
            for(auto list:{t.left,t.right})
                for(int i=list.f;i>=0;i=wire[i].next[s]){
                    auto x=out.e[i];
                    assert(at[s]==(s?x.l:x.f));at[s]+=x.w;
                    (s?out.L:out.F).push_back(i);
                }
        }
        assert(at[0]==out.n&&at[1]==out.n);
    }
    void build(){
        h.select(a);
        root();ports();evaluate();order();
    }
};
}

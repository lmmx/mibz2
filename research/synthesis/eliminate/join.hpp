#pragma once
#include "../feedback/graph.hpp"
namespace eliminate{
using namespace feedback;
using diag::Bytes;
struct Cost{
    int requests=0,openings=0,auto_open=0,self=0,largest=0,visits=0;
    int all=0,ties=0,split=0,splices=0,frontier=0,root=0,both=0;
    int words=0,longest=0,one=0,roots=0,final=0,forward=0;
    int64_t weighted=0,work=0,duplicated=0,transport=0;
};
struct Half{
    int owner,after,peer,width,label;
};
struct Length{
    static int size(int x){return x;}
    int join(int x,int y,int,bool,bool){return x+y+1;}
    void finish(int,int,int,int){}
    void ticket(int,int){}
};
// Reference certificate. A splice contributes the word in forward order.
// The input x describes the earlier part in LF order. Its forward spelling
// follows the appended letter and the contribution from the outgoing y.
struct Proof{
    struct Rule{int x,y,length;Byte letter;};
    vector<Rule> rule{{0,0,0,0}};
    struct Cell{int target=-1,label=0;};
    vector<Cell> cells;
    int size(int id)const{return rule[id].length;}
    int join(int x,int y,int c,bool,bool){
        rule.push_back({x,y,size(x)+size(y)+1,Byte(c)});
        return int(rule.size())-1;
    }
    void ticket(int id,int w){
        assert(id==int(cells.size()));
        cells.resize(id+w);
    }
    void finish(int x,int y,int k,int h){
        for(int i=0;i<k;i++){
            assert(cells[y+i].target<0&&x+i<int(cells.size()));
            cells[y+i]={x+i,h};
        }
    }
    Bytes emit(int start,int n,int&cycle)const{
        Bytes out;out.reserve(n);
        VI stack;
        int x=start;cycle=0;
        do{
            auto&e=cells[x];assert(e.target>=0);
            int u=e.label;
            while(u||!stack.empty()){
                while(u){stack.push_back(u);u=rule[u].y;}
                u=stack.back();stack.pop_back();
                out.push_back(rule[u].letter);
                u=rule[u].x;
            }
            x=e.target;
            if(!cycle&&x==start)cycle=int(out.size());
        }while(int(out.size())<n);
        assert(cycle);out.resize(n);return out;
    }
};
template<class Words>struct State{
    const GraphInput&a;
    const Graph&g;
    Words store;
    vector<Half> end;
    Cost z;
    int gate,start=-1;
    VI in,out;
    Bytes forced;
    int issue(int j,int w,bool emergent){
        assert(w>0);
        int id=z.visits;
        if(j==gate){assert(w==1&&!emergent&&start<0);start=id;}
        z.openings++;z.visits+=w;z.auto_open+=emergent;z.self+=emergent?w:0;
        z.largest=max(z.largest,w);store.ticket(id,w);
        return ~id;
    }
    // Open at the source end. A path label already in flight belongs to
    // the receiving half. The two new terminal indices are in the same order.
    void attach(int x,int y,int width,int h,int port=-1){
        bool split=x>=0&&y>=0&&(port>=0?forced[port]:end[x].owner==end[y].owner);
        if(split){
            int t=issue(port,width,port<0);
            end[x].peer=t;end[x].label=0;end[x].width=width;
            end[y].peer=t;end[y].label=h;end[y].width=width;
        }else{
            if(x>=0){end[x].peer=y;end[x].label=h;end[x].width=width;}
            if(y>=0){end[y].peer=x;end[y].label=h;end[y].width=width;}
            if(x<0&&y<0){
                int n=store.size(h);assert(n>0);
                z.words++;z.weighted+=int64_t(n)*width;
                z.longest=max(z.longest,n);z.final+=n;z.one+=width==1;
                z.forward+=width;
                store.finish(~x,~y,width,h);
            }
        }
    }
    State(const GraphInput&strips,const Graph&graph,const VI*order=nullptr):
       a(strips),g(graph),end(g.arcs.size()*2),in(g.r),out(g.r),forced(g.arcs.size()){
        int primary=0;while(a.e[primary].l!=a.p)primary++;
        gate=g.mark[primary].in.first;
        VI ranks0;if(order)ranks0=ranks(*order);
        for(int v=0;v<g.r;v++){
            in[v]=g.mark[v].in.first*2+1;
            out[v]=g.mark[v].out.first*2;
        }
        for(int i=0;i<int(g.arcs.size());i++){
            int x=2*i,y=x+1;
            auto u=g.arcs[i];
            end[x]={u.tail,i+1==g.mark[u.tail].out.past?-1:x+2,-1,u.len,0};
            end[y]={u.head,i+1==g.mark[u.head].in.past?-1:y+2,-1,u.len,0};
            forced[i]=i==gate||u.tail==u.head||(order&&ranks0[u.tail]>=ranks0[u.head]);
            attach(x,y,u.len,0,i);
        }
        assert(start>=0);
    }
    // The remote end keeps its address as the left piece. Reuse the just
    // retired local cell of the shorter path for the following right piece.
    void shrink(int local,int other,int k){
        auto &t=end[local];int far=t.peer;
        assert(t.width>k);
        t.width-=k;
        if(far<0){t.peer-=k;return;}
        assert(far!=other&&end[far].peer==local&&end[far].owner!=t.owner);
        end[other]=end[far];
        end[other].width=t.width;
        t.peer=other;
        end[far].after=other;
    }
    void remove(int v){
        int i=in[v],j=out[v],k=0;
        in[v]=out[v]=-1;
        int old=z.splices;
        assert(i>=0&&j>=0);
        while(i>=0){
            assert(j>=0&&i!=j);
            auto l=end[i],r=end[j];
            int x=l.peer,y=r.peer;
            assert(l.owner==v&&r.owner==v);
            assert(x<0||(x!=y&&end[x].owner!=v&&end[x].peer==i&&end[x].width==l.width));
            assert(y<0||(end[y].owner!=v&&end[y].peer==j&&end[y].width==r.width));
            int w=min(l.width,r.width);
            int nexti=l.after,nextj=r.after;
            bool p=l.width>w,q=r.width>w;
            if(p)shrink(i,j,w);
            if(q)shrink(j,i,w);
            int a0=store.size(l.label),b0=store.size(r.label);
            z.duplicated+=p?a0:q?b0:0;
            z.transport+=min(a0,b0);
            z.work+=a0+b0+1;
            z.both+=bool(a0)&&bool(b0);
            z.ties+=!p&&!q;z.split+=p||q;
            int h=store.join(l.label,r.label,a.e[v].word-1,p,q);
            assert(store.size(h)==a0+b0+1);
            attach(x,y,w,h);k+=w;z.splices++;
            if(!p)i=nexti;
            if(!q)j=nextj;
        }
        z.frontier=max(z.frontier,z.splices-old);
        assert(j<0&&k==g.mark[v].w);
    }
    void run(const VI&order){
        for(int v:order)remove(v);
        assert(z.weighted==g.n&&z.forward==z.visits&&z.words<=z.visits);
        assert(z.duplicated+z.splices==z.final);
    }
};
}// namespace eliminate

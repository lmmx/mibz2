#pragma once
#include "../eliminate/join.hpp"
namespace trees2{
using namespace eliminate;
struct Grammar{
    struct Bin{int a,b,len;};
    vector<Bin> pairs;
    int size(int x)const{return x<=256?int(x!=0):pairs[x-257].len;}
    int then(int a,int b){
        if(!a||!b)return a+b;
        pairs.push_back({a,b,size(a)+size(b)});
        return 256+int(pairs.size());
    }
    // Labels concatenate in LF direction. Emit in reverse.
    void write(int name,Bytes&out,VI&stack)const{
        while(name||!stack.empty()){
            while(name>256){
                auto x=pairs[name-257];stack.push_back(x.a);name=x.b;
            }
            if(name)out.push_back(Byte(name-1));
            if(stack.empty())break;
            name=stack.back();stack.pop_back();
        }
    }
};
struct Arc{int width,word;};
struct List{int l,r;int size()const{return r-l;}};
struct Node{List i,o;int word;};
struct Level{
    vector<Node> v;
    vector<Arc> e;
    VI in,out;
    int mp=0,offset=0;
    int arcs()const{return e.size();}
    int mass()const{int z=0;for(auto u:e)z+=u.width;return z;}
    int bytes(const Grammar&g)const{
        int k=0;for(auto u:e)k+=g.size(u.word);for(auto u:v)k+=g.size(u.word);return k;
    }
    void ports(const GraphInput&a){
        Graph h(a);
        for(int i=0;i<h.r;i++){
            auto&m=h.mark[i];
            v.push_back({{m.in.first,m.in.past},{m.out.first,m.out.past},a.e[i].word});
            if(a.e[i].l==a.p)mp=i;
        }
        for(auto&x:h.arcs)e.push_back({x.len,0});
        in.resize(e.size());std::iota(in.begin(),in.end(),0);out=in;
    }
    void strips(const GraphInput&a){
        VI begin(a.e.size()+1);
        for(int j:a.L){
            auto&t=a.e[j];
            begin[j]=e.size();
            int l=std::clamp(a.p-t.f,0,t.w),r=std::clamp(a.p+1-t.f,0,t.w);
            for(int z:{l,r-l,t.w-r})if(z)e.push_back({z,t.word});
        }
        begin.back()=e.size();
        for(int j:a.F)for(int k=begin[j];k<begin[j+1];k++)in.push_back(k);
        out.resize(e.size());std::iota(out.begin(),out.end(),0);
        v.push_back({{0,arcs()},{0,arcs()},0});offset=a.p;
    }
    int check(const diag::Dense&d,int p,const Grammar&g)const{
        VI start(arcs(),-1);int root=-1,m=0;
        struct Visit{int src,label,extra;};
        vector<Visit> path(mass(),{-1,0,0});
        int id=0;
        for(auto u:v){
            if(mp==id++)root=m+offset;
            int w=0;
            for(int x=u.i.l;x<u.i.r;x++){
                int j=in[x];assert(start[j]<0);start[j]=m+w;w+=e[j].width;
            }
            m+=w;
        }
        assert(m==int(path.size())&&root>=0);
        int n=0;
        for(auto u:v){
            for(int i=u.o.l;i<u.o.r;i++){
                int j=out[i];
                assert(start[j]>=0);
                for(int t=0;t<e[j].width;t++){
                    auto&dst=path[start[j]+t];assert(dst.src<0);
                    dst={n++,e[j].word,u.word};
                }
            }
        }
        assert(n==m);
        int k=root,count=0,x=p;
        Bytes spelling;VI stack;
        do{
            auto u=path[k];assert(u.src>=0);
            g.write(u.label,spelling,stack);g.write(u.extra,spelling,stack);
            k=u.src;
            assert(++count<=m);
        }while(k!=root);
        assert(int(spelling.size())==d.period);
        for(Byte b:spelling){
            assert(d.f[x]==b);x=d.psi[x];
        }
        assert(x==p);
        return count;
    }
};
enum Kind{Merge,Fork,Root};
struct Section{List i,o;int word;Kind k;};
struct Log{
    int groups=0,ties=0,merges=0,forks=0,mixes=0,peaks=0,leaves=0,rings=0;
    int64_t split_cost=0,tree_steps=0;
    int height=0,peak_width=0,mixed_width=0;
};
struct Round{
    const Level&x;
    Grammar&g;
    Level y;
    Log z;
    vector<Section> h;
    VI tail,head,leaf,roots;
    struct Work{int u,word,depth;};
    vector<Work> work;
    Bytes used;
    int mark=-1;
    Round(const Level&s,Grammar&dict):x(s),g(dict),tail(x.arcs(),-1),head(x.arcs(),-1),leaf(x.arcs(),-1),used(x.arcs()){}
    void divide(){
        int id=0;
        for(auto v:x.v){
            int i=v.i.l,j=v.o.l,base=0;
            while(i<v.i.r){
                int a=i,b=j,l=0,r=0;
                do{
                    bool up=l<=r,down=r<=l;
                    if(up){assert(i<v.i.r);int e=x.in[i++];head[e]=h.size();l+=x.e[e].width;}
                    if(down){assert(j<v.o.r);int e=x.out[j++];tail[e]=h.size();r+=x.e[e].width;}
                }while(l!=r);
                Kind k;
                if(id==x.mp&&base==x.offset){
                    k=Root;assert(l==1&&mark<0);mark=h.size();
                }else if(j-b==1){
                    k=Merge;if(i-a==1)z.ties++;else z.merges++;
                }else if(i-a==1){k=Fork;z.forks++;}
                else{k=Root;roots.push_back(h.size());z.mixes++;z.mixed_width+=l;}
                if(base)z.split_cost+=g.size(v.word);
                h.push_back({{a,i},{b,j},v.word,k});base+=l;
            }
            assert(j==v.o.r);id++;
        }
        z.groups=h.size();
        assert(mark>=0);
    }
    // One direction collects each incident tree in order. Independently
    // give the leaves in each tree their initial and final dimensions.
    template<bool forward>List grow(int first,bool peak){
        auto&data=forward?y.out:y.in;
        const auto&order=forward?x.out:x.in;
        const auto&next=forward?head:tail;
        Kind kind=forward?Fork:Merge;
        int begin=data.size(),initial=peak?h[first].word:0;
        work.push_back({first,initial,0});
        while(!work.empty()){
            auto t=work.back();work.pop_back();
            if(t.u<0){
                int e=~t.u;
                if(leaf[e]<0){leaf[e]=y.arcs();y.e.push_back(x.e[e]);}
                int j=leaf[e];data.push_back(j);
                assert(!(used[e]&(forward?1:2)));used[e]|=forward?1:2;
                int&u=y.e[j].word;
                u=forward?g.then(t.word,u):g.then(u,t.word);
                z.tree_steps+=t.depth;z.height=max(z.height,t.depth);
                continue;
            }
            auto list=forward?h[t.u].o:h[t.u].i;
            for(int j=list.r;j-->list.l;){
                int e=order[j],v=next[e];auto w=x.e[e].word;
                if(h[v].k==kind){
                    assert(!used[e]);used[e]=3;
                    int u=forward?g.then(g.then(t.word,w),h[v].word):g.then(h[v].word,g.then(w,t.word));
                    work.push_back({v,u,t.depth+1});
                }else work.push_back({~e,t.word,t.depth+1});
            }
        }
        return {begin,int(data.size())};
    }
    void vertex(int u,int v,int label,bool peak){
        List i=grow<false>(u,peak),o=grow<true>(v,peak);
        y.v.push_back({i,o,label});
    }
    void build(){
        divide();
        vertex(mark,mark,h[mark].word,false);
        for(int u:roots)vertex(u,u,h[u].word,false);
        for(int j=0;j<x.arcs();j++){
            int u=tail[j],v=head[j];
            if(h[u].k==Merge&&h[v].k==Fork){
                assert(!used[j]);used[j]=3;
                vertex(u,v,x.e[j].word,true);
                z.peaks++;z.peak_width+=x.e[j].width;
            }
        }
        // A disjoint cycle of relays has no root. It cannot contain
        // primary. Remove the cycle after confirming its exact shape.
        for(int j=0;j<x.arcs();j++)if(used[j]!=3){
            int e=j;z.rings++;
            do{
                assert(!used[e]);used[e]=3;
                int v=head[e];assert(h[v].k==Merge&&h[v].i.size()==1);
                e=x.out[h[v].o.l];
            }while(e!=j);
        }
        assert(y.in.size()==y.e.size()&&y.out.size()==y.e.size());
        z.leaves=y.arcs();
        assert(y.mass()==1+z.peak_width+z.mixed_width);
    }
};
} // trees2

#pragma once
#include "../eliminate/join.hpp"
#include <map>
namespace exposed{
using namespace eliminate;
struct Spot{
    int owner=-1,target=-1,span=0,width=0;
};
struct Log{
    int contacts=0,changes=0,head=0,wide=0,requests=0,immediate=0;
    int first=0,largest=0,revisits=0,nonhead=0,peek=0,primary=0;
    int64_t writing=0,detached=0,still=0,live=0,missed=0;
};
struct None{
    void begin(int,int,int){}
    void on(int,int,int,int,int,int,int,bool,bool,bool){}
    void ends(int,int,int,int){}
    void used(int,int,int){}
};
template<class Actor=None>struct Search:State<Length>{
    Actor action;
    std::map<int,Spot> answers;
    int root=-1,key=-1,at=0,active=-1;
    Log h;
    VI sequence,where;
    explicit Search(const GraphInput&strips,const Graph&graph):State<Length>(strips,graph){
        root=start;
        for(int i=0;i<int(g.arcs.size());i++)if(forced[i]){
            auto x=end[2*i];assert(x.peer<0);
            note(~x.peer,x.owner,-1,0,x.width);
        }
    }
    void note(int y,int v,int target,int span,int width){
        assert(y>=0&&width>0&&(v<0)==(target>=0));
        h.changes++;
        if(y<=key&&key<y+width){
            h.wide+=width>1;
            h.nonhead+=y<key;
            h.immediate++;
            // The complete extent through this stage is known. Carry the
            // position, never its previous letters. A cut needs one lookup.
            active=v;
        }
        answers[y]={v,target,span,width};
    }
    void consume(int v){
        action.begin(v,at,key);
        int i=in[v],j=out[v],k=0;
        in[v]=out[v]=-1;
        assert(i>=0&&j>=0);
        while(i>=0){
            auto l=end[i],r=end[j];
            int x=l.peer,y=r.peer;
            int w=min(l.width,r.width);
            auto nexti=l.after,nextj=r.after;
            bool p=l.width>w,q=r.width>w;
            bool demand=y<0&&~y<=key&&key<~y+w;
            action.on(i,j,x,y,l.label,r.label,w,p,q,demand);
            if(p)shrink(i,j,w);
            if(q)shrink(j,i,w);
            int m=l.label+r.label+1;
            z.duplicated+=p?l.label:q?r.label:0;z.splices++;
            z.work+=m;
            if(demand){
                assert(active==v&&key>=0&&at+r.label<g.n);
                h.writing+=l.label+1;
                h.detached+=r.label;
                if(w==1)h.live+=r.label;
                else h.missed+=r.label;
                h.largest=max(h.largest,l.label+1);
                if(sequence.empty())h.first=l.label+1;
                sequence.push_back(v);where.push_back(at+r.label);
                active=-2;
            }else h.still+=m;
            attach(x,y,w,m);
            if(y<0){
                if(x>=0)note(~y,end[x].owner,-1,m,w);
                else note(~y,-1,~x,m,w);
            }else if(x>=0&&end[x].peer<0)note(~end[x].peer,end[x].owner,-1,0,w);
            k+=w;
            if(!p)i=nexti;
            if(!q)j=nextj;
        }
        action.ends(v,a.e[v].word-1,at,key);
        assert(j<0&&k==g.mark[v].w&&active!=v&&active!=-2);
    }
    int serve(){
        key=root;
        do{
            auto f=answers.upper_bound(key);assert(f!=answers.begin());--f;
            int b=f->first;
            auto u=f->second;
            assert(b<=key&&key<b+u.width);h.requests++;
            active=u.owner;
            if(active<0)h.revisits++;
            while(active>=0)consume(active);
            if(u.owner>=0){
                auto k=answers.upper_bound(key);assert(k!=answers.begin());--k;
                b=k->first;u=k->second;h.peek++;
            }
            assert(u.owner<0&&u.span>0&&b<=key&&key<b+u.width);
            action.used(b,at,u.span);
            at+=u.span;
            key=u.target+key-b;
            assert(at<=g.n&&h.requests<=z.visits);
        }while(key!=root);
        int marked=at;
        key=-1;
        for(int v=0;v<g.r;v++)if(in[v]>=0)consume(v);
        assert(z.weighted==g.n&&z.forward==z.visits&&z.words==int(answers.size()));
        assert(z.duplicated+z.splices==z.final);
        assert(h.immediate==int(sequence.size())&&h.still+h.writing+h.detached==z.work);
        return marked;
    }
};
using Seek=Search<>;
} // namespace exposed

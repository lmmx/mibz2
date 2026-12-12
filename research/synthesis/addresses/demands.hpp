#pragma once
#include "../poles/peaks.hpp"
namespace demands{
using namespace peaks;
struct Piece{
    int start,used=0,first=-1,last=0,firstWidth=0,length=0;
};
struct Table{
    vector<Piece> part;
    VI node,cost;
    Bytes split;
    int wide=0,fresh=0,call=0;
    explicit Table(const Search&s,const Gaps&q):node(q.n,-1),cost(q.r),split(q.n){
        VI g,stack;
        for(int i=0;i<q.n;i++)if(q.inner[i]&&!q.arrive[i]){
            g.clear();int j=i;
            do{g.push_back(j);j=q.link[j];}while(q.inner[j]);
            auto h=[&](int j){return s.base[q.owner[j]].priority;};
            int high=-1;
            for(int k=int(g.size());k-->0;){
                int x=g[k];if(h(x)>high){split[x]=3;high=h(x);}
            }
            stack.clear();
            for(int x:g){
                while(!stack.empty()&&h(stack.back())<=h(x))stack.pop_back();
                int any=stack.empty()||split[stack.back()]==3;
                assert(!split[x]||any);
                if(any)split[x]|=1;
                stack.push_back(x);
            }
        }
        for(int i=0;i<q.n;i++){
            if(!q.inner[i])split[i]=3;
            if(split[i]==3){node[i]=part.size();part.push_back({i});fresh++;}
            else node[i]=node[i-1];
            if(split[i]){
                part[node[i]].used++;cost[q.owner[i]]++;call++;
            }
        }
        part.push_back({q.n});
        int total=0;
        for(int i=0;i<fresh;i++){wide+=width(i)>1;total+=part[i].used;}
        assert(total==call);
    }
    int width(int j)const{return part[j+1].start-part[j].start;}
    template<class F>void visit(const Search&s,const Gaps&q,F fn){
        struct Request{int pos,node,mark;};
        vector<Request> frames;
        int x=s.p,work=0,t=0;
        for(;;){
            auto&v=s.base[q.owner[x]];
            if(!frames.empty()&&v.priority>=s.base[q.owner[frames.back().pos]].priority){
                auto f=frames.back();frames.pop_back();
                auto&a=part[f.node];a.length=t-f.mark;
                assert(a.length>0);
                fn(f.node,f.pos,t,a.length,false,true,s,q,*this);
                if(frames.empty())break;
                continue;
            }
            int j=node[x];auto&a=part[j];work++;
            int w=frames.empty()?1:width(frames.back().node);
            if(a.first>=0){
                assert(a.length>0);
                fn(j,x,t,a.length,true,false,s,q,*this);a.last=work;
                a.firstWidth+=w;
                // The checker can walk the copied letters to validate every claimed interval instead.
                for(int i=0;i<a.length;i++)x=q.link[x];
                t+=a.length;
            }else{
                a.first=a.last=work;a.firstWidth=w;
                fn(j,x,t,0,false,false,s,q,*this);
                frames.push_back({x,j,t});t++;x=q.link[x];
            }
        }
        assert(t==s.n&&work==call);
        for(int i=0;i<fresh;i++)assert(part[i].first>=0&&part[i].length>0&&part[i].firstWidth==width(i));
    }
};
}

#pragma once
#include "../diagonal/test.hpp"
#include <algorithm>
namespace previous{
using namespace diag;
using std::max;using std::min;using VI=vector<int>;
struct Result{
    int asks=0,writes=0,wide=0,bound=0,insert=0,reuse=0;
    int memory=0,cover=0,solo=0,source=0,peak=0;
    int longCalls=0,longBytes=0,longest=0;
    int64_t assignments=0;
};
struct Range{int begin,end,delta,priority,symbol;};
struct Alias{int begin,end,delta,priority,at,bytes,origin;};
struct Frame{int start,mark,left,right,priority;};
// The dense arrays here make all lookups explicit for the experiment.
// No address, priority, earlier occurrence or itinerary is given.
struct Search{
    vector<Range> base;
    vector<Alias> arc;
    VI page;
    vector<Frame> stack;
    Bytes out;
    Result z;
    int n,p,lazy=0,prior=0,current=0;
    char mode;
    void add(int lo,int hi,int delta,int symbol){
        if(hi<=lo)return;
        int i=base.size(),w=hi-lo;
        base.push_back({lo,hi,delta,0,symbol});
        switch(mode){
            case 'H':base[i].priority=w;break;
            case 'W':base[i].priority=n-w;break;
            case 'U':base[i].priority=n;break;
            case 'L':base[i].priority=lo;break;
            case 'R':base[i].priority=n-lo;break;
            case 'D':base[i].priority=int((uint32_t(lo)*2654435761u)>>2);break;
            case 'B':base[i].priority=w<=16?n:n-w;break;
            default:std::abort();
        }
        if(lo==p)base[i].priority=0x7fffffff;
        std::fill(page.begin()+lo,page.begin()+hi,~i);
    }
    Search(const Column&c,char priorities,int policy):page(c.n),n(c.n),p(c.primary),lazy(policy),mode(priorities){
        auto start=counts(c);
        for(auto s:c.runs){
            int lo=start[s.symbol],end=lo+s.len,delta=s.source-lo;
            start[s.symbol]=end;
            if(lo<=p&&p<end){
                add(lo,p,delta,s.symbol);add(p,p+1,delta,s.symbol);add(p+1,end,delta,s.symbol);
            }else add(lo,end,delta,s.symbol);
        }
        out.resize(n);
    }
    void restrict_by(int l,int r){
        auto&e=stack.back();
        e.left=min(e.left,l);e.right=min(e.right,r);
    }
    void save(const Frame&f,int x){
        int size=current-f.mark;
        assert(size>0);
        z.source+=int(stack.size()==1);
        int width=f.left+f.right;
        if(width>1){
            z.wide++;
            if(size==1)z.solo++;
            int lo=f.start-f.left,hi=f.start+f.right;
            int id=arc.size();
            arc.push_back({lo,hi,x-f.start,f.priority,f.mark,size,~page[f.start]});
            z.insert++;z.assignments+=width;
            for(int j=lo;j<hi;j++){
                int old=page[j];
                if(old>=0){
                    assert(lazy&&arc[old].bytes>=size);
                    z.bound++;
                }
                page[j]=id;
            }
        }
    }
    int go(){
        int x=p;
        for(;;){
            int item=page[x];
            int key=item<0?base[~item].priority:arc[item].priority;
            if(!stack.empty()&&key>=stack.back().priority){
                if(!lazy){
                    auto&target=base[item<0?~item:arc[item].origin];
                    restrict_by(x-target.begin,target.end-x);
                }
                auto f=stack.back();save(f,x);
                stack.pop_back();
                if(stack.empty())break;
                restrict_by(f.left,f.right);
                continue;
            }
            z.asks++;
            if(item>=0){
                auto r=arc[item];
                int l=x-r.begin,w=r.end-x;
                assert(l>=0&&w>0&&r.at+r.bytes<=current&&current+r.bytes<=n);
                restrict_by(l,w);x+=r.delta;
                std::memcpy(out.data()+current,out.data()+r.at,r.bytes);current+=r.bytes;
                z.reuse++;z.cover+=r.bytes;
                if(r.bytes>=16){z.longCalls++;z.longBytes+=r.bytes;}
                z.longest=max(z.longest,r.bytes);
            }else{
                auto&v=base[~item];
                if(mode=='U'&&v.priority==n)v.priority=prior++;
                assert(stack.empty()||v.priority<stack.back().priority);
                stack.push_back({x,current,x-v.begin,v.end-x,v.priority});
                z.peak=max(z.peak,int(stack.size()));z.writes++;
                assert(current<n);out[current++]=Byte(v.symbol);
                x+=v.delta;
            }
        }
        assert(x==p&&z.writes+z.cover==current&&z.asks==z.writes+z.reuse);
        if(!lazy)assert(z.assignments<=n);
        return current;
    }
};
} // namespace previous

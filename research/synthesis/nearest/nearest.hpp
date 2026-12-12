#pragma once
#include "../batch/chain.hpp"
namespace nearest {
using namespace batch;
struct Prior {
    vector<Pair> right;
    int pop=0,peak=0;
    explicit Prior(const Window& g):right(g.count){
        vector<int> st;
        for(int s:{0,1}){
            st.clear();st.push_back(-1);
            for(int j:g.list[s]){
                while(st.back()>j){st.pop_back();++pop;}
                right[j].x[s]=st.back()<0?g.count:st.back();st.push_back(j);
                peak=std::max(peak,int(st.size())-1);
            }
        }
    }
};
struct Near : Chain {
    vector<Pair> corner;
    int over=0,extra=0,top=0,across=0,clips=0,below=0,unmatched=0;
    Near(int size,int r):Chain(size),corner(r+1){corner.back()=root;}
    int begin(int s,int src,int high){
        auto& q=a[s];int i=corner[src].x[s],old=-1,k=0;
        assert(i>=0);
        while(start(s,i)>=high){
            ++k;old=i;i=q[i].prev;assert(i>=0);
        }
        over+=k;extra+=k>0;top=std::max(top,k);
        assert(q[i].high>=high);
        if(q[i].high>high){
            old=i;i=split(s,i,q[i].high-high);++clips;
        }
        if(old<0)corner[src].x[s]=-1;
        else q[old].prev=-1;
        return i;
    }
    bool add(Wire e,int pos,Pair near){
        int y=begin(0,near.x[0],e.l+e.w),x=begin(1,near.x[1],e.f+e.w);
        auto& l=a[0];auto& f=a[1];int before=b.steps;
        int w=e.w;
        while(w){
            assert(x>=0&&y>=0);
            int u=f[x].mate,v=l[y].mate;
            if(u==y)return false;
            int i=f[x].w,j=l[y].w;
            assert(l[u].w==i&&f[v].w==j);
            assert(f[x].high==e.f+w&&l[y].high==e.l+w);
            int k=std::min({i,j,w});
            if(i>k)split(1,x,k);
            if(j>k)split(0,y,k);
            if(k==w){below+=(i>k)+(j>k);unmatched+=i>k&&j>k;}
            ++b.steps;b.one+=k==1;b.exact+=i==j;
            b.pure+=!l[u].word&&!l[y].word;
            int h=pair(pair(l[u].word,e.a+1),l[y].word);
            l[u].mate=v;f[v].mate=u;l[u].word=h;
            w-=k;--b.live;
            x=f[x].prev;y=l[y].prev;
        }
        assert(x<0||f[x].high==e.f);assert(y<0||l[y].high==e.l);
        corner[pos].x[0]=y;corner[pos].x[1]=x;
        m-=e.w;b.simple+=b.steps==before+1;b.width=std::max(b.width,b.steps-before);
        return true;
    }
    bool go(const vector<Wire>& order,const Prior& p){
        for(int j=0;j<int(order.size());j++)if(!add(order[j],j,p.right[j]))return false;
        assert(b.live==1+b.cuts-b.steps&&b.pairs==int(book.rules.size())-257);
        return true;
    }
    // Reconnect lists in reverse physical order at each side. For
    // checking intermediate states take only the disclosed prefix.
    vector<Vertex> readback(const Window& order,int count,bool physical=false)const{
        vector<int> rank(a[0].size(),-1);
        vector<Vertex> q;
        for(int s:{1,0}){
            int x=m,last=n;
            auto walk=[&](int i){
                for(;i>=0;i=a[s][i].prev){
                    auto z=a[s][i];
                    x-=z.w;assert(x>=0&&last>=z.high);last=z.high-z.w;
                    assert(a[!s][z.mate].mate==i&&a[!s][z.mate].w==z.w);
                    if(s){
                        assert(rank[z.mate]<0);
                        rank[z.mate]=physical?last:x;
                    }else{
                        assert(rank[i]>=0);
                        q.push_back({physical?last:x,rank[i],z.w,z.word});
                    }
                }
            };
            walk(corner.back().x[s]);
            for(int j:order.list[s])if(j<count)walk(corner[j].x[s]);
            assert(!x);
        }
        assert(int(q.size())==b.live);
        std::reverse(q.begin(),q.end());return q;
    }
};
}

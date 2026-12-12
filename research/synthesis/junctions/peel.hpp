#pragma once
#include "../diagonal/test.hpp"
#include "../suffix/sweep.hpp"
#include <random>
namespace junctions {
using namespace diag;
using suffix::Book;
struct Edge {int a[2],w,word;}; // F to L
struct Border {
    int left=-1,right=-1;
    bool present()const{return left!=-1||right!=-1;}
};
struct Stats {
    int initial=0,offers=0,stale=0,red=0,by[2]={},moved=0,units=0,alone=0;
    int many=0,widest=0,most=0,peak=0,words=0,links=0,area=0,cuts=0;
};
struct Peel {
    vector<Edge> e;
    vector<Border> b[2];
    vector<int> q;
    Book book;
    int n,mark=-1,phase=1,live=0;
    bool closed=false;
    Stats h;
    explicit Peel(const Column& c):n(c.n){
        for(auto& s:b)s.resize(n+1);
        auto add=[&](int f,int l,int w,int word){
            if(!w)return;
            int i=e.size();e.push_back({{f,l},w,word});
            for(int s:{0,1}){
                int x=e[i].a[s];b[s][x].right=i;b[s][x+w].left=i;
            }
            ++live;
        };
        auto z=counts(c);
        for(auto a:c.runs){
            int f=z[a.symbol],l=a.source,w=a.len,p=c.primary-l,t=a.symbol+1;
            z[a.symbol]+=w;
            if(p>=0&&p<w){
                add(f,l,p,t);mark=int(e.size());add(f+p,l+p,1,t);add(f+p+1,l+p+1,w-p-1,t);
            }else add(f,l,w,t);
        }
        assert(mark>=0);h.initial=live;
        for(int i=0;i<live;i++)for(int s:{0,1})offer(i,s);
    }
    bool can(int i,int s)const{
        if(i<0||i==mark||!e[i].w)return false;
        int x=e[i].a[s];
        return b[1-s][x].present()&&b[1-s][x+e[i].w].present();
    }
    void offer(int i,int s){
        if(can(i,s)){
            h.offers++;
            q.push_back(2*i+s);
        }
    }
    // Delete the occurrence at side s, moving the whole list at t.
    // A retired boundary remains detectable but new cuts can only
    // occur inside a live segment.
    void erase(int i,int s){
        int t=1-s,l=e[i].a[s],r=e[i].a[t],w=e[i].w;
        if(l==r){closed=true;return;}
        assert(l+w<=r||r+w<=l);
        auto& a=b[t];
        ++h.red;++h.by[s];h.units+=w==1;--live;
        h.widest=std::max(h.widest,w);
        int word=e[i].word;e[i].w=0;
        int d=0,count=0;
        while(d<w){
            int j=a[l+d].right;
            assert(0<=j&&e[j].w&&j!=i&&e[j].a[t]==l+d);
            int k=e[j].w;++count;
            e[j].a[t]=r+d;
            e[j].word=s?book.pair(word,e[j].word):book.pair(e[j].word,word);
            if(s&&j==mark)phase+=book.len(word);
            assert(book.len(e[j].word)<=n);
            a[r+d].right=j;a[r+d+k].left=j;
            if(d&&b[s][r+d].present()){
                auto c=b[s][r+d];
                offer(c.left,s);offer(c.right,s);
            }
            offer(j,t);
            d+=k;
        }
        assert(d==w);
        h.most=std::max(h.most,count);
        h.alone+=count==1;h.many+=count>1;h.moved+=count;
    }
    bool run(int mode,int seed=0){
        std::mt19937 g(seed);
        size_t head=0;
        while(head<q.size()){
            h.peak=std::max(h.peak,int(q.size()-head));
            int u;
            if(!mode)u=q[head++];
            else{
                if(mode==2)std::swap(q.back(),q[g()%q.size()]);
                u=q.back();q.pop_back();
            }
            int i=u/2,s=u&1;
            if(!can(i,s)){++h.stale;continue;}
            erase(i,s);
            if(closed)return false;
        }
        int area=0;
        for(int i=0;i<int(e.size());i++)if(e[i].w){
            for(int s:{0,1})assert(!can(i,s));
            int x=e[i].a[0];h.cuts+=b[1][x].present();
            area+=e[i].w*book.len(e[i].word);
            h.area+=e[i].w;h.links++;
        }
        assert(h.links==live&&area==n);
        h.words=int(book.rules.size())-257;
        return true;
    }
    // Dense control for retained order and grammar. Fill the F
    // side by the original positions, including any live suborder.
    bool audit(const Column& c,bool signatures,vector<int>& sig)const{
        Dense d(c);
        vector<int> at(n,-1);
        for(int i=0;i<int(e.size());i++){
            auto x=e[i];
            for(int j=0;j<x.w;j++)at[x.a[0]+j]=i;
        }
        if(d.period<c.n)return false;
        int next=mark,k=0;
        Bytes out;
        for(int j=0;j<h.area;j++){
            int i=next;
            if(j)assert(i!=mark);
            auto x=e.at(i);
            assert(x.w>k&&k>=0);
            if(signatures){
                sig.push_back(x.w);sig.push_back(k);
                sig.push_back(b[1][x.a[0]].present());
                sig.push_back(b[0][x.a[1]].present());
            }
            book.spell(x.word,out);
            int l=x.a[1]+k;next=at.at(l);
            k=l-e.at(next).a[0];
        }
        assert(next==mark&&k==0&&int(out.size())==n);
        std::rotate(out.begin(),out.begin()+phase,out.end());
        int p=c.primary;
        for(int v:out){assert(v==d.f[p]);p=d.psi[p];}
        return true;
    }
};
}

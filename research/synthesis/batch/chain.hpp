#pragma once
#include "../exterior/check.hpp"
namespace batch {
using namespace exterior;
struct Window {
    vector<int> list[2];
    int count=0;
};
struct Groups {
    vector<Window> bin;
    vector<int> when;
    vector<Wire> order;
    // Each list in a bin in decreasing original coordinates.
    // Insertion numbers within bins in decreasing width, or L order.
    Groups(const vector<Wire>& w,int bits,bool exact=true){
        auto group=[&](int k){return (31-__builtin_clz(unsigned(k)))/bits;};
        int top=0;
        for(auto e:w)top=std::max(top,group(e.w));
        vector<vector<int>> g(top+1);
        vector<int> idx(w.size());
        for(int i=0;i<int(w.size());i++)g[group(w[i].w)].push_back(i);
        for(int j=top;j>=0;j--)if(!g[j].empty()){
            auto v=g[j];
            if(exact)std::stable_sort(v.begin(),v.end(),[&](int a,int b){return w[a].w>w[b].w;});
            int a=order.size();bin.emplace_back();auto& q=bin.back();
            for(int i:v){
                idx[i]=order.size();order.push_back(w[i]);when.push_back(a);++q.count;
            }
            for(auto i=g[j].rbegin();i!=g[j].rend();++i)q.list[0].push_back(idx[*i]);
            q.list[1]=q.list[0];
            std::sort(q.list[1].begin(),q.list[1].end(),[&](int i,int j){return order[i].f>order[j].f;});
        }
    }
};
struct Bill {
    int live=0,peak=0,steps=0,one=0,cuts=0,in=0,scans=0,outside=0;
    int exact=0,simple=0,pure=0,width=0,mass=0,classes=0,pairs=0,acts=0;
};
// Immutable right end on each side. Mate and previous point into the
// opposite and same list respectively. Word stored at L only.
struct End {int high,prev,mate,w,word;};
struct Pair {int x[2]={-1,-1};};
struct Chain {
    vector<End> a[2];
    Pair root;
    vector<Pair> end;
    Book book;
    Bill b;
    int n,m;
    explicit Chain(int size):n(size),m(size){
        for(int s:{0,1}){
            root.x[s]=0;a[s].push_back({n,-1,0,n,0});
        }
        ++b.live;
    }
    int start(int s,int i)const{return a[s][i].high-a[s][i].w;}
    int split(int s,int i,int k){
        // Keep k slots at the right, with the same handle. Give
        // both newly exposed left ends the same fresh number.
        auto x=a[s][i];int j=x.mate;auto y=a[!s][j];
        assert(x.w>k&&k>0&&y.w==x.w&&y.mate==i);
        int id=a[s].size();
        x.mate=y.mate=id;x.high-=k;y.high-=k;
        x.w-=k;y.w-=k;++b.cuts;
        a[s][i].w=a[!s][j].w=k;
        a[s][i].prev=a[!s][j].prev=id;
        a[s].push_back(x);a[!s].push_back(y);
        b.peak=std::max(b.peak,++b.live);
        return id;
    }
    void take(const Groups& t,const Window& g,int s){
        int outside=-1;
        auto& v=a[s];
        auto advance=[&]() -> int& {return outside<0?root.x[s]:v[outside].prev;};
        for(int j:g.list[s]){
            auto u=t.order[j];int l=s?u.f:u.l,r=l+u.w;
            int i=advance();
            while(start(s,i)>=r){++b.outside;outside=i;i=v[i].prev;assert(i>=0);}
            assert(v[i].high>=r);
            if(v[i].high>r){
                outside=i;++b.outside;
                i=split(s,i,v[i].high-r);
            }
            end[j].x[s]=i;
            ++b.scans;
            while(start(s,i)>l){i=v[i].prev;assert(i>=0);++b.scans;}
            if(start(s,i)<l)split(s,i,v[i].high-l);
            assert(start(s,i)==l);
            advance()=v[i].prev;v[i].prev=-1;
        }
    }
    int pair(int a,int c){b.pairs+=a&&c;return a?book.pair(a,c):c;}
    bool splice(Pair p,Wire e){
        auto& l=a[0];auto& f=a[1];int before=b.steps;
        int x=p.x[1],y=p.x[0],w=e.w;
        while(x>=0){
            assert(y>=0&&w>0);
            int u=f[x].mate,v=l[y].mate;
            if(u==y)return false;
            int i=f[x].w,j=l[y].w;
            assert(l[u].w==i&&f[v].w==j);
            if(i>j)split(1,x,j);
            if(j>i)split(0,y,i);
            int k=std::min(i,j);++b.steps;b.one+=k==1;b.exact+=i==j;
            b.pure+=!l[u].word&&!l[y].word;
            int h=pair(pair(l[u].word,e.a+1),l[y].word);
            l[u].mate=v;f[v].mate=u;l[u].word=h;
            w-=k;--b.live;
            x=f[x].prev;y=l[y].prev;
        }
        assert(!w&&y<0);
        m-=e.w;b.simple+=b.steps==before+1;b.width=std::max(b.width,b.steps-before);
        return true;
    }
    bool window(const Groups& t,int g,int start){
        auto& h=t.bin[g];++b.classes;
        b.mass+=b.live;
        int q=b.cuts;
        take(t,h,0);take(t,h,1);
        b.in+=b.cuts-q;b.acts+=b.live;
        for(int j=start;j<start+h.count;j++)
            if(!splice(end[j],t.order[j]))return false;
        return true;
    }
    bool run(const Groups& t){
        end.resize(t.order.size());
        int i=0;
        for(int j=0;j<int(t.bin.size());j++){
            if(!window(t,j,i))return false;
            i+=t.bin[j].count;
        }
        assert(b.live==1+b.cuts-b.steps&&b.pairs==int(book.rules.size())-257);
        return true;
    }
    vector<Vertex> table(bool physical=false)const{
        vector<int> rank(a[0].size(),-1);
        auto& l=a[0];auto& f=a[1];
        int x=m,last=n;
        for(int i=root.x[1];i>=0;i=f[i].prev){
            auto u=f[i];x-=u.w;
            assert(x>=0&&u.high<=last&&u.mate>=0&&rank[u.mate]<0);
            last=u.high-u.w;rank[u.mate]=physical?last:x;
        }
        assert(!x);
        int z=m;vector<Vertex> q;
        last=n;
        for(int i=root.x[0];i>=0;i=l[i].prev){
            auto u=l[i];z-=u.w;
            assert(z>=0&&u.high<=last&&u.mate>=0&&rank[i]>=0);
            last=u.high-u.w;
            assert(f[u.mate].mate==i&&f[u.mate].w==u.w);
            q.push_back({physical?last:z,rank[i],u.w,u.word});
        }
        assert(!z&&int(q.size())==b.live);
        std::reverse(q.begin(),q.end());return q;
    }
};
}

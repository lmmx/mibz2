#pragma once
#include "../diagonal/test.hpp"
#include <deque>
namespace paths {
using namespace diag;
struct Edge {int f,l,w,word;};
struct Order {
    vector<Edge> e;
    vector<int> F,L;
    int n=0,p=-1;
    void load(const Column& c){
        n=c.n;p=c.primary;
        auto start=counts(c);std::array<int,257> index{};
        for(auto y:c.runs){
            int f=start[y.symbol],w=y.len,x=y.source,z=p-x;
            auto put=[&](int i,int k){
                if(!k)return;
                L.push_back(e.size());
                e.push_back({f+i,x+i,k,y.symbol+1});
                index[y.symbol+1]++;
            };
            if(z>=0&&z<w){put(0,z);put(z,1);put(z+1,w-z-1);}
            else put(0,w);
            start[y.symbol]+=w;
        }
        std::partial_sum(index.begin(),index.end(),index.begin());
        F.resize(L.size());
        for(int j:L)F[index[e[j].word-1]++]=j;
    }
};
struct Stats {
    int overlaps=0,offered=0,chosen=0,mass=0,price=0,cycles=0,cut=0;
    int exact=0,one=0,both=0,self=0,paths=0,peak=0,opened=0;
    int split=0,parts=0,shrunk=0,area=0,vol=0,maxlen=0,cap=0;
    int64_t score=0;
};
struct Choice {
    int u,v,k,extra,index;
    int64_t weight;
};
struct Pick {
    vector<Choice> options;
    vector<int> prev,next,used;
    Stats h;
    static int delta(const Edge& a,const Edge& b){
        return int(a.l!=b.f)+int(a.l+a.w!=b.f+b.w)-1;
    }
    void propose(const Order& a,int cost,int minimum){
        int l=0,f=0,lastl=0,lastf=0;
        int n=a.e.size();
        h.price=cost;
        while(l<n&&f<n){
            int i=a.L[l],j=a.F[f];
            auto x=a.e[i],y=a.e[j];
            int p=std::max(x.l,y.f),z=std::min(x.l+x.w,y.f+y.w),w=z-p;
            assert(w>0);
            ++h.overlaps;
            if(i==j)++h.self;
            int d=delta(x,y);
            int64_t value=static_cast<int64_t>(w)-static_cast<int64_t>(cost)*d;
            if(i!=j&&!(p<=a.p&&a.p<z)&&w>=minimum&&value>0){
                options.push_back({i,j,w,d,std::min(lastl,lastf),value});
                ++h.offered;
            }
            if(z==x.l+x.w){++l;lastl=options.size();}
            if(z==y.f+y.w){++f;lastf=options.size();}
        }
        assert(l==n&&f==n);
    }
    void select(int r){
        int m=options.size();
        vector<int64_t> v(m+1);
        for(int j=0;j<m;j++){
            auto x=options[j];
            v[j+1]=std::max(v[j],v[x.index]+x.weight);
        }
        h.score=v[m];
        prev.assign(r,-1);next.assign(r,-1);used.assign(r,-1);
        while(m){
            if(v[m]==v[m-1]){--m;continue;}
            auto x=options[m-1];
            assert(prev[x.v]<0&&next[x.u]<0);
            prev[x.v]=x.u;next[x.u]=x.v;
            used[x.u]=m-1;m=x.index;
        }
    }
    void open(int r){
        vector<char> seen(r);
        for(int i=0;i<r;i++)if(prev[i]<0)
            for(int j=i;j>=0;j=next[j]){assert(!seen[j]);seen[j]=true;}
        for(int i=0;i<r;i++)if(!seen[i]){
            int b=i;
            for(int j=i;!seen[j];j=next[j]){
                if(options[used[b]].weight>options[used[j]].weight)b=j;
                seen[j]=true;
            }
            ++h.cycles;h.cut+=options[used[b]].k;
            prev[next[b]]=-1;next[b]=used[b]=-1;
        }
        for(int i=0;i<r;i++)if(next[i]>=0){
            auto x=options[used[i]];h.mass+=x.k;++h.chosen;
            h.exact+=x.extra==-1;h.one+=!x.extra;h.both+=x.extra==1;
        }
    }
    Pick(const Order& x,int cost,int minimum=1){
        propose(x,cost,minimum);select(x.e.size());open(x.e.size());
    }
    // Tiny test only. Find every independent set of offers.
    int64_t brute(int i,int u=-1,int v=-1)const{
        if(i==int(options.size()))return 0;
        auto x=options[i];int64_t b=brute(i+1,u,v);
        if(x.u!=u&&x.v!=v)b=std::max(b,x.weight+brute(i+1,x.u,x.v));
        return b;
    }
};
struct Grammar {
    struct Slice {int off,count,len;};
    vector<Slice> words;
    vector<int> items;
    Grammar(){words.resize(257,{0,0,1});}
    int len(int j)const{return words[j].len;}
    int add(int start,int finish,int n){
        assert(n>0&&start<finish);
        if(finish==start+1){assert(len(items[start])==n);return items[start];}
        int id=words.size();words.push_back({start,finish-start,n});
        return id;
    }
    void spell(int id,Bytes& v,vector<int>& st)const{
        st.push_back(id);
        while(!st.empty()){
            int i=st.back();st.pop_back();
            if(i<=256){assert(i>0);v.push_back(Byte(i-1));continue;}
            auto x=words[i];
            for(int j=x.count-1;j>=0;j--)st.push_back(items[x.off+j]);
        }
    }
};
struct Node {
    int next[2]={-1,-1};
};
struct Segment {
    int head=-1,tail=-1;
};
struct Part {
    int position,start,before,w;
};
struct Combine {
    const Order& a;
    const Pick& p;
    Stats h;
    Order out;
    vector<Node> link;
    vector<Segment> start,end;
    Grammar& book;
    std::deque<Part> active;
    int names=0,height=0;
    Segment left,right;
    Combine(const Order& source,const Pick& selection,Grammar& lib):
        a(source),p(selection),h(p.h),start(a.e.size()),end(a.e.size()),book(lib){}
    int create(){
        int j=link.size();link.emplace_back();out.e.push_back({-1,-1,0,-1});
        return j;
    }
    void append(Segment& s,int j,int side){
        if(s.head<0)s.head=j;
        else link[s.tail].next[side]=j;
        s.tail=j;
    }
    void push(int j,int w,bool back){
        if(!w)return;
        int k=create();++h.opened;
        // Each new source range is created in its own F order.
        append(start[j],k,0);
        Part t{k,names,height,w};
        if(back)active.push_back(t);
        else active.push_front(t);
        h.peak=std::max(h.peak,int(active.size()));
    }
    void close(int k,bool back){
        while(k){
            Part& t=back?active.back():active.front();
            int w=std::min(t.w,k);
            int j=t.position;
            if(t.w>w){
                // Split an open placeholder, retaining the unclosed part.
                int y=create();
                link[y].next[0]=link[j].next[0];link[j].next[0]=y;
                if(back)j=y;else t.position=y;
                ++h.split;
            }
            int id=book.add(t.start,names,height-t.before);
            int len=book.len(id);h.area+=len*w;h.vol+=len;
            h.maxlen=std::max(h.maxlen,len);
            out.e[j]={-1,-1,w,id};
            if(back){
                link[j].next[1]=right.head;
                right.head=j;if(right.tail<0)right.tail=j;
            }else append(left,j,1);
            k-=w;t.w-=w;++h.parts;
            if(!t.w){
                if(back)active.pop_back();else active.pop_front();
            }
        }
    }
    // Works in local widths. Consecutive letters use the same
    // coordinate on their shared interval.
    void path(int root){
        assert(active.empty());++h.paths;
        names=book.items.size();height=0;
        for(int i=root;i>=0;i=p.next[i]){
            auto x=a.e[i];
            int j=p.prev[i];
            if(j<0)push(i,x.w,true);
            else{
                auto y=a.e[j];
                push(i,std::max(0,y.l-x.f),false);
                push(i,std::max(0,x.f+x.w-y.l-y.w),true);
            }
            book.items.push_back(x.word);height+=book.len(x.word);++names;
            assert(height>0);
            left={};right={};
            int k=p.next[i];
            if(k<0)close(x.w,false);
            else{
                auto y=a.e[k];
                close(std::max(0,y.f-x.l),false);
                close(std::max(0,x.l+x.w-y.f-y.w),true);
            }
            end[i]=left;
            if(right.head>=0){
                if(left.head<0)end[i]=right;
                else{link[left.tail].next[1]=right.head;end[i].tail=right.tail;}
            }
        }
        assert(active.empty());
    }
    void run(){
        for(int i:a.L)if(p.prev[i]<0)path(i);
        int r=out.e.size();h.cap=int(a.e.size())+h.both-h.exact;
        assert(r<=h.cap&&r==h.split+h.opened&&r==h.parts);
        out.n=a.n-h.mass;
        int n=0;
        for(int b:a.F)
            for(int j=start[b].head;j>=0;j=link[j].next[0]){
                auto& x=out.e[j];assert(x.f<0);
                out.F.push_back(j);x.f=n;n+=x.w;
            }
        assert(n==out.n&&int(out.F.size())==r);
        n=0;
        for(int b:a.L){
            if(a.e[b].l==a.p){out.p=n;assert(a.e[b].w==1);}
            for(int j=end[b].head;j>=0;j=link[j].next[1]){
                auto& x=out.e[j];assert(x.l<0);
                out.L.push_back(j);x.l=n;n+=x.w;
            }
        }
        assert(out.p>=0&&out.p<n&&n==out.n&&int(out.L.size())==r);
        assert(h.area>=a.n);
    }
};
}

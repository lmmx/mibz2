#pragma once
#include "forest.hpp"
namespace towers {
struct Ends {
    struct Run {
        int k,x,w,r,id; // original lane [x,x+w), opposite gap address at x, word
        int a,b;        // live interval in those same lane coordinates
    };
    struct Offer {Run v;int prev,side;};
    struct Boundary {int id[2]{-1,-1};};
    vector<Offer> history;
    vector<Boundary> end[2];
    vector<int> head[2],root[2],flip;
    int high=0,n=0,m=0,area=0,retired=0,leaves=0;
    bool good=false;
    Spine s;
    vector<std::pair<int,int>> order;
    struct Bill {
        int buy[2]{},starts=0,waits=0,follow=0;
        int dead=0,rootHit=0,nonroot=0,over=0;
        int left=0,right=0,interior=0;
        int peak=0,active=0,splits=0,joins=0,gated=0,tests=0,look=0;
        int steps()const{return buy[0]+buy[1];}
    } b;
    int pair(int u,int v){
        if(!u||!v)return u+v;
        int id=s.rules.size();
        s.rules.push_back({u,v,s.rules[u].len+s.rules[v].len});
        return id;
    }
    void finish(int i,int j,int w,int u,int v){
        assert(0<=i&&0<=j&&w>0&&i+w<=m&&j+w<=m);
        b.joins+=u&&v;
        int id=pair(u,v);
        leaves+=w;retired+=w*s.rules[id].len;
        order.push_back({j,int(s.nodes.size())});
        s.nodes.push_back({w,id,{-1,i},{-1,-1}});
    }
    void offer(int d,Run t,int side){
        assert(t.x<=t.a&&t.a<t.b&&t.b<=t.x+t.w&&t.w<=high);
        int i=history.size();
        history.push_back({t,head[d][t.w],side});head[d][t.w]=i;
        ++b.active;b.peak=std::max(b.peak,b.active);
        if(side<0){++b.starts;return;}
        ++b.waits;
        int& u=end[d][t.k].id[side];assert(u<0);u=i;
        if(side==0)++b.left;else ++b.right;
    }
    void seed(int d,const Partition& g,const Partition& opposite) {
        // One root index per raw gap on the opposite side, adjusted
        // by the ordinal of the intersecting wire in this side's order.
        root[1-d].assign(opposite.part.size(),-1);
        for(size_t k=0;k<opposite.part.size();++k){
            auto p=opposite.part[k];if(p.wire>=0)continue;
            int x=p.left;bool init=false;
            for(int i=g.find(x);x<p.right;i++){
                auto t=g.part[i];
                int h=std::min(p.right,t.right);
                if(t.wire<0){
                    if(!d)finish(x+p.shift,x+t.shift,h-x,0,0);
                }else{
                    int ord=d?t.wire:flip[t.wire];
                    if(!init){root[1-d][k]=int(history.size())-ord;init=true;}
                    assert(root[1-d][k]+ord==int(history.size()));
                    offer(d,{t.wire,x-t.left,h-x,x+p.shift,0,x-t.left,h-t.left},-1);
                }
                x=h;
            }
        }
    }
    // t already bought its wire. The pending opposite u has not.
    void close(int d,const Run& t,int word,int key,int lo,int hi){
        auto& z=history.at(key);auto& u=z.v;
        assert(u.k==t.k&&u.w<=t.w&&u.a<=lo&&u.b>=hi&&lo<hi);
        int i=t.r+lo-t.x,j=u.r+lo-u.x;
        if(!d)finish(i,j,hi-lo,word,u.id);
        else finish(j,i,hi-lo,u.id,word);
        if(lo==u.a)u.a=hi;
        else{assert(hi==u.b);u.b=lo;}
        if(u.a==u.b){
            --b.active;
            if(z.side>=0)end[d^1][t.k].id[z.side]=-1;
        }else ++b.over;
    }
    void advance(const Atlas& g,int d,const Partition& map,Run t){
        for(;;){
            ++b.buy[d];
            auto e=g.thick[t.k];
            int orig=d?e.f:e.l;
            int word=d?pair(e.a+1,t.id):pair(t.id,e.a+1);
            area+=t.b-t.a;
            // Only an endpoint within one scheduled width can matter.
            bool possible=t.a<t.w||t.b>e.w-t.w;
            if(possible){
                ++b.gated;
                for(int side:{0,1}){
                    if(t.a==t.b)break;
                    if(side?(t.b<=e.w-t.w):(t.a>=t.w))continue;
                    ++b.tests;
                    int key=end[1-d][t.k].id[side];if(key<0)continue;
                    auto u=history[key].v;
                    assert(u.w<=t.w);
                    int lo=std::max(t.a,u.a),hi=std::min(t.b,u.b);
                    if(lo>=hi)continue;
                    ++b.nonroot;
                    close(d,t,word,key,lo,hi);
                    if(!side){assert(lo==t.a);t.a=hi;}
                    else{assert(hi==t.b);t.b=lo;}
                }
            }else ++b.interior;
            if(t.a==t.b)break;
            int x=orig+t.a;
            bool carry=false;
            int start=map.find(x);++b.look;
            for(int i=start;x<orig+t.b;i++){
                auto h=map.part[i];
                int y=std::min(orig+t.b,h.right);
                assert(h.left<=x&&x<y);
                b.splits+=i>start;
                if(h.wire<0){
                    // Any live part here has to meet its original root.
                    int key=root[d][i]+(d?flip[t.k]:t.k);
                    assert(history.at(key).side<0);
                    close(d,t,word,key,x-orig,y-orig);++b.rootHit;
                }else{
                    int l=std::max(orig+t.x,h.left),r=std::min(orig+t.x+t.w,h.right);
                    Run q{h.wire,l-h.left,r-l,t.r+l-orig-t.x,word,x-h.left,y-h.left};
                    if(q.w==t.w){
                        assert(i==start&&y==orig+t.b);++b.follow;
                        t=q;carry=true;break;
                    }
                    assert(q.w<t.w&&(l==h.left||r==h.right));
                    offer(d,q,l==h.left?0:1);
                }
                x=y;
            }
            if(!carry)break;
        }
    }
    explicit Ends(const Atlas&g,int favorite=0):n(g.n),m(g.ports){
        s.rules.resize(257,{0,0,1});s.rules[0].len=0;
        for(auto e:g.thick)high=std::max(high,e.w);
        flip.resize(g.thick.size());
        for(int i=0;i<int(flip.size());i++)flip[g.order[i]]=i;
        Partition p[2]={Partition(g,0),Partition(g,1)};
        for(int d:{0,1}){
            end[d].resize(g.thick.size());
            head[d].assign(high+1,-1);
            seed(d,p[d],p[d^1]);
        }
        for(;high>0;high--)for(int d:{favorite,favorite^1}){
            for(int i=head[d][high];i>=0;i=history[i].prev){
                auto w=history[i];auto z=w.v;
                if(z.a==z.b){++b.dead;continue;}
                --b.active;
                if(w.side>=0){
                    auto& k=end[d][z.k].id[w.side];assert(k==i);k=-1;
                }
                advance(g,d,p[d],z);
            }
        }
        assert(!b.active&&area==retired&&area<=n-m&&leaves==m);
        std::sort(order.begin(),order.end());
        int y=0,prev=-1;
        for(auto [v,j]:order){
            assert(y==v);
            if(prev<0)s.head=j;else s.nodes[prev].next[0]=j;
            prev=j;y+=s.nodes[j].w;
        }
        assert(y==leaves&&s.head>=0);
        s.steps=b.steps();
        good=area==n-m;
    }
    void check(const Chart& oracle)const{
        assert(good==oracle.good);
        if(!good)return;
        assert(order.size()==oracle.b.size());
        int j=0;
        vector<int> st;
        for(int v=s.head;v>=0;v=s.nodes[v].next[0]){
            auto q=oracle.b[j++];
            auto a=s.nodes[v];
            assert(a.w==q.w&&a.prev[1]==q.x&&s.rules[a.id].len==q.n);
            if(a.id)st.push_back(a.id);
            int off=q.s;
            while(!st.empty()){
                int k=st.back();st.pop_back();
                if(k<=256)assert(oracle.bytes[off++]==k-1);
                else{auto h=s.rules[k];st.push_back(h.l);st.push_back(h.r);}
            }
            assert(off==q.s+q.n);
        }
    }
};
}

#pragma once
#include "masks.hpp"
namespace marginal {
using namespace anonq;
struct Checked {int off,a,b;};
struct Summary {
    int len=0,first=-1,last=-1,lead=0,tail=0,after=-1;
    vector<Checked> tests;
    static Summary letter(int a){return {1,a,a,1,1,-1,{}};}
    Summary join(const Summary& u)const{
        if(!len)return u;
        if(!u.len)return *this;
        Summary r{len+u.len,first,u.last,lead,u.tail,after,{}};
        if(lead==len) {
            if(first==u.first){r.lead+=u.lead;r.after=u.after;}
            else r.after=u.first;
        }
        if(u.tail==u.len&&last==u.last)r.tail+=tail;
        // Include a test exactly at the first concatenation covering
        // its entire five-letter window, never at a shorter seam.
        r.tests=tests;
        for(int s=std::min(tail,4);s>0;s--) {
            int k=4-s;
            if(u.len<=k)continue;
            if(k&&(last!=u.first||u.lead<k))continue;
            int b=u.lead==k?u.after:u.first;
            assert(b>=0);r.tests.push_back({len-s,last,b});
        }
        for(auto h:u.tests){h.off+=len;r.tests.push_back(h);}
        return r;
    }
};
struct Segment {int l,h,before;};
struct Pool {
    vector<Segment> x;
    int mass=0;
    void insert(int l,int w){
        if(!x.empty()&&x.back().h==l)x.back().h+=w;
        else x.push_back({l,l+w,mass});
        mass+=w;
    }
    int rank(int v,long long& probes)const{
        int i=0,j=x.size();
        while(i<j){
            ++probes;int m=(i+j)>>1;
            if(x[m].h<=v)i=m+1;else j=m;
        }
        return i==int(x.size())?mass:x[i].before+std::max(0,v-x[i].l);
    }
};
struct Band {int x,q,w,len,tail;};
struct Alphabet {
    vector<Band> band;
    Cuts direct[4]{};
    int earlier[4]{};
    Pool mono[4];
};
struct Pos {
    int x,o;
    bool operator<(Pos b)const{return x<b.x||(x==b.x&&o<b.o);}
    bool operator==(Pos b)const{return x==b.x&&o==b.o;}
};
struct Event {
    Pos p;
    int a,b;
    bool clip=false,end=false;
    int next=-1,prev=-1,dist=0;
};
struct Meter {
    long long bands=0,uniform=0,rules=0,lookups=0,heads=0,masks=0,pools=0,searched=0;
    int inner=0,cross[4]{},reverse=0,selectors=0,marked=0,clipped=0,links=0,zeros=0,spill=0;
};
struct Observer {
    const Layout& l;
    const Spine& s;
    Meter b;
    Cuts init{};
    vector<Alphabet> group;
    vector<Event> hits,edits;
    int length;
    bool bad=false,error=false;
    explicit Observer(const Layout& x,const Spine& rules):l(x),s(rules),group(256),length(x.n){}
    // Number of thin a targets strictly below physical retained rank v.
    // No position select. A fragment is one contiguous Huffman-tape chunk.
    int rank(int a,int v) {
        if(!v)return 0;
        if(v==l.m)return l.at[a+1]-l.at[a];
        ++b.lookups;
        const auto& z=l.queue[a];
        int i=0,j=z.size();
        while(i<j){
            ++b.heads;int t=(i+j)>>1;
            if(z[t].base<v)i=t+1;else j=t;
        }
        if(!i)return 0;
        auto& f=z[i-1];
        int q=v-f.base;
        i=0;j=f.data.size();
        while(i<j){
            ++b.masks;int t=(i+j)>>1;
            if(64*f.data[t].tile<q)i=t+1;else j=t;
        }
        if(!i)return f.prior;
        auto u=f.data[i-1];
        return f.prior+u.prior+count(u.bits&low(std::min(64,q-64*u.tile)));
    }
    bool prepare(){
        vector<Summary> info(s.rules.size());
        for(int a=0;a<256;a++)info[a+1]=Summary::letter(a);
        for(int k=257;k<int(s.rules.size());k++){
            auto r=s.rules[k];
            info[k]=info[r.l].join(info[r.r]);++b.rules;
            if(info[k].len!=r.len)return false;
        }
        int v=s.head,k=0,area=0;
        for(int a=0;a<256;a++){
            int q=0;
            auto& g=group[a];
            while(q<l.at[a+1]-l.at[a]){
                if(v<0)return false;
                auto t=s.nodes[v];
                int w=std::min(t.w-k,l.at[a+1]-l.at[a]-q);
                int x=t.prev[1]+k;
                auto u=info[t.id].join(Summary::letter(a));
                if(w<=0||u.len>(l.n-area)/w)return false;
                area+=w*u.len;
                g.band.push_back({x,q,w,u.len,u.tail});++b.bands;
                for(auto h:u.tests)for(int i=0;i<w;i++) {
                    hits.push_back({{x+i,h.off},h.a,h.b});++b.inner;
                }
                int c=u.first;
                ++b.uniform;
                if(u.len<=3&&u.len==u.lead)g.mono[u.len].insert(q,w);
                else --b.uniform;
                auto& f=group[c];
                init[c+1]+=w;
                for(int j=1;j<=3;j++){
                    if(u.lead<j){
                        if(u.lead<u.len&&u.after<c)f.earlier[j]+=w;
                    }else if(u.len>j){
                        int letter=u.lead==j?u.after:c;
                        f.direct[j][letter+1]+=w;
                    }
                }
                q+=w;k+=w;
                if(k==t.w){k=0;v=t.next[0];}
            }
        }
        if(v>=0||area!=l.n)return false;
        std::partial_sum(init.begin(),init.end(),init.begin());
        for(auto& g:group)for(auto& vec:g.direct)std::partial_sum(vec.begin(),vec.end(),vec.begin());
        return init.back()==l.m;
    }
    // Threshold for rows beginning before a^k c in the retained sort.
    // Project through the two marginals. No source-to-destination table.
    int cut(int a,int k,int c) {
        int z[4];
        z[0]=init[c];
        const auto& g=group[a];
        for(int t=1;t<=k;t++){
            int x=init[a]+g.earlier[t]+g.direct[t][c];
            for(int d=1;d<=t;d++)if(g.mono[d].mass)
                x+=g.mono[d].rank(rank(a,z[t-d]),b.pools);
            z[t]=x;
        }
        return z[k];
    }
    int boundary(int a,int k,int c){return rank(a,cut(a,k,c));}
    int colour(int a,int k,int q) {
        int i=0,j=256;
        while(i<j) {
            int m=(i+j)>>1;
            if(boundary(a,k,m)<=q)i=m+1;else j=m;
        }
        return i-1;
    }
    void seams(){
        for(int a=0;a<256;a++){
            auto& g=group[a];
            if(g.band.empty())continue;
            for(int k=0;k<4;k++){
                int t=4-k;
                int lq=k?boundary(a,k-1,a):0;
                int hq=k?boundary(a,k-1,a+1):l.at[a+1]-l.at[a];
                if(lq>=hq)continue;
                auto it=std::lower_bound(g.band.begin(),g.band.end(),lq,[](auto& v,int x){return v.q+v.w<=x;});
                for(;it!=g.band.end()&&it->q<hq;++it){
                    ++b.searched;
                    if(it->tail<t)continue;
                    for(int j=std::max(lq,it->q);j<std::min(hq,it->q+it->w);j++){
                        int c=colour(a,k,j);
                        assert(c>=0&&c<256);
                        hits.push_back({{it->x+j-it->q,it->len-t},a,c});++b.cross[t-1];
                    }
                }
            }
        }
    }
    // Used ONLY for the primary and the sparse possible followers of
    // another quartet. Predecessors are not needed for count values.
    Pos previous(Pos p) {
        if(p.o)return {p.x,p.o-1};
        ++b.reverse;
        for(int a=0;a<256;a++)if(!l.queue[a].empty()){
            ++b.selectors;
            int q=rank(a,p.x);
            if(rank(a,p.x+1)==q)continue;
            auto& v=group[a].band;
            auto r=std::lower_bound(v.begin(),v.end(),q,[](auto u,int x){return u.q+u.w<=x;});
            assert(r!=v.end()&&r->q<=q);
            return {r->x+q-r->q,r->len-1};
        }
        throw std::logic_error("missing incoming occurrence");
    }
    Event* at(Pos p){
        auto i=std::lower_bound(hits.begin(),hits.end(),p,[](auto& h,Pos y){return h.p<y;});
        return i!=hits.end()&&i->p==p?&*i:nullptr;
    }
    bool conflicts(){
        std::sort(hits.begin(),hits.end(),[](auto& a,auto& b){return a.p<b.p;});
        if(hits.empty())return true;
        Pos root{l.root,0},p=root;
        for(int k=1;k<=4;k++){
            p=previous(p);
            if(auto* u=at(p)){
                if(k<4)u->clip=true;
                else u->end=true;
            }
        }
        bool have[256]={};
        for(auto& u:hits){
            b.clipped+=u.clip;
            if(!u.clip&&!u.end)have[u.b]=true;
        }
        for(int i=0;i<int(hits.size());i++){
            auto& u=hits[i];
            if(u.clip||!have[u.a])continue;
            p=u.p;
            for(int k=1;k<=4&&!(p==root);k++){
                p=previous(p);auto* v=at(p);
                if(!v||v->clip)continue;
                if(v->next>=0||v->end)return false;
                u.prev=v-hits.data();
                v->next=i;v->dist=k;
                ++b.links;break;
            }
        }
        int seen=0;
        for(int i=0;i<int(hits.size());i++){
            if(hits[i].clip||hits[i].prev>=0)continue;
            int delay=0;
            for(int j=i;j>=0;){
                auto& h=hits[j];++seen;
                if(!delay){
                    if(h.end)error=true;
                    else {
                        edits.push_back(h);length+=h.b-1;
                        b.zeros+=h.b==0;
                    }
                    delay=5;
                }
                delay=std::max(0,delay-h.dist);
                j=h.next;
            }
        }
        std::sort(edits.begin(),edits.end(),[](auto a,auto b){return a.p<b.p;});
        return seen+b.clipped==int(hits.size());
    }
    bool discover(){
        if(!prepare())return false;
        if(l.n>=4)seams();
        return conflicts()&&!error;
    }
};
struct Output {
    Bytes data;
    vector<std::pair<int,int>> later;
    long long probes=0;
    int cross=0,codes=0;
    // Neither the address of a count nor a full link table is used.
    // The mask graph is formed after discovery and takes ownership of
    // the already paid heavy grammar. Check coverage before publishing.
    bool emit(const Network& z,const vector<Event>& e,int length){
        if(!z.valid)return false;
        auto& l=z.l;
        vector<U> touched(z.one.from.size());
        for(auto& h:e){
            int i=z.locate(h.p.x);
            touched[i]|=U(1)<<(h.p.x-l.origin[i]);
        }
        data.reserve(length);
        int i=z.locate(l.root),x=l.root-l.origin[i],root=i,r=x;
        int size=0;
        vector<int> stack;
        for(int step=0;step<l.m;step++){
            if(step&&i==root&&x==r)return false;
            auto& v=z.one.find(i,x,probes);
            int val=v.label[0],id=val>>8;
            if(id)stack.push_back(id);
            ++codes;
            int j=e.size(),row=l.origin[i]+x;
            if((touched[i]>>x)&1)
                j=std::lower_bound(e.begin(),e.end(),row,[](auto& a,int b){return a.p.x<b;})-e.begin();
            int off=0,events=later.size();
            auto put=[&](int a){
                if(j<int(e.size())&&e[j].p==Pos{row,off}) {
                    auto& u=e[j++];
                    assert(u.a==a);
                    later.emplace_back(int(data.size())+u.b+3,a);
                    data.insert(data.end(),u.b,Byte(a));
                }else data.push_back(a);
                ++off;
            };
            while(!stack.empty()){
                int k=stack.back();stack.pop_back();
                if(k<=256)put(k-1);
                else {auto g=z.s.rules[k];stack.push_back(g.r);stack.push_back(g.l);}
            }
            put(val&255);size+=off;
            for(int j=events;j<int(later.size());j++)cross+=later[j].first>=int(data.size());
            x=lane(v.m,x);i=v.target;
        }
        if(i!=root||x!=r||size!=l.n||int(data.size())!=length||later.size()!=e.size())return false;
        for(auto p:later){
            if(p.first>=length)return false;
            data[p.first]=p.second;
        }
        return true;
    }
};
}

// Branch from a restored Rust Open graph. Single-cycle test, trusted dumps only.
#define main weave_main_for_reference
#include "../../pair_transport/followup/weave.cpp"
#undef main
#include "../../../open_walk_skip/gap_contract.hpp"
#include <cstdint>
#include <cstring>
#ifdef PROFILE
#include <valgrind/callgrind.h>
#define END(x) CALLGRIND_DUMP_STATS_AT(x)
#else
#define END(x) ((void)0)
#endif
using Byte=unsigned char;
using Bits=vector<Byte>;
using Slot=array<Byte,16>;
struct Words {
    vector<Slot> slots;
    Bits len, pool;
    Words(int k,int n):slots(k),len(k),pool(n+16){}
    void store(int i,int a,int b) {
        int w=b-a;
        if(w<=16) {
            len[i]=Byte(w);
            memcpy(slots[i].data(),pool.data()+a,16);
        } else {
            len[i]=255;
            memcpy(slots[i].data(),&a,4);
            memcpy(slots[i].data()+4,&b,4);
        }
    }
    int emit(int i,Byte *p) const {
        int w=len[i];
        if(w!=255) { memcpy(p,slots[i].data(),16); return w; }
        int a,b;
        memcpy(&a,slots[i].data(),4);
        memcpy(&b,slots[i].data()+4,4);
        memcpy(p,pool.data()+a,b-a);
        return b-a;
    }
};
int take(ifstream& f) {int x; f.read((char*)&x,4);check(bool(f));return x;}
struct Source {
    int m,mark,n=0,bits=0,mask;
    vector<uint32_t> packed;
    Words w;
    V size;
    Source(ifstream& in):m(take(in)),mark(take(in)),packed(m),w(take(in),0),size(w.len.size()){
        while((1<<bits)<m)++bits;
        mask=(1<<bits)-1;
        for(uint32_t& e:packed) {
            int to=take(in),c=take(in);
            check(0<=to && to<m && 0<=c && c<int(size.size()) && (uint32_t(c)>> (31-bits))==0);
            e=(uint32_t(c)<<bits)|to;
        }
        int pos=0;
        for(int i=0;i<(int)size.size();++i) {
            int k=take(in); size[i]=k; w.pool.resize(pos+k+16);
            in.read((char*)w.pool.data()+pos,k);check(bool(in));
            w.store(i,pos,pos+k);pos+=k;
        }
        V seen(m);
        int x=mark;
        for(int i=0;i<m;++i) {
            check(!seen.at(x)++ && size[code(x)]>0);
            n+=size[code(x)]; x=f(x);
        }
        check(x==mark);
    }
    int f(int x) const {return packed[x]&mask;}
    int code(int x) const {return packed[x]>>bits;}
    bool good(int x) const {return x+1<m && code(x)==code(x+1) && f(x)+1==f(x+1);}
};
struct Strips {
    vector<Strip> site;
    Bits good;
    Strips(const Source& g):good(g.m) {
        site.reserve(g.m);
        for(int i=0,j;i<g.m;i=j) {
            j=i+1;
            while(j<g.m && g.good(j-1)) {good[j-1]=1;++j;}
            site.push_back({i,g.f(i),j-i});
        }
    }
};
// Reproduce all-gap contraction as a separate, optional charge. This gives
// weighted paths, not the disjoint pair forest or the words for reading.
struct Paths {
    Bits inside;
    V order;
    vector<Port> in,out;
    vector<Batch> sink;
    int singles=0,completed=0;
    Paths(const Source& g,const Bits& good):inside(g.m),in(g.m),out(g.m) {
        for(int i=0;i<g.m;++i) if(good[i])inside[g.f(i)]=1;
        for(int i=0;i<16;++i) {
            int j=(g.mark+i*g.m/16)%g.m;
            inside[j]=0;
            if(j) inside[j-1]=0;
        }
        order.reserve(g.m);
        for(int i=g.m-1;i>=0;--i) if((inside[i]&=good[i]))order.push_back(i);
        for(int i=0;i<g.m;) {
            if(!good[i]) {++i;continue;}
            int y=g.f(i),b=g.size[g.code(i)],k=1;
            while(good[i+k] && inside[i+k]==inside[i] && inside[y+k]==inside[y])++k;
            if(inside[i])out[i+k-1]={y+k-1,k,1,b};
            if(inside[y])in[y+k-1]={i+k-1,k,1,b};
            if(!inside[i] && !inside[y])singles+=k;
            i+=k;
        }
        sink.resize(order.size());
    }
    void run() {
        completed=contract(inside.data(),order.data(),order.size(),in.data(),out.data(),sink.data());
    }
};
// Same constraints and priority as phases(...,"wide"). No comparison sort.
// Image starts are distinct. Merge in image order, then stable bucket by width.
struct Choice {
    struct Link {int u,v,b;};
    V h;
    int contacts=0,constraints=0;
    Choice(int m,const vector<Strip>& s) {
        V at(m);
        int longest=0;
        for(int i=0;i<int(s.size());++i) {at[s[i].image]=i;longest=max(longest,s[i].length);}
        struct E { Link link; int width; };
        vector<E> arcs;
        arcs.reserve(m/2);
        V offsets(longest+1);
        int v=0;
        for(int y=0;y<m;) {
            int u=at[y];auto a=s[u];
            int end=y+a.length;
            while(y<end) {
                int right=s[v].start+s[v].length,w=min(right,end)-y;
                if(w>=2) {
                    ++offsets[w];
                    arcs.push_back({{u,v,(a.image^a.start)&1},w});
                }
                ++contacts;y+=w;
                if(y==right)++v;
            }
        }
        constraints=int(arcs.size());
        int k=0;
        for(int i=longest;i>=2;--i){int n=offsets[i];offsets[i]=k;k+=n;}
        vector<Link> ordered(k);
        for(auto a:arcs) ordered[offsets[a.width]++]=a.link;
        Parity p(s.size());
        for(auto a:ordered)p.join(a.u,a.v,a.b);
        for(int i=0;i<int(s.size());++i)p.root(i);
        h.swap(p.d);
    }
};
struct Gates {
    Bits lower;
    V id,entry;
    int pairs=0,intact=0,interrupted=0,cut=0,root=-1,paired=0;
    Gates(const Source& g,const vector<Strip>& s,const V& phase):lower(g.m),id(g.m,-1) {
        for(int i=0;i<int(s.size());++i) {
            auto a=s[i];
            for(int j=a.start+((a.start^phase[i])&1);j+1<a.start+a.length;j+=2)lower[j]=1;
        }
        entry.reserve(g.m);
        for(int i=0;i<g.m;++i)if(lower[i]) {
            ++pairs;
            bool holds=lower[g.f(i)];
            if(holds) ++intact;
            else ++interrupted;
            if(holds && i!=g.mark && i+1!=g.mark)continue;
            cut+=holds;
            for(int x:{i,i+1}) {id[x]=entry.size();entry.push_back(x);}
        }
        paired=int(entry.size());
        if(id[g.mark]<0){id[g.mark]=paired;entry.push_back(g.mark);}
        root=id[g.mark];
    }
};
// One dense word per first-return side. Fold each singleton and pair
// interior into its preceding departure until the next gate.
struct Dense {
    Words w;
    V next;
    Dense(const Source& g,const Gates& a):w(a.entry.size(),g.n),next(a.entry.size()) {
        int pos=0;
        for(int j=0;j<(int)next.size();++j) {
            int x=a.entry[j],lo=pos;
            do {
                pos+=g.w.emit(g.code(x),w.pool.data()+pos);
                x=g.f(x);
            } while(a.id[x]<0);
            next[j]=a.id[x];
            w.store(j,lo,pos);
        }
        check(pos==g.n);
    }
};
struct Group {
    vector<Record> rec;
    Group(const V& next,const Gates& a):rec((next.size()+1)/2) {
        // The same greedy matching and root-first two-colouring as select_rows.
        // The gates have retained rank order. The mark singleton, if any, is last.
        int k=int(next.size());
        V mate(k,-1),stack;
        Bits colour(k,2);
        for(int i=0;i<a.paired;++i) {
            int j=next[i];
            if(i!=j && j<a.paired && mate[i]<0 && mate[j]<0) {mate[j]=i;mate[i]=j;}
        }
        for(int seed=-1;seed<k;++seed) {
            int u=seed<0?a.root:seed;
            if(colour[u]!=2)continue;
            colour[u]=1;stack.push_back(u);
            while(!stack.empty()) {
                int x=stack.back();stack.pop_back();
                for(int y:{x<a.paired?(x^1):-1,mate[x]}) if(y>=0 && colour[y]==2) {
                    colour[y]=1-colour[x];stack.push_back(y);
                }
            }
        }
        for(int i=0;i<k;++i)if(colour[i]) {
            Record& r=rec[i/2]; int x=i;
            do {check(r.n<4);r.parts[r.n++]=x;x=next[x];} while(!colour[x]);
            r.next=x/2;
        }
    }
    void read(int first,const Words& w,Bits& dest,int n) const {
        int j=first,pos=0;
        do {
            const Record& r=rec[j];
            for(int k=0;k<r.n;++k) pos+=w.emit(r.parts[k],dest.data()+pos);
            j=r.next;
        } while(j!=first);
        check(pos==n);
    }
};
int main(int argc,char** argv) {
    check(argc==5);
    ifstream f(argv[1],ios::binary);
    Source g(f);
    int index=stoi(argv[2]),m=g.m;
    bool full=stoi(argv[3])!=0;
    Bits output(g.n+16);
#ifdef PROFILE
    CALLGRIND_ZERO_STATS;
#endif
    Strips st(g);
    END("strips");
    Paths* aux=full?new Paths(g,st.good):nullptr;
    END("ports");
    if(full)aux->run();
    END("contract");
    Choice b(m,st.site);
    END("phases");
    Gates a(g,st.site,b.h);
    END("gates");
    Dense d(g,a);
    END("materialize");
    Group p(d.next,a);
    END("group");
    p.read(a.root/2,d.w,output,g.n);
    END("walk");
    // Independent reference policy, grouping and catalogue cross-checks.
    ofstream out(argv[4],ios::binary);
    out.write((char*)output.data(),g.n);check(bool(out));
    V at(m),pos(m);
    int wide=0,unused=0,thick=0;
    for(int i=0;i<(int)st.site.size();++i) {
        auto z=st.site[i];thick+=z.length>=2;at[z.image]=i;
        for(int j=0;j<z.length;++j)pos[z.start+j]=i;
    }
    vector<Arc> arcs;
    for(int y=0;y<m;) {
        int u=at[y];auto t=st.site[u];
        int end=y+t.length;
        while(y<end) {
            int v=pos[y];auto z=st.site[v];
            int w=min(end,z.start+z.length)-y;
            arcs.push_back({u,v,y+t.start-t.image,y,w});y+=w;
        }
    }
    check(phases(st.site,arcs,"wide",unused,wide)==b.h);
    check(wide==b.constraints && b.contacts==int(arcs.size()));
    vector<Step> ref(d.next.size());
    for(int i=0;i<(int)ref.size();++i)ref[i].next=d.next[i];
    auto pick=select_rows(ref,a.paired,a.root);
    V seen(ref.size());
    int hist[5]={};
    for(auto r:p.rec) {
        int u=r.parts[0];check(pick[u] && r.n>0 && r.n<=4);++hist[r.n];
        for(int k=0;k<r.n;++k) {
            check(u==r.parts[k] && pick[u]==(k==0) && !seen[u]++);u=d.next[u];
        }
        check(pick[u] && r.next==u/2);
    }
    check(count(seen.begin(),seen.end(),1)==int(seen.size()));
    int good=0,paths=0,mixed=0,all=0,none=0,singles=0,internal=0,valid=0;
    if(aux) {
        V land(m,-1),length(m),span(m);
        for(int j=0;j<aux->completed;++j) {
            auto z=aux->sink[j];
            for(int k=0;k<z.width;++k) {
                int id=z.x-k;check(land.at(id)<0);
                land[id]=z.y-k;length[id]=z.steps;span[id]=z.bytes;
            }
        }
        for(int i=0;i<m;++i)if(st.good[i] && !aux->inside[i]) {
            int x=i,steps=0,n=0,both=0;
            do {
                check(g.good(x));++good;++steps;
                n+=g.size[g.code(x)];
                both+=a.lower[x] && a.lower[g.f(x)] && a.id[x]<0;
                x=g.f(x);
            }while(aux->inside[x]);
            valid+=both;
            if(steps==1) {++singles;check(land[i]<0);continue;}
            check(land[i]==x && length[i]==steps && span[i]==n);
            ++paths;
            if(!both)++none;else if(both==steps)++all;else ++mixed;
        }
        internal=aux->order.size();
        check(singles==aux->singles && good==m-int(st.site.size()) && valid==a.intact-a.cut);
    }
    int longs=count(d.w.len.begin(),d.w.len.end(),255);
    int reads=p.rec.size()-1+2*d.next.size()+longs;
    cout<<index<<','<<full<<','<<m<<','<<g.n<<','<<st.site.size()<<','<<thick<<','<<m-st.site.size()
        <<','<<b.contacts<<','<<wide<<','<<a.pairs<<','<<a.intact<<','<<a.interrupted
        <<','<<a.cut<<','<<(a.root==a.paired)<<','<<p.rec.size()<<','<<d.next.size()<<','<<longs
        <<','<<reads<<','<<internal<<','<<singles<<','<<paths<<','<<all<<','<<mixed<<','<<none;
    for(int k=1;k<=4;++k)cout<<','<<hist[k];
    cout<<'\n';
    delete aux;
}

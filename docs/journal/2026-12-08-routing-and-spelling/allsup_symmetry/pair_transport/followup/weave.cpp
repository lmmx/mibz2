// Labelled first returns at one row per interrupted pair.
// C++17. Uses only RLE strips, a primary row and the total length for decoding.
// The standalone test oracle at the end uses a dense table for comparison.
#include <algorithm>
#include <array>
#include <map>
#include <fstream>
#include <iostream>
#include <iterator>
#include <numeric>
#include <stdexcept>
#include <string>
#include <vector>
using namespace std;
using V = vector<int>;
void check_at(bool ok,int line) { if (!ok) throw runtime_error("invariant failed at line "+to_string(line)); }
#define check(ok) check_at((ok),__LINE__)

struct Strip { int start, image, length; };
struct Arc { int u,v,x,y,w; };
struct Parity {
    V par,h,d;
    Parity(int n):par(n),h(n),d(n){ iota(par.begin(),par.end(),0); }
    int root(int i) {
        if(par[i]==i) return i;
        int j=par[i]; par[i]=root(j); d[i]^=d[j]; return par[i];
    }
    bool join(int i,int j,int b) {
        int a=root(i),c=root(j);
        if(a==c) return false;
        if(h[a]<h[c]) swap(a,c);
        par[c]=a; d[c]=b^d[i]^d[j];
        if(h[a]==h[c]) ++h[a];
        return true;
    }
};
// Phases are absolute coordinates modulo 2. No forced removal of the mark's arc.
V phases(const vector<Strip>& s,vector<Arc> e,string policy,int& chords,int& active) {
    V h(s.size());
    if(policy=="zero") return h;
    if(policy=="left") {
        for(size_t i=0;i<s.size();++i) h[i]=s[i].start&1;
        return h;
    }
    if(policy=="wide") e.erase(remove_if(e.begin(),e.end(),[](auto a){return a.w<2;}),e.end());
    if(policy=="forest" || policy=="wide")
        stable_sort(e.begin(),e.end(),[](auto a,auto b){return a.w>b.w;});
    Parity d(int(s.size()));
    for(auto a:e) if(policy=="forest" || a.w>=2)
    {
        ++active;
        if(!d.join(a.u,a.v,(a.x^a.y)&1)) chords+=a.w;
    }
    for(int i=0;i<(int)s.size();++i) {d.root(i);h[i]=d.d[i];}
    return h;
}
// Edge i joins rows i and i+1. On each overlay, internal edges form a
// period-two bit pattern. At the right seam an ending strip loses its edge.
struct Totals {int bad=0,edits=0,paths=0;};
Totals scan(const vector<Strip>& s,const vector<Arc>& es,const V& h) {
    Totals ans;
    int len=0;
    auto finish=[&]() {
        if(len) {
            int v=len+1;
            ans.bad+=v; ans.edits+=v/2+1; ++ans.paths; len=0;
        }
    };
    for(auto a:es) {
        if(((a.x^h[a.u]^a.y^h[a.v])&1)!=0) len+=a.w-1;
        else if(a.w>1) finish();
        bool l=a.x+a.w<s[a.u].start+s[a.u].length && ((a.x+a.w-1)&1)==h[a.u];
        bool r=a.y+a.w<s[a.v].start+s[a.v].length && ((a.y+a.w-1)&1)==h[a.v];
        if(l!=r) ++len;
        else finish();
    }
    finish();
    return ans;
}
struct Meter { long internal=0, ports=0, steps=0, joins=0, reports=0; };
struct Band {int x,y,w,word;};
struct Piece {int other,w,word;};
struct Arena {
    vector<pair<int,int>> children;
    int join(int x,int y) {
        if(x==0 || y==0) return x+y;
        children.push_back({x,y});
        return 256+int(children.size());
    }
    string read(int root) const {
        V stack{root};
        string word;
        while(!stack.empty()) {
            int i=stack.back();stack.pop_back();
            if(i>256) {
                auto [l,r]=children[i-257];stack.push_back(r);stack.push_back(l);
            } else if(i) word+=char(i-1);
        }
        return word;
    }
};
struct Partial {
    // Real coordinates in [0,N). Port coordinates start at N.
    int N=0;
    vector<Band> edges,done;
    Arena arena;
    map<int,Piece> from,to;
    void add(int x,int y,int w,int word) {
        if(!w) return;
        if(x>=N && y>=N) {done.push_back({x-N,y-N,w,word});return;}
        if(x<N) check(from.emplace(x+w,Piece{y+w,w,word}).second);
        if(y<N) check(to.emplace(y+w,Piece{x+w,w,word}).second);
    }
    void pop(int x,int y,int w,int word,int take) {
        if(x<=N) check(from.erase(x)==1);
        if(y<=N) check(to.erase(y)==1);
        add(x-w,y-w,w-take,word);
    }
    void eliminate(Meter& m) {
        sort(edges.begin(),edges.end(),[](auto a,auto b){return a.x<b.x;});
        vector<Band> merged;
        for(auto z:edges) {
            if(!merged.empty()) {
                auto& b=merged.back();
                if(b.word==z.word && b.x+b.w==z.x && b.y+b.w==z.y) {b.w+=z.w;continue;}
            }
            merged.push_back(z);
        }
        m.internal+=merged.size();
        int i=0;
        for(auto b:merged) {
            if(i<b.x) {add(i,N+i,b.x-i,0);++m.ports;}
            add(b.x,b.y,b.w,b.word);i=b.x+b.w;
        }
        if(i<N) {add(i,N+i,N-i,0);++m.ports;}
        sort(merged.begin(),merged.end(),[](auto a,auto b){return a.y<b.y;});
        i=0;
        for(auto b:merged) {
            if(i<b.y) {add(N+i,i,b.y-i,0);++m.ports;}
            i=b.y+b.w;
        }
        if(i<N) {add(N+i,i,N-i,0);++m.ports;}
        for(int z=N;z;) {
            auto [x,a,l]=to.at(z);
            auto [y,b,r]=from.at(z);
            ++m.steps;
            if(x==z) { // an isolated closed component outside all ports
                check(y==z && a==b);
                pop(z,z,a,l,a); z-=a; continue;
            }
            int k=min(a,b);
            pop(x,z,a,l,k);pop(z,y,b,r,k);
            add(x-k,y-k,k,arena.join(l,r));
            z-=k;
        }
        check(from.empty() && to.empty());
        m.reports+=done.size();m.joins+=arena.children.size();
    }
};

struct Run { int len; unsigned char byte; };
vector<Run> encode_runs(const string& l) {
    vector<Run> runs;
    for(unsigned char c:l) {
        if(runs.empty() || runs.back().byte!=c) runs.push_back({1,c});
        else ++runs.back().len;
    }
    return runs;
}
struct Stats {
    int depth=0,n=0,runs=0,open=0,sites=0,passes=0,arcs=0,active=0;
    int affected=0,paths=0,old=0,rank=0,rank2=0,singles=0,compiled=0;
    int probes=0,literal_bytes=0,exit_rows=0,pair_steps=0,joins=0,reports=0;
    int h[5]={},nodes=0,visits=0,period=0;
    int jobs=0,rounds=0,static_rounds=0,longest=0,ideal=0;
    int routed_pairs=0,components=0,res_changes=0,res_rank=0,tail_bytes=0,empty_tails=0;
};
// Sites stay in domain order. The independent image order is carried
// through every split. Neither list needs a comparison sort to refine.
struct Jump { int last=0; string text; };
struct Geometry {
    vector<Strip> s;
    V image_order;
    vector<Jump> jump;
    Geometry(const vector<Run>& runs,Stats& m,int mark) {
        array<int,257> amounts{},sizes{};
        for(auto r:runs) {amounts[r.byte+1]+=r.len; ++sizes[r.byte+1];}
        partial_sum(amounts.begin(),amounts.end(),amounts.begin());
        partial_sum(sizes.begin(),sizes.end(),sizes.begin());
        int pos=0;
        m.runs=int(runs.size());s.resize(m.runs);jump.resize(m.runs);
        for(auto r:runs) {
            int i=sizes[r.byte]++;
            image_order.push_back(i);
            s[i]={amounts[r.byte],pos,r.len};
            amounts[r.byte]+=r.len;
            jump[i]={i,string(1,char(r.byte))};
            m.open+=r.len<=16?r.len:int(pos<=mark && mark<pos+r.len);
            pos+=r.len;
        }
        m.n=pos;
        check(mark>=0 && mark<pos);
    }
    vector<Arc> overlay() const {
        vector<Arc> out; out.reserve(s.size());
        int v=0;
        for(int u:image_order) {
            auto a=s[u];
            for(int x=a.start,y=a.image;y<a.image+a.length;) {
                auto b=s[v];
                int w=min(a.image+a.length,b.start+b.length)-y;
                check(w>0);
                out.push_back({u,v,x,y,w});
                x+=w;y+=w;
                if(y==b.start+b.length) ++v;
            }
        }
        return out;
    }
    void refine(const vector<Arc>& e,int mark) {
        V first(s.size()+1);
        for(auto a:e) ++first[a.u+1];
        partial_sum(first.begin(),first.end(),first.begin());
        V idx=first;
        vector<Strip> out(e.size());
        vector<Jump> next(e.size());
        image_order.clear();
        for(auto a:e) {
            int j=idx[a.u]++;
            image_order.push_back(j);
            out[j]={a.x,a.y,a.w};
            next[j]={j,string(1,jump[a.u].text[0])};
            // A width-one site will remain a singleton. Its prior annotation
            // can be prepended to without crossing the primary. A long jump's
            // final site is also width one and has exactly one child.
            if(s[a.v].length==1 && a.y!=mark && a.x!=mark) {
                check(a.w==1 && s[jump[a.v].last].length==1);
                next[j].last=first[jump[a.v].last];
                next[j].text+=jump[a.v].text;
            }
        }
        s.swap(out); jump.swap(next);
    }
};
struct Site {
    int l,a,b,ss,pp;
    bool single(int x) const {return x<a || x>=b;}
    int id(int x) const {return ss+int(x>=b && a>l);}
    int pair_id(int x) const {return pp+(x-a)/2;}
    int side(int x) const {return (x-a)&1;}
};
struct Terminal {int start,gate;};
struct Hop {int to=0; string text;};
struct Tail {int to=-1,word=0;};
struct Step {int next=-1,word=0;string text;};
struct Record {int next=-1,n=0;array<int,4> parts{};};

// Second product, checked against the bounded-splice consumer. Drop the
// extra singleton cut for routing and retain the exact marked byte offset.
struct Packed {
    vector<array<unsigned char,3>> links;
    string head;
    vector<string> tail;
    V shared;
    int start=-1,offset=0;
    string isolated;
    Packed(vector<Step> step,int nside,int root,Stats& m) {
        if(nside<int(step.size())) {
            check(root==nside);
            if(step[root].next==root) {
                check(!step[root].word);
                isolated=step[root].text;
                root=-1;
            } else {
                int a=0;
                while(a<nside && step[a].next!=root) ++a;
                check(a<nside && step[a].word==0);
                offset=int(step[a].text.size());
                step[a].text+=step[root].text;
                step[a].word=step[root].word;step[a].next=step[root].next;
                root=a;
            }
            step.pop_back();
        }
        int n=nside/2;
        V s(nside,-1),old(nside,-1),id(nside,-1);
        for(int i=0;i<nside;++i) s[step[i].next]=step[i^1].next;
        int base=0;
        V cycle;
        for(int i=0;i<nside;++i) if(id[i]<0) {
            cycle.clear();
            int u=i;
            do {
                check(u>=0 && id[u]<0);
                cycle.push_back(u);u=s[u^1];check(int(cycle.size())<=n);
            }while(u!=i);
            int k=int(cycle.size());
            m.routed_pairs+=k;m.components++;
            if(k>1) m.res_changes+=k;
            m.res_rank+=k-1;
            // Fold the cyclic order. First take even slots in ascending
            // order, then odd slots descending. Every cyclic offset is <=2.
            for(int j=0;j<k;++j) {
                int place=j<(k+1)/2 ? 2*j : 2*(k-j)-1;
                int f=2*(base+place),v=cycle[j];
                for(int lane=0;lane<2;++lane) {
                    check(id[v^lane]<0);
                    old[f+lane]=v^lane;id[v^lane]=f+lane;
                }
            }
            base+=k;
        }
        check(base==n);
        links.resize(n);head.resize(n);tail.resize(nside);shared.assign(n,-1);
        V seen(n);
        for(int i=0;i<n;++i) {
            int x=old[2*i],y=old[2*i+1];
            check(y==(x^1));
            int dst[2]={id[step[x].next],id[step[y].next]};
            int side=(dst[0]&1)?0:1;
            check((dst[side]&1)==1 && (dst[1-side]&1)==0);
            int j=dst[side]/2,delta=dst[1-side]/2-j;
            check(-2<=delta && delta<=2 && ++seen[j]==1);
            unsigned code=(unsigned(j)<<4)|(unsigned(delta+2)<<1)|side;
            check(code<(1u<<24));
            for(int w=0;w<3;w++)links[i][w]=(code>>(8*w))&255;
            check(step[x].text[0]==step[y].text[0]);
            head[i]=step[x].text[0];
            for(int l=0;l<2;++l) {
                const auto& rec=step[old[2*i+l]];
                tail[2*i+l]=rec.text.substr(1);
                m.tail_bytes+=int(rec.text.size())-1;
                if(rec.text.size()==1) ++m.empty_tails;
                int dest=dst[l]/2;
                check(shared[dest]==-1 || shared[dest]==rec.word);
                shared[dest]=rec.word;
            }
        }
        if(root>=0) start=id[root];
    }
    string read(const Arena& arena) const {
        if(start<0)return isolated;
        string text;
        int x=start,hops=0;
        do {
            int i=x/2;
            auto a=links[i];
            int code=int(a[0])+(int(a[1])<<8)+(int(a[2])<<16);
            int odd=((x&1)==(code&1));
            int j=(code>>4)+(odd?0:((code>>1)&7)-2);
            text+=head[i];text+=tail[x];
            if(shared[j]) text+=arena.read(shared[j]);
            x=2*j+odd;
            check(++hops<=int(tail.size()));
        }while(x!=start);
        rotate(text.begin(),text.begin()+offset,text.end());
        return text;
    }
};
// Select exactly one row in each pair and keep any singleton primary.
// M is greedy and maximal on directed successors viewed as undirected edges.
// The two matchings together are paths and even cycles, hence 2-colourable.
V select_rows(const vector<Step>& edge,int pair_rows,int root) {
    int k=int(edge.size());
    V mate(k,-1),colour(k,-1),stack;
    for(int i=0;i<pair_rows;++i) {
        int j=edge[i].next;
        if(i!=j && j<pair_rows && mate[i]<0 && mate[j]<0) {
            mate[i]=j;mate[j]=i;
        }
    }
    for(int seed=-1;seed<k;++seed) {
        int start=seed<0?root:seed;
        if(colour[start]>=0)continue;
        colour[start]=1; stack.push_back(start);
        while(!stack.empty()) {
            int x=stack.back();stack.pop_back();
            for(int y:{x<pair_rows?(x^1):-1,mate[x]}) if(y>=0) {
                if(colour[y]<0) {colour[y]=1-colour[x];stack.push_back(y);}
                check(colour[y]!=colour[x]);
            }
        }
    }
    check(colour[root]==1);
    return colour;
}

string decode(const vector<Run>& runs,int mark,Stats& m,string policy="wide") {
    Geometry geo(runs,m,mark);
    auto e=geo.overlay();
    for(int d=1;d<m.depth;++d) {
        m.passes+=int(e.size());
        geo.refine(e,mark);e=geo.overlay();
    }
    auto& s=geo.s;
    m.sites=int(s.size());m.arcs=int(e.size());
    int unused=0;
    auto phase=phases(s,e,policy,unused,m.active);
    auto b=scan(s,e,phase);
    check((b.bad-b.paths)%2==0);
    m.affected=b.bad; m.paths=b.paths;m.old=b.edits;
    m.rank=(b.bad-b.paths)/2;m.rank2=b.edits-b.paths;
    vector<Site> z;
    Partial q;
    int special=-1;
    for(int i=0;i<int(s.size());++i) {
        auto [l,image,w]=s[i];
        int a=l+((l^phase[i])&1),r=a+2*((l+w-a)/2);
        z.push_back({l,a,r,m.singles,q.N});
        m.singles+=w-(r-a);q.N+=(r-a)/2;
        if(l<=mark && mark<l+w && z.back().single(mark)) special=z.back().id(mark);
    }
    vector<Hop> links(m.singles);
    vector<int> outgoing,entries;
    vector<Terminal> exits;
    string first;
    int root=-1,entry_lanes=0;
    // The complement of the good pair bands contains only singletons and
    // two rows per interrupted pair. Enumerate it in image order. Nonnegative
    // links index a singleton, negative links index one side of an entry.
    for(auto a:e) {
        auto u=z[a.u],v=z[a.v];
        auto residual=[&](int off,int count) {
            for(int j=off;j<off+count;++j) {
                int x=a.x+j,y=a.y+j;
                int link;
                if(v.single(y)) link=v.id(y);
                else {
                    if(v.side(y)==0) entries.push_back(v.pair_id(y));
                    check(v.side(y)==(entry_lanes&1));
                    link=~entry_lanes++;
                }
                if(u.single(x)) {
                    links[u.id(x)]={link,geo.jump[a.u].text};
                } else {
                    int g=int(outgoing.size());
                    if(x==mark) root=g;
                    if(u.side(x)==0) exits.push_back({u.pair_id(x),g});
                    check((g&1)==u.side(x));
                    outgoing.push_back(link);first+=geo.jump[a.u].text[0];
                }
            }
        };
        int k=(a.x^phase[a.u])&1;
        if(k+2>a.w || ((a.y+k)&1)!=phase[a.v]) {residual(0,a.w);continue;}
        int count=(a.w-k)/2;
        int x=u.pair_id(a.x+k),y=v.pair_id(a.y+k);
        residual(0,k);
        if(mark>=a.x+k && mark<a.x+k+2*count) {
            int j=(mark-a.x-k)/2;
            if(j) q.edges.push_back({x,y,j,1+(unsigned char)geo.jump[a.u].text[0]});
            residual(k+2*j,2);
            if(j+1<count) q.edges.push_back({x+j+1,y+j+1,count-j-1,1+(unsigned char)geo.jump[a.u].text[0]});
        } else q.edges.push_back({x,y,count,1+(unsigned char)geo.jump[a.u].text[0]});
        residual(k+2*count,a.w-k-2*count);
    }
    int paired=int(outgoing.size());
    check(entry_lanes==paired && paired==2*int(entries.size()) && entries.size()==exits.size());
    // Precompiled width-one jumps end on a singleton whose outgoing link
    // is needed. Keep the original one-step links until every patch is known.
    vector<pair<int,int>> patches;
    for(int i=0;i<int(s.size());++i) if(geo.jump[i].text.size()>1) {
        int j=geo.jump[i].last;
        check(s[j].length==1 && s[i].length==1);
        patches.push_back({z[i].ss,links[z[j].ss].to});
    }
    for(auto [i,y]:patches) links[i].to=y;
    m.compiled=int(patches.size());
    Meter meter;
    q.eliminate(meter);m.pair_steps=meter.steps;m.joins=meter.joins;m.reports=meter.reports;
    sort(exits.begin(),exits.end(),[](auto i,auto j){return i.start<j.start;});
    vector<Tail> routes(entries.size());
    for(auto a:q.done) {
        auto i=lower_bound(entries.begin(),entries.end(),a.x);
        auto j=lower_bound(exits.begin(),exits.end(),a.y,[](Terminal t,int x){return t.start<x;});
        for(int k=0;k<a.w;++k,++i,++j) {
            check(i!=entries.end() && j!=exits.end() && *i==a.x+k && j->start==a.y+k);
            routes[i-entries.begin()]={j->gate,a.word};
        }
    }
    // Start one independent walk per interrupted side, with an additional
    // entry when the primary is a singleton. Stop before crossing the primary.
    int count=paired+int(special>=0);
    if(special>=0) root=paired;
    check(root>=0 && root<count);
    m.exit_rows=count;
    // Schedule only the singleton portion in 16 independent lanes.
    // Refill uses no future lengths. Zero-hop exits bypass this queue.
    vector<Step> edge(count);
    V incoming(count);
    auto finish=[&](int i,int x) {
        auto& rec=edge[i];
        m.literal_bytes+=int(rec.text.size());
        if(x>=0) {check(x==special);rec.next=paired;}
        else {
            int loc=~x;auto tail=routes[loc/2];check(tail.to>=0);
            rec.next=tail.to+(loc&1);rec.word=tail.word;
        }
        check(rec.next>=0 && rec.next<count && ++incoming[rec.next]==1);
    };
    struct Job {int owner,ptr,reads;};
    vector<Job> jobs;
    for(int i=0;i<count;++i) {
        int x=i<paired?outgoing[i]:special;
        if(i<paired)edge[i].text+=first[i];
        if(x<0 || (i<paired && x==special)) finish(i,x);
        else jobs.push_back({i,x,0});
    }
    m.jobs=int(jobs.size());
    constexpr int width=16;
    int next=min(width,m.jobs);
    V busy(next);iota(busy.begin(),busy.end(),0);
    while(!busy.empty()) {
        ++m.rounds;
        int live=0;
        for(int ix:busy) {
            Job& job=jobs[ix];++job.reads;
            const auto& hop=links[job.ptr];
            check(++m.probes<=m.singles);
            edge[job.owner].text+=hop.text;
            job.ptr=hop.to;
            if(job.ptr<0 || job.ptr==special) {
                finish(job.owner,job.ptr);
                if(next<m.jobs)busy[live++]=next++;
            } else busy[live++]=ix;
        }
        busy.resize(live);
    }
    // Compare with the same list in static batches, after the fact.
    for(int j=0;j<m.jobs;j+=width) {
        int peak=0;
        for(int i=j;i<min(m.jobs,j+width);++i) peak=max(peak,jobs[i].reads);
        m.static_rounds+=peak;
        m.longest=max(m.longest,peak);
    }
    m.ideal=max(m.longest,(m.probes+width-1)/width);
    check(m.rounds>=m.ideal && m.rounds<=m.static_rounds);
    auto selected=select_rows(edge,paired,root);
    m.nodes=(count+1)/2;
    check(m.rank<=m.nodes && m.nodes<=m.rank+1);
    vector<Record> records(m.nodes);
    for(int i=0;i<count;++i) if(selected[i]) {
        int j=i;
        auto& a=records[(i/2)];
        do {
            check(a.n<4);
            a.parts[a.n++]=j;
            j=edge[j].next;
        } while(!selected[j]);
        a.next=(j/2);++m.h[a.n];
    }
    // The outer successor chain only uses Record.next. A record has at
    // most four indices for the literal prefixes and shared pair interiors.
    string answer;
    int i=(root/2);
    do {
        auto& a=records[i];
        for(int k=0;k<a.n;++k) {
            auto& step=edge[a.parts[k]];
            answer+=step.text;
            if(step.word) answer+=q.arena.read(step.word);
        }
        i=a.next;check(++m.visits<=m.nodes);
    }while(i!=(root/2));
    m.period=int(answer.size());check(m.period>0 && m.period<=m.n);
    Packed product(edge,paired,root,m);
    check(product.read(q.arena)==answer);
    while(int(answer.size())<m.n) answer.append(answer,0,min(int(answer.size()),m.n-int(answer.size())));
    return answer;
}

// Oracle only. The run-based decoder above never receives this table.
string direct(const string& l,int mark,int& period) {
    array<int,257> h{};
    for(unsigned char c:l) ++h[c+1];
    partial_sum(h.begin(),h.end(),h.begin());
    V p(l.size());
    for(int i=0;i<int(l.size());++i) p[h[(unsigned char)l[i]]++]=i;
    string out;
    int x=mark;
    period=0;
    for(size_t k=0;k<l.size();++k) {
        x=p[x];out+=l[x];
        if(!period && x==mark) period=int(k)+1;
    }
    return out;
}
void print_stats(string file,const Stats& a) {
    cout<<file<<','<<a.depth<<','<<a.n<<','<<a.runs<<','<<a.open<<','<<a.sites<<','<<a.passes
        <<','<<a.arcs<<','<<a.active<<','<<a.affected<<','<<a.paths<<','<<a.old<<','<<a.rank
        <<','<<a.rank2<<','<<a.singles<<','<<a.compiled<<','<<a.probes<<','<<a.literal_bytes
        <<','<<a.exit_rows<<','<<a.pair_steps<<','<<a.joins<<','<<a.reports<<','<<a.nodes<<','
        <<a.visits<<','<<a.h[1]<<','<<a.h[2]<<','<<a.h[3]<<','<<a.h[4]<<','<<a.period<<','<<a.routed_pairs<<','<<a.components<<','<<a.res_changes<<','<<a.res_rank<<','
        <<a.tail_bytes<<','<<a.empty_tails<<','<<a.jobs<<','<<a.longest<<','<<a.static_rounds<<','<<a.rounds<<','<<a.ideal<<'\n';
}
void probe(string name,const string& l,int mark,bool tiny) {
    int period=0;auto expected=direct(l,mark,period);
    auto runs=encode_runs(l);
    for(int d:{1,2,3,7}) {
        Stats m;m.depth=d;
        auto result=decode(runs,mark,m);
        check(result==expected && m.period==period);
        if(!tiny) print_stats(name,m);
    }
}
int main(int argc,char** argv) {
    if(argc==2 && string(argv[1])=="--self-test") {
        int ntests=0;
        for(int base:{2,3}) {
            int scale=1;
            for(int n=1;n<=(base==2?10:7);++n) {
                scale*=base;
                for(int code=0;code<scale;++code) {
                    string l;
                    int v=code;
                    for(int j=0;j<n;++j,v/=base)l+=char((v%base)*127);
                    for(int i=0;i<n;++i){probe("",l,i,true);++ntests;}
                }
            }
        }
        unsigned int state=1729;
        auto rand32=[&](){state=1664525u*state+1013904223u;return state;};
        for(int j=0;j<1024;++j) {
            int n=1+rand32()%401;
            string l;
            while(int(l.size())<n) {
                char ch=char(rand32()>>24);
                int w=1+rand32()%(1+j%45);l.append(w,ch);
            }
            l.resize(n);probe("",l,rand32()%n,true);++ntests;
        }
        cout<<ntests<<" marked cases at four depths passed.\n";
    } else if(argc==3) {
        ifstream file(argv[1],ios::binary);check(bool(file));
        string l(istreambuf_iterator<char>(file),{});
        cout<<"file,depth,n,runs,open16,sites,refined_arcs,last_arcs,constraints,affected,paths,prior_edits,rank_odd,rank_even,singles,jump_sites,probes,literal_bytes,residual,pair_steps,joins,reports,records,visits,one,two,three,four,period,routed_pairs,components,res_changes,res_rank,tail_bytes,empty_tails,jobs,longest,static16,refill16,lower16\n";
        probe(argv[1],l,stoi(argv[2]),false);
    } else {cerr<<"weave --self-test OR weave FILE PRIMARY\n";return 2;}
    return 0;
}


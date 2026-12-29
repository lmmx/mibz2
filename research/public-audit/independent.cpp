// Work on the locally reconstructed columns, with no linkage to Rust or Lean.
// Use explicit strings, untuned lists and individual subtractions. Compare
// *every* destination and every emitted symbol against first returns of the
// ordinary stable permutation, including the marks inside thick runs.
#ifdef NDEBUG
#error Checks require assertions
#endif
#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <iostream>
#include <iomanip>
#include <list>
#include <numeric>
#include <string>
#include <vector>
using namespace std;
constexpr int limits[]={2,3,4,6,8,10,12,16,20,24,32,48,64};
constexpr int inline_limits[]={4,8,12,16,24,32,48,64};
struct Run { int pos,width; };
struct Column {
    int block,mark,n;
    string L;
    vector<int> lf;
    vector<Run> runs;
    void read() {
        assert(n>0 && n<=900000 && mark>=0 && mark<n);
        L.resize(n);
        assert(cin.get()=='\n');
        cin.read(L.data(),n);
        assert(cin && int(L.size())==n);
        array<int,257> p{};
        for (unsigned char b:L) p[1+b]++;
        partial_sum(p.begin(),p.end(),p.begin());
        lf.clear();
        runs.clear();
        for(int j=0;j<n;j++) {
            lf.push_back(p[(unsigned char)L[j]]++);
            if(j==0 || L[j-1]!=L[j]) runs.push_back({j,1});
            else runs.back().width++;
        }
    }
};
using Order=list<int>;
struct Piece {
    int width,dst=0;
    string s;
    Order::iterator loc[2];
    Piece(int w,string word):width(w),s(move(word)){}
};
struct Strip {int pos[2],width;};
struct Reduction {
    vector<Piece> piece;
    Order side[2];
    vector<Strip> strips;
    vector<int> retained;
    int steps=0,box[4]{},maximum=0;
    int puts=0,put_bytes=0,batches=0,last=-1;
    vector<int> removed;
    int node(int w,string word="") {
        piece.emplace_back(w,move(word));
        return int(piece.size())-1;
    }
    Reduction(const Column& c,int limit) {
        const int p=c.mark;
        auto skip=[&](int a,int b) {
            if(a==b) return;
            strips.push_back({{a,c.lf[a]},b-a});
            node(b-a,c.L.substr(a,1));
        };
        for(auto [x,w]:c.runs) {
            if(w<=limit) {
                for(int a=x;a<x+w;++a) retained.push_back(a);
            } else if(x<=p && p<x+w) {
                skip(x,p);
                retained.push_back(p);
                skip(p+1,x+w);
            } else skip(x,x+w);
        }
        vector<int> order(strips.size());
        iota(order.begin(),order.end(),0);
        // The same gaps appear twice. Each gap of one line is a terminal
        // interval in the prefix of the other. Sum of each line is n+m.
        Order tails[2];
        for(int h:{0,1}) {
            Order& tail=tails[h];
            int x=0;
            if(h)sort(order.begin(),order.end(),[&](int i,int j){return strips[i].pos[h]<strips[j].pos[h];});
            auto gap=[&](int y) {
                assert(y>=x);
                if(y>x){
                    int id=node(y-x);
                    tail.push_back(id);
                    side[1-h].push_back(id);
                }
            };
            for(int id:order) {
                auto &s=strips[id];
                gap(s.pos[h]);
                tail.push_back(id);
                x=s.pos[h]+s.width;
            }
            gap(c.n);
        }
        for (int k:{0,1}) side[k].splice(side[k].end(),tails[k]);
        for(int h:{0,1}) {
            int width=0;
            assert(side[h].size()==piece.size());
            for(auto it=side[h].begin();it!=side[h].end();++it){
                piece[*it].loc[h]=it;
                width+=piece[*it].width;
            }
            assert(width==c.n+int(retained.size()));
        }
    }
    void reduce(int left) {
        while(left) {
            int x=side[0].back(),y=side[1].back();
            int w=min(piece[x].width,piece[y].width);
            maximum=max(maximum,w);
            assert(w>0 && w<=left);
            left-=w;
            steps++;
            removed.push_back(w);
            int kind=x==y ? 0 : piece[x].width==piece[y].width ? 3 :
                piece[x].width<piece[y].width ? 1 : 2;
            box[kind]++;
            if(kind!=last || kind==0 || kind==3) batches++;
            last=kind;
            if(x==y) {
                for(auto &line:side)line.pop_back();
                continue;
            }
            int h=piece[x].width>piece[y].width;
            int wide=h?x:y,shorter=h?y:x;
            if(piece[x].s.size() && piece[y].s.size()){
                puts++;
                put_bytes+=int(piece[x].s.size()+piece[y].s.size());
            }
            // Followed in inverse order during readout. This concatenation
            // is observable below even if the returned ranks are unchanged.
            piece[shorter].s=piece[x].s+piece[y].s;
            piece[wide].width-=w;
            auto &line=side[h];
            line.splice(next(piece[wide].loc[h]),line,piece[shorter].loc[h]);
            if(piece[wide].width==0) {
                line.erase(piece[wide].loc[h]);
                side[1-h].pop_back();
            }
        }
        int z=0;
        for(auto id:side[1]){
            piece[id].dst=z;
            z+=piece[id].width;
        }
        assert(z==int(retained.size()));
    }
    // Read in output order. The memory allocation order of physical pages
    // does not enter the two inequalities which protect the whole tape.
    void pages(const vector<int>& edge,const vector<int>& span,int root,int n) {
        const int m=int(edge.size());
        vector<bool> mark(m);
        assert(m>=96);
        for(int i=0;i<96;i++)mark[(root+i*m/96)%m]=true;
        int v=root;
        vector<int> lens,bounds,delta;
        for(int i=0;i<m;i++){
            if(mark[v])bounds.push_back(i);
            lens.push_back(span[v]);
            delta.push_back(abs(edge[v]-v));
            v=edge[v];
            assert(i==m-1 || v!=root);
        }
        assert(v==root && int(bounds.size())==96);
        bounds.push_back(m);
        int pages=0,largest=0,smallest=m;
        vector<int> ends;
        for(int i=0;i<96;i++){
            int len=bounds[i+1]-bounds[i];
            largest=max(largest,len);
            smallest=min(smallest,len);
            for(int j=bounds[i];j<bounds[i+1];j+=256) {
                ends.push_back(min(j+256,bounds[i+1]));
                pages++;
            }
        }
        int top=n-512*pages,codes=0,filled=0,evac=-1;
        for(int end:ends){
            if(filled+16*(end-codes)>top && evac<0)evac=m-codes;
            while(codes<end) {
                filled+=lens[codes++];
                if(filled+16*(end-codes)>top && evac<0)evac=m-codes;
            }
        }
        assert(filled==n && evac>=0);
        // The old probe brackets the direct, main evacuated and outer
        // checked loops. Its three insertions do not name the inner checked
        // suffix entered after a long code consumes the 16-byte allowance.
        int omitted=0,used=accumulate(lens.begin(),lens.begin()+(m-evac),0);
        for(int first=m-evac;first<m;first+=256) {
            int end=min(m,first+256);
            bool fast=used+(end-first)*16<=n;
            bool suffix=false;
            for(int j=first;j<end;j++){
                if(suffix && lens[j]>16)omitted++;
                used+=lens[j];
                if(fast && lens[j]>16 && used+(end-j-1)*16>n)suffix=true;
            }
        }
        assert(used==n);
        cout<<'\t'<<omitted;
        cout<<'\t'<<pages<<'\t'<<evac<<'\t'<<smallest<<'\t'<<largest;
        sort(delta.begin(),delta.end());
        for(int t:{16,1024,8192,65536})
            cout<<'\t'<<lower_bound(delta.begin(),delta.end(),t)-delta.begin();
        double sum=0;
        for(auto d:delta)sum+=log2(1.0+d);
        cout<<'\t'<<setprecision(14)<<sum<<'\t'<<accumulate(delta.begin(),delta.end(),0LL)
            <<'\t'<<delta[m/2]<<'\t'<<delta[(9*(m-1)+5)/10];
    }
    void verify(const Column& c,int limit) {
        int m=int(retained.size());
        vector<int> rank(c.n,-1);
        array<vector<int>,256> queue;
        for(int i=0;i<m;++i) {
            int a=retained[i];
            rank[a]=i;
            queue[(unsigned char)c.L[a]].push_back(a);
        }
        int bands=0,shorts=0,area=0,longest=0;
        int bl[8]{},ls[8]{},lb[8]{};
        vector<char> seen(m);
        vector<int> edge(m),span(m);
        auto it=side[0].begin();
        int pos=0;
        for(int b=0;b<256;b++) {
            int i=0;
            while(i<int(queue[b].size())) {
                assert(it!=side[0].end());
                auto &a=piece[*it];
                int width=min(int(queue[b].size())-i,a.width-pos);
                assert(width>0);
                bands++;
                int len=int(a.s.size())+1;
                shorts+=1<len && len<=16;
                area+=width*len;
                longest=max(longest,len);
                for(int u=0;u<8;u++)if(len>inline_limits[u]){
                    bl[u]++;ls[u]+=width;lb[u]+=width*len;
                }
                for(int j=0;j<width;j++) {
                    int y=queue[b][i++];
                    assert((unsigned char)c.L[y]==b);
                    int x=c.lf[y];
                    // Uncompressed LF from y goes in the reverse direction.
                    for(int k=len-2;k>=0;k--) {
                        assert(rank[x]<0 && c.L[x]==a.s[k]);
                        x=c.lf[x];
                    }
                    int r=rank[x];
                    assert(r==a.dst+pos && r>=0 && !seen[r]);
                    seen[r]=true;
                    edge[r]=rank[y]; span[r]=len;
                    pos++;
                }
                if(pos==a.width){++it;pos=0;}
            }
        }
        assert(it==side[0].end() && count(seen.begin(),seen.end(),true)==m);
        // These particular observed blocks have one cycle. The assertion
        // would be wrong for an L with an entirely unretained cycle.
        assert(area==c.n);
        cout<<c.block<<'\t'<<limit<<'\t'<<m<<'\t'<<strips.size()<<'\t'<<piece.size()
            <<'\t'<<side[0].size()<<'\t'<<steps;
        for(int i:box)cout<<'\t'<<i;
        cout<<'\t'<<maximum<<'\t'<<bands<<'\t'<<shorts<<'\t'<<puts<<'\t'<<put_bytes
            <<'\t'<<area<<'\t'<<longest;
        sort(removed.begin(),removed.end());
        cout<<'\t'<<removed[(steps-1)/2]<<'\t'<<removed[9*(steps-1)/10]<<'\t'<<batches;
        for(int u=0;u<8;u++)cout<<'\t'<<bl[u]<<'\t'<<ls[u]<<'\t'<<lb[u];
        if(limit==16) pages(edge,span,rank[c.mark],c.n);
        else for(int i=0;i<13;i++)cout<<'\t';
        cout<<'\n';
    }
};
int main(){
    cout<<"block\tlimit\tm\tstrips\tinit_nodes\tfinal_nodes\tsteps\tself_close\tbot_wins\ttop_wins\tequal\tremoved_max\tbands\tbands_short\tputs\tput_bytes\tarea\tlongest\tremoved_med\tremoved_p90\tzorich_batches";
    for(auto u:inline_limits)cout<<"\tbl_"<<u<<"\tls_"<<u<<"\tlb_"<<u;
    cout<<"\tinner_checked_long\tnum_pages\tevac_codes\tmin_segment\tmax_segment"
        <<"\td_lt16\td_lt1024\td_lt8192\td_lt65536\td_log2_sum\td_sum\td_p50\td_p90\n";
    Column c;
    while(cin>>c.block>>c.mark>>c.n) {
        c.read();
        for(auto l:limits) {
            Reduction r(c,l);
            r.reduce(c.n);
            r.verify(c,l);
        }
        cout.flush();
    }
    assert(cin.eof());
}

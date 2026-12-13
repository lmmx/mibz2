// Structural checker. Geometry uses absolute right endpoints. No linked data
// structure is consulted after initialization. The scalar transcript is an oracle.
#include <array>
#include <algorithm>
#include <memory>
#include <utility>
#ifdef NDEBUG
#error "keep all checks enabled"
#endif
using namespace std;
using Bits=uint64_t;
struct Cut { int w0,w1,x,y; };
static vector<Cut> scalar;
struct End {
    int peer=0,width=0,word=0;
    Bits pack() const {
        assert(peer>0 && peer<(1<<21) && width>0 && width<(1<<20));
        assert(word>=0 && word<(1<<23));
        return peer|(Bits(width)<<21)|(Bits(word)<<41);
    }
    static End read(Bits v) {
        return {int(v&2097151),int((v>>21)&1048575),int(v>>41)};
    }
};
struct Mirror {
    unique_ptr<Bits[]> item;
    vector<Bits> mask;
    explicit Mirror(int size):item(new Bits[size+1]),mask((size+64)/64+2) {}
    // One whole zero limb before endpoint 0.
    void put(int e,End a) {
        item[e]=a.pack();
        mask[1+e/64]|=Bits(1)<<(e%64);
    }
    bool has(int e) const {return (mask[1+e/64]>>(e%64))&1;}
    End get(int e) const { assert(e>=1 && has(e));return End::read(item[e]); }
    Bits window(int r) const {
        int j=1+r/64, k=r%64;
        Bits v=mask[j]<<(63-k);
        if(k<63)v|=mask[j-1]>>(1+k);
        return v; // endpoints r, ... , r-63, highest first
    }
};
struct Info {
    int initial=0,introduced=0,steps=0,joins=0,ties=0,groups=0,changes=0,both=0;
    int many_ties=0,xties=0,extras=0,reads=0,writes=0,part=0,blocked=0;
    int once=0,eight=0,filled=0,peak_bytes=0;
};
struct Row {int end;End v[2];int at[2];};
static Info sweep(const vector<Node>& initial,const int* tails,int n,int m,int t,
                  int run_count,const vector<Node>& final,const int* ft,const vector<Rule>& rules,
                  int cap,bool example=false) {
    int R=m+n;
    Mirror sides[2]={Mirror(R),Mirror(R)};
    Info h;
    h.peak_bytes=16*(R+1+int(sides[0].mask.size()));
    vector<array<int,2>> ends(initial.size());
    for(int s:{0,1}){
        int pos=R;
        for(int i=tails[s];i>=0;i=initial[i].prev[s]){
            ends[i][s]=pos;pos-=initial[i].w;
        }
        assert(!pos);
    }
    auto pair_at=[&](int a,int b,int w,int id) {
        sides[0].put(a,{b,w,id});sides[1].put(b,{a,w,id});
    };
    for(size_t j=0;j<initial.size();j++)
        pair_at(ends[j][0],ends[j][1],initial[j].w,initial[j].id);
    // U counts the nonempty common refinement, ignoring both gap prefixes.
    for(int j=0;j<int(sides[0].mask.size());j++) {
        Bits u=sides[0].mask[j]|sides[1].mask[j];
        int start=(j-1)*64;
        if(start<=m)u=(start+63<=m)?0:u&(~Bits(0)<<(m-start+1));
        h.initial+=__builtin_popcountll(u);
    }
    assert(h.initial>=t+1);
    vector<Rule> generated(257,Rule{0,0,1});
    generated.reserve(rules.size());
    while(R>m) {
        // Snapshot. All endpoint addresses in this gather depend on two
        // windows of boundary bits, never on another gathered descriptor.
        Bits a=sides[0].window(R),b=sides[1].window(R),mask=a|b;
        array<Row,8> cells;
        int take=0,reads=0;
        while(take<cap && mask) {
            int bit=__builtin_clzll(mask), e=R-bit;
            if(e<=m)break;
            Bits high=(Bits(1)<<63)>>bit;
            Row& p=cells[take];p.end=e;
            for(int s:{0,1}) {
                if((s?b:a)&high) {
                    p.at[s]=e;p.v[s]=sides[s].get(e);++reads;
                } else {
                    assert(take>0);p.at[s]=cells[take-1].at[s];p.v[s]=cells[take-1].v[s];
                }
            }
            mask^=high;++take;
        }
        h.reads+=reads;
        // Accept a prefix by running maxima. A rejected cell's reads still count.
        int far=0,k=0,stop=R,sign=0,ties=0,used=0,strict=0;
        array<int,8> lo{},code{};
        for(int i=0;i<take;i++) {
            auto& p=cells[i];
            assert(stop==p.end);
            int l=max(p.at[0]-p.v[0].width,p.at[1]-p.v[1].width);
            assert(l>=m && l<stop);
            far=max({far,p.v[0].peer,p.v[1].peer});
            if(far>l){++h.blocked;break;}
            used+=(p.at[0]==stop)+(p.at[1]==stop);
            lo[k++]=l;stop=l;
        }
        assert(k>0); // coincident tails need a separate arm on nonprimitive columns
        h.extras+=reads-used;
        ++h.groups;h.once+=k==1;h.eight+=k==8;h.filled+=k==cap;
        if(example)cerr<<"R="<<R<<" to "<<stop<<" ("<<k<<" cuts)";
        // Rule IDs are in the same right-to-left order as the scalar reference.
        // Neither operand may name a rule produced in this group.
        int before=int(generated.size());
        for(int i=0;i<k;i++) {
            auto& p=cells[i];
            int x=p.v[0].word,y=p.v[1].word;
            int u=p.end-p.at[0]+p.v[0].width,v=p.end-p.at[1]+p.v[1].width;
            assert(x<before && y<before && min(u,v)==p.end-lo[i]);
            auto q=scalar.at(h.steps++);
            assert(q.w0==u && q.w1==v && q.x==x && q.y==y);
            if(example)cerr<<" "<<u<<":"<<v;
            if(u==v){++ties;++h.ties;}
            else {
                int dir=u>v?1:2;
                strict|=dir;
                if(sign && sign!=dir)++h.changes;
                sign=dir;
            }
            if(!x || !y)code[i]=x+y;
            else {
                code[i]=int(generated.size());++h.joins;
                generated.push_back({x,y,generated[x].len+generated[y].len});
            }
        }
        if(example)cerr<<"\n";
        h.both+=strict==3;h.many_ties+=ties>=2;h.xties+=max(0,ties-1);
        // Independent replacements have disjoint supports on each side.
        auto emit=[&](int x,int y,int len,int id) {
            assert(max(x,y)<=stop && min(x,y)>=len);
            for(int e:{x,y})if(e>m && !sides[0].has(e) && !sides[1].has(e)){
                ++h.introduced;if(x==y)break;
            }
            pair_at(x,y,len,id);h.writes+=2;
        };
        for(int i=0;i<k;i++){
            auto& p=cells[i];
            int x=p.v[1].peer-(p.at[1]-p.end),y=p.v[0].peer-(p.at[0]-p.end);
            emit(x,y,p.end-lo[i],code[i]);
        }
        auto& p=cells[k-1];
        // At most one prefix of a partially removed strip is carried over.
        for(int s:{0,1}) {
            int trim=p.at[s]-stop;
            auto f=p.v[s];
            if(trim<f.width) {
                ++h.part;
                int e=f.peer-trim;
                emit(s==0?stop:e,s==0?e:stop,f.width-trim,f.word);
            }
        }
        R=stop;
    }
    assert(size_t(h.steps)==scalar.size() && h.initial+h.introduced==h.steps);
    assert(h.steps+m>=run_count+1 && generated.size()==rules.size());
    for(size_t j=257;j<rules.size();j++)
        assert(generated[j].x==rules[j].x && generated[j].y==rules[j].y && generated[j].len==rules[j].len);
    // Check both orders, all links, residual widths and rule handles.
    for(int s:{0,1}) {
        int pos=m;
        for(int i=ft[s];i>=0;i=final[i].prev[s]) {
            auto rec=sides[s].get(pos);
            assert(rec.width==final[i].w && rec.word==final[i].id);
            ends[i][s]=pos;pos-=rec.width;
        }
        assert(!pos);
    }
    for(int i=ft[0];i>=0;i=final[i].prev[0])
        for(int s:{0,1})assert(sides[s].get(ends[i][s]).peer==ends[i][1-s]);
    return h;
}

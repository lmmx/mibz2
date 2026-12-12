#pragma once
#include "../diagonal/test.hpp"
#include "../diagonal/exchange.hpp"
namespace anonq {
using namespace diag;
// Read the original selector and Huffman tape. The fixture framing and
// canonical-code helper come from the journal's bzip_column.hpp. This
// reader is only for the checked fixture format, not arbitrary bitstreams.
struct Tape {
    int p=0;
    uint32_t crc=0;
    Bytes alphabet;
    vector<int> a; // 0,1 run digits, r+1 moves rank r, final sentinel
    static Tape load(const std::string& stem) {
        auto b=file(stem+".coded");
        Reader in{b,80};
        Tape t;
        t.crc=in.read(32);
        if(in.read(1))throw std::runtime_error("randomized fixture");
        t.p=in.read(24);
        unsigned used=in.read(16);
        for(int g=0;g<16;g++)if(used&(1u<<(15-g))){
            unsigned m=in.read(16);
            for(int i=0;i<16;i++)if(m&(1u<<(15-i)))t.alphabet.push_back(16*g+i);
        }
        int k=t.alphabet.size(),groups=in.read(3),selectors=in.read(15);
        vector<int> seq(groups),which;
        std::iota(seq.begin(),seq.end(),0);
        for(int i=0;i<selectors;i++) {
            int j=0;while(in.read(1))++j;
            which.push_back(seq.at(j));
            std::rotate(seq.begin(),seq.begin()+j,seq.begin()+j+1);
        }
        vector<Huffman> h(groups);
        for(auto& tree:h){
            int l=in.read(5);
            vector<int> lens;
            for(int j=0;j<k+2;j++) {
                while(in.read(1))l+=in.read(1)?-1:1;
                lens.push_back(l);
            }
            tree.init(lens);
        }
        for(int i=0;;i++){
            int s=h.at(which.at(i/50)).read(in);
            t.a.push_back(s);
            if(s==k+1)break;
        }
        return t;
    }
};
// Thin queue entries carry local positions in the thin clock only.
// Heavy means a maximal run of width > 16, except that the marked
// occurrence is always thin. Only its owning chunk can need to be redone.
struct Batch {
    int tile,prior;
    uint64_t bits;
};
inline uint64_t low(int n){return n==64?~uint64_t(0):(uint64_t(1)<<n)-1;}
struct Port {
    int select=0, width=0, byte=-1, base=-1;
    vector<uint16_t> q;
    vector<Batch> data;
    int thin=0;
};
struct Rod {int l,name,k,w;};
struct Tab {
    int n=0,m=0,runs=0,prefix=0,look=0,root=-1,moves=0;
    bool compact=false;
    vector<Port> ports;
    vector<int> active;
    vector<Rod> heavy;
    void push(int rank,int w,int mark) {
        if(!w)return;
        ++runs;
        int d=ports.size(),j;
        if(rank>=d){
            j=d;ports.emplace_back();
            ports.back().select=rank-d;
            active.push_back(j);
            moves+=d;std::rotate(active.begin(),active.end()-1,active.end());
        }else{
            j=active[rank];
            moves+=rank;std::rotate(active.begin(),active.begin()+rank,active.begin()+rank+1);
        }
        Port& p=ports[j];
        auto rod=[&](int off,int len){
            if(len>0) heavy.push_back({n+off,j,p.width+off,len});
        };
        auto small=[&](int len) {
            int q=p.thin;
            p.thin+=len;
            if(compact) {
                while(len) {
                    int tile=m>>6, bit=m&63, take=std::min(len,64-bit);
                    if(p.data.empty()||p.data.back().tile!=tile)p.data.push_back({tile,q,0});
                    p.data.back().bits|=low(take)<<bit;
                    len-=take;m+=take;q+=take;
                }
                return;
            }
            for(int i=0;i<len;i++){
                if(m>=65536)throw std::overflow_error("local index");
                p.q.push_back(m++);
            }
        };
        if(w<=16){
            if(n<=mark&&mark<n+w)root=m+mark-n;
            small(w);
        } else if(n<=mark&&mark<n+w){
            rod(0,mark-n);root=m;small(1);
            rod(mark+1-n,n+w-mark-1);
        } else rod(0,w);
        p.width+=w;n+=w;
    }
    Tab(const vector<int>& a,int begin,int end,int mark=-1,bool masks=false):compact(masks) {
        // Virtual rank-zero run belongs to the first chunk. Every literal
        // owns all following digits. No assignment depends on their byte.
        int i=begin;
        auto zeros=[&](){
            int z=0,scale=1;
            while(a[i]<2){
                if(scale>900000)throw std::overflow_error("invalid digit sequence");
                z+=(a[i]+1)*scale;scale*=2;++i;
            }
            return z;
        };
        if(!begin){int z=zeros();if(z)push(0,z,mark);}
        else {while(i<end&&a[i]<2)++i;prefix=i-begin;}
        while(i<end){
            int r=a[i++]-1;
            assert(r>=1);
            int w=1+zeros();
            push(r,w,mark);
        }
        look=std::max(i-end,0);
    }
};
struct Sizes {
    int runs=0,slots=0,live=0,maxwidth=0,maxq=0,large=0,saved=0;
    int chunks=0,over=0,prefix=0,look=0,redo=0,serial=0,resolve=0,last=0;
    int clips=0,arcs=0,units=0,joins=0,rods=0;
};
struct Fragment {int base; vector<uint16_t> q; int first; vector<Batch> data; int prior,length;};
struct Layout {
    Atlas g;
    int n=0,m=0,root=-1;
    std::array<vector<Fragment>,256> queue;
    Cuts at{},counts{};
    vector<int> origin;
    // The binding stage touches port headers and heavy strips. A move of
    // a vector transfers ownership without visiting its individual slots.
    void bind(Tab& t,Bytes& pile,Sizes& s) {
        ++s.chunks;s.runs+=t.runs;s.slots+=t.ports.size();
        s.maxwidth=std::max(s.maxwidth,t.m);
        s.over+=t.m>256;s.serial+=t.moves;s.prefix+=t.prefix;s.look+=t.look;
        if(t.root>=0)root=m+t.root;
        size_t alpha=pile.size();
        for(auto& p:t.ports) {
            int k=p.select;
            int b=pile.at(k);
            s.resolve+=int(pile.size())-k-1;
            pile.erase(pile.begin()+k);
            p.byte=b;p.base=counts[b];counts[b]+=p.width;
            if(p.thin) {
                ++s.live;s.maxq=std::max(s.maxq,p.thin);
                s.large+=p.thin>255;
                s.saved+=t.m<=256?p.thin:0;
                at[b+1]+=p.thin;
                queue[b].push_back({m,std::move(p.q),int(origin.size()),std::move(p.data),at[b+1]-p.thin,p.thin});
            }
        }
        s.last+=pile.size();
        pile.insert(pile.begin(),t.ports.size(),0);
        for(int i=0;i<int(t.active.size());i++)pile[i]=t.ports[t.active[i]].byte;
        assert(alpha==pile.size());
        for(auto h:t.heavy){
            auto& p=t.ports[h.name];
            g.thick.push_back({n+h.l,p.base+h.k,h.w,p.byte});
        }
        if(t.compact)for(int x=0;x<t.m;x+=64)origin.push_back(m+x);
        n+=t.n;m+=t.m;
    }
    Layout()=default; // direct producers can supply the same oriented masks
    Layout(const Tape& t,int limit,Sizes& s,bool masks=false) {
        Bytes pile=t.alphabet;
        int end=int(t.a.size())-1;
        if(limit>4096)throw std::invalid_argument("chunk");
        for(int lo=0;lo<end;lo+=limit){
            int hi=std::min(end,lo+limit);
            Tab b(t.a,lo,hi,-1,masks);
            if(n<=t.p && t.p<n+b.n){
                s.redo+=b.runs;
                b=Tab(t.a,lo,hi,t.p-n,masks);
            }
            bind(b,pile,s);
        }
        if(masks)origin.push_back(m);
        assert(root>=0&&root<m&&s.look==s.prefix&&n<=900000);
        int sum=0;
        for(int b=0;b<256;b++){
            int t=counts[b];counts[b]=sum;sum+=t;
            at[b+1]+=at[b];
        }
        counts.back()=sum;
        assert(sum==n&&at.back()==m);
        g.n=n;g.ports=m;
        s.rods=g.thick.size();
        Cuts start{};
        for(auto& h:g.thick){h.f+=counts[h.a];++start[h.a+1];}
        std::partial_sum(start.begin(),start.end(),start.begin());
        g.order.resize(g.thick.size());
        for(int j=0;j<int(g.thick.size());++j)g.order[start[g.thick[j].a]++]=j;
        for(int side:{0,1}){
            int x=0;
            for(int j=0;j<int(g.thick.size());j++){
                auto h=g.thick[side?g.order[j]:j];
                int k=side?h.f:h.l;
                assert(x<=k);if(x<k)g.gap[side].push_back({x,k-x});
                x=k+h.w;
            }
            if(x<n)g.gap[side].push_back({x,n-x});
        }
    }
    // Independent verifier only. No reference column enters bind or trace.
    void audit(const Column& c)const{
        assert(c.n==n && diag::counts(c)==counts);
        int pos=0,i=0;
        std::array<int,256> part{},idx{};
        for(auto r:c.runs){
            for(int j=0;j<r.len;){
                int x=r.source+j;
                if(i<int(g.thick.size())&&g.thick[i].l==x){
                    auto w=g.thick[i++];
                    assert(w.f==r.dest+j&&w.a==r.symbol&&w.w<=r.len-j);
                    j+=w.w;
                }else{
                    int b=r.symbol;
                    auto& u=queue[b].at(part[b]);
                    assert(pos==u.base+u.q.at(idx[b]));
                    if(x==c.primary)assert(pos==root);
                    if(++idx[b]==int(u.q.size())){++part[b];idx[b]=0;}
                    ++pos;++j;
                }
            }
        }
        assert(pos==m&&i==int(g.thick.size()));
        for(int b=0;b<256;b++)assert(part[b]==int(queue[b].size())&&!idx[b]);
    }
};
}

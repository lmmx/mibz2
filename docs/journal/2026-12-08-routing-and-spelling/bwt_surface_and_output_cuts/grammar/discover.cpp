#include "bzip_column.hpp"
#include <numeric>
#include <set>
#include <map>

// States encode fresh as zero and (last literal, streak 1..4) otherwise.
// A streak of four means that the next byte is consumed as a count.
int entry(int state, int head) {
    if (!state) return 0;
    int streak = (state-1)%4+1;
    if (streak==4) return 4;
    return (state-1)/4==head ? streak : 0;
}

struct Node {
    int size=1, delta=0, left=-1, right=-1, head=0;
    std::array<unsigned short,5> out{};
    std::array<int,5> gain{};
    std::array<bool,5> unit{};
};

Node leaf(const Run& band) {
    Node n;
    n.head=band.symbol; n.delta=band.source-band.dest;
    for(int j=0;j<5;++j) {
        n.out[j]=j==4 ? 0 : 4*n.head+j+1;
        n.gain[j]=j==4 ? n.head : 1;
        n.unit[j]=n.gain[j]==1;
    }
    return n;
}

Node join(const std::vector<Node>& v,int left,int right) {
    const auto& a=v[left];
    const auto& b=v[right];
    Node n;
    n.left=left; n.right=right; n.head=a.head;
    n.size=a.size+b.size; n.delta=a.delta+b.delta;
    for(int j=0;j<5;++j) {
        int k=entry(a.out[j],b.head);
        n.out[j]=b.out[k]; n.gain[j]=a.gain[j]+b.gain[k];
        n.unit[j]=a.unit[j] && b.unit[k];
    }
    return n;
}

struct BandList {
    std::vector<int> prev, next;
    int last;
    explicit BandList(const std::vector<int>& order):prev(order.size()),next(order.size()),last(order.back()) {
        for(int i=0;i<int(order.size());++i) {
            prev[order[i]]=i ? order[i-1] : -1;
            next[order[i]]=i+1<int(order.size()) ? order[i+1] : -1;
        }
    }
    void remove(int b) {
        int l=prev[b], r=next[b];
        if(l>=0) next[l]=r;
        if(r>=0) prev[r]=l; else last=l;
    }
    void insert_after(int b,int a) {
        int r=next[a]; prev[b]=a; next[b]=r; next[a]=b;
        if(r>=0) prev[r]=b; else last=b;
    }
    void replace(int a,int b) {
        int l=prev[a],r=next[a]; prev[b]=l; next[b]=r;
        if(l>=0) next[l]=b;
        if(r>=0) prev[r]=b; else last=b;
    }
};

struct Grammar { std::vector<Node> nodes; int root,anchor; };

Grammar grammar(const Column& c) {
    int r=c.runs.size(),mark=-1,lane=-1,offset=0;
    std::vector<int> bottom(r),width(r),word(r);
    std::iota(bottom.begin(),bottom.end(),0);
    auto top=bottom;
    std::stable_sort(top.begin(),top.end(),[&](int a,int b){return c.runs[a].symbol<c.runs[b].symbol;});
    BandList t(top),b(bottom);
    Grammar g;
    for(int i=0;i<r;++i) {
        const Run& x=c.runs[i];
        width[i]=x.len; word[i]=i;
        g.nodes.push_back(leaf(x));
        if(c.primary>=x.dest && c.primary<x.dest+x.len) {mark=i;lane=c.primary-x.dest;}
    }
    assert(mark>=0);
    for(;;) {
        int a=t.last, z=b.last;
        if(a==z) { assert(width[a]==1 && t.prev[a]<0 && b.prev[z]<0); g.root=word[a];break; }
        int left=word[z],right=word[a];
        const int antecedent=g.nodes[left].size,rule=g.nodes.size();
        g.nodes.push_back(join(g.nodes,left,right));
        if(width[a]>width[z]) {
            width[a]-=width[z]; word[z]=rule;
            if(mark==a && lane>=width[a]) {mark=z;lane-=width[a];offset+=antecedent;}
            b.remove(z); b.insert_after(z,a);
        } else if(width[a]<width[z]) {
            width[z]-=width[a]; word[a]=rule;
            if(mark==a) offset+=antecedent;
            else if(mark==z && lane>=width[z]) {mark=a;lane-=width[z];}
            t.remove(a); t.insert_after(a,z);
        } else {
            if(mark==a) {mark=z;offset+=antecedent;}
            t.remove(a); b.remove(z); b.replace(a,z); word[z]=rule;
        }
    }
    g.anchor=offset;
    assert(g.nodes[g.root].size==c.n && g.nodes[g.root].delta==0 && lane==0);
    return g;
}

struct Range {int id,lo;};
std::vector<int> cover(const Grammar& g,int a,int b,long long& visited) {
    std::vector<Range> stack{{g.root,0}};
    std::vector<int> result;
    while(!stack.empty()) {
        auto [i,lo]=stack.back();stack.pop_back(); const auto& x=g.nodes[i];
        ++visited;
        if(lo>=b || lo+x.size<=a) continue;
        if(lo>=a && lo+x.size<=b) result.push_back(i);
        else {
            stack.push_back({x.right,lo+g.nodes[x.left].size});
            stack.push_back({x.left,lo});
        }
    }
    return result;
}

struct Checkpoint {int row,state,pos,off;};
struct Results {
    std::map<int,int> exc;
    std::vector<Checkpoint> cuts;
    long long gapVisits=0,cutVisits=0,rotationVisits=0;
    int coverNodes=0,decoded=0;
};

Results query(const Grammar& g,const Column& col) {
    Results res;
    auto nodes=cover(g,g.anchor,col.n,res.rotationVisits);
    auto tail=cover(g,0,g.anchor,res.rotationVisits);
    nodes.insert(nodes.end(),tail.begin(),tail.end());res.coverNodes=nodes.size();
    int state=0;
    for(int i:nodes) {
        const Node& n=g.nodes[i]; int j=entry(state,n.head);
        res.decoded+=n.gain[j]; state=n.out[j];
    }
    for(bool find_gaps: {true,false}) {
        std::vector<int> stack(nodes.rbegin(),nodes.rend());
        int s=0,row=col.primary,offset=0,pos=0,k=1;
        while(!stack.empty()) {
            int i=stack.back();stack.pop_back();const Node& n=g.nodes[i];
            int j=entry(s,n.head);
            if(find_gaps) ++res.gapVisits; else ++res.cutVisits;
            auto target=[&](){ return int((std::int64_t(k)*res.decoded+9)/10); };
            bool need=find_gaps ? !n.unit[j] : (k<10 && offset+n.gain[j]>=target());
            if(need && n.left>=0) {stack.push_back(n.right);stack.push_back(n.left);continue;}
            row+=n.delta;offset+=n.gain[j];pos+=n.size;s=n.out[j];
            if(need) {
                if(find_gaps) {assert(res.exc.emplace(row,n.gain[j]).second);}
                else while(k<10 && offset>=target()) {res.cuts.push_back({row,s,pos,offset});++k;}
            }
        }
        assert(row==col.primary && offset==res.decoded && pos==col.n);
    }
    return res;
}

void measure_profile(const Column& c,const std::string& file,int block) {
    const int n=c.n, r=c.runs.size();
    auto g=grammar(c);auto res=query(g,c);
    // Independent oracle. It uses a row walk to check all reported exceptions and cuts.
    std::vector<unsigned int> inverse(n);
    std::vector<unsigned char> symbol(n),weight(n,1);
    for(const auto& run:c.runs) for(int j=0;j<run.len;++j) {
        inverse[run.dest+j]=((run.source+j)<<8)|run.symbol;
        symbol[run.source+j]=run.symbol;
    }
    int pos=0,off=0,row=c.primary,previous=-1,streak=0,s=0,exceptions=0,counts=0;
    int homogeneous=0,last=-1,H=0;
    std::array<int,256> normal{}, exceptional{};
    std::size_t cut=0;
    while(pos<n) {
        unsigned z=inverse[row]; int x=z&255; row=z>>8;
        homogeneous=last==x ? homogeneous+1 : 1;last=x;H+=homogeneous==4;
        int gain=1;
        if(streak==4) {gain=x; ++counts;previous=-1;streak=0;s=0;}
        else {streak=previous==x ? streak+1 : 1;previous=x;s=4*x+streak;}
        weight[row]=gain; (gain==1 ? normal : exceptional)[x]++;
        if(gain!=1) {assert(res.exc.at(row)==gain); ++exceptions;}
        ++pos;off+=gain;
        while(cut<res.cuts.size() && pos==res.cuts[cut].pos) {
            auto q=res.cuts[cut];
            assert(q.row==row && q.off==off && q.state==s);
            int threshold=int(((cut+1)*std::int64_t(res.decoded)+9)/10);
            assert(off>=threshold && off-gain<threshold);
            ++cut;
        }
    }
    assert(off==res.decoded && int(res.exc.size())==exceptions && cut==9);
    std::set<int> found;
    auto get=[&](int row){auto it=res.exc.find(row);return it==res.exc.end()?1:it->second;};
    for(auto [x,w]:res.exc) for(int i:{x-1,x}) if(i>=0 && i+1<n && symbol[i]==symbol[i+1] && get(i)!=get(i+1)) found.insert(i);
    int gaps=0;for(int i=0;i+1<n;++i) if(symbol[i]==symbol[i+1] && weight[i]!=weight[i+1]) {assert(found.count(i)); ++gaps;}
    assert(gaps==int(found.size()));
    int mixed=0,mixed_rows=0,mixed_exc=0;
    for(int x=0;x<256;++x) if(normal[x] && exceptional[x]) {
        ++mixed;mixed_rows+=normal[x]+exceptional[x];mixed_exc+=exceptional[x];
    }
    if(mixed) {
        std::cerr<<file<<','<<block<<", mixed weight symbols";
        for(int x=0;x<256;++x)if(normal[x] && exceptional[x])
            std::cerr<<" "<<x<<"="<<normal[x]<<"/"<<exceptional[x];
        std::cerr<<'\n';
    }
    std::cout<<file<<','<<block<<','<<n<<','<<r<<','<<g.nodes.size()-r<<','<<res.decoded<<','<<H<<','<<counts<<','<<exceptions<<','<<gaps<<','<<res.rotationVisits<<','<<res.coverNodes<<','<<res.gapVisits<<','<<res.cutVisits<<','<<mixed<<','<<mixed_exc<<','<<mixed_rows<<'\n';
}

int main(int argc,char**argv) {
    std::cout<<"file,block,n,r,rules,decoded,H_linear,count_bytes,exceptional_bytes,extra_gaps,rotation_tests,rotation_cover,exception_tests,cut_tests,mixed_symbols,mixed_exceptions,mixed_rows\n";
    for(int f=1;f<argc;++f) {
        std::ifstream src(argv[f],std::ios::binary);if(!src)return 2;
        std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
        Reader in{data,0};std::uint64_t window=0;int block=0;
        try {while(in.bit<data.size()*8) {
            window=((window<<1)|in.read(1))&0xffffffffffffULL;
            if(window!=0x314159265359ULL) continue;
            auto c=unpack(in);
            if(c.n>500000) measure_profile(c,argv[f],block);
            window=0;++block;
        }} catch(Incomplete&) {}
    }
    return 0;
}

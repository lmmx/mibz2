// Own experiment (01:02Z, 9 Dec): dumps the unbundled right-end orbit grammar of the first bzip2 block of a file,
// reusing grammar() from ../bwt_surface_and_output_cuts/grammar/discover.cpp verbatim (everything before `struct Range`).
// Build: c++ -O2 -std=c++17 -I../bwt_surface_and_output_cuts/grammar grammar_dump.cpp -o $TMPDIR/grammar_dump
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


int main(int argc,char**argv){
    std::ifstream src(argv[1],std::ios::binary);
    std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
    Reader in{data,0};std::uint64_t window=0;
    while(in.bit<data.size()*8){
        window=((window<<1)|in.read(1))&0xffffffffffffULL;
        if(window!=0x314159265359ULL) continue;
        auto c=unpack(in); auto g=grammar(c); int r=c.runs.size();
        std::cout<<c.n<<' '<<r<<' '<<g.nodes.size()<<' '<<g.root<<' '<<g.anchor<<' '<<c.primary<<'\n';
        for(auto&x:g.nodes) std::cout<<x.left<<' '<<x.right<<' '<<x.head<<'\n';
        break;
    }
}

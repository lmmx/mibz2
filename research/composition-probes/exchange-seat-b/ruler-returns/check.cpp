// Give the ranking algorithm the normal Open residual edges and dictionary.
// Text coordinates, individual states and the trusted output length are used only in the audit.
#define main lane_oracle_main
#include "lane_reuse.cpp"
#undef main

struct Action {
    int head;
    array<int,5> state, gain;
};

static int profile(int state,int head) {
    if (!state) return 0;
    int streak=1+(state-1)%4;
    return (streak==4 || (state-1)/4==head) ? streak : 0;
}

static void consume(int byte,int& state,int& gain) {
    int j=profile(state,byte);
    gain+=j==4 ? byte : 1;
    state=j==4 ? 0 : 4*byte+j+1;
}

static Action summarize(const vector<Byte>& word) {
    Action a{word.front(),{},{}};
    for (int j=0;j<5;++j) {
        int state=j==0 ? 0 : 4*a.head+j;
        for (int byte:word) consume(byte,state,a.gain[j]);
        a.state[j]=state;
    }
    return a;
}

static Action append(const Action& a,const Action& b) {
    Action out{a.head,{},{}};
    for (int j=0;j<5;++j) {
        int k=profile(a.state[j],b.head);
        out.state[j]=b.state[k];
        out.gain[j]=a.gain[j]+b.gain[k];
    }
    return out;
}

struct Jump { int next, size; Action action; };
struct Counts { long long blocks=0,rows=0,pops=0,nonempty=0,max_chain=0,anchors=0,nonfresh=0,changed=0; };

static void check(const Graph& g,int k,const vector<Action>& dict,const vector<int>& states,
                  const vector<int>& offsets,Counts& c) {
    vector<char> ruler(g.m),used(g.m);
    vector<int> marks(k);
    for (int i=0;i<k;++i) {
        marks[i]=(g.mark+i*g.m/k)%g.m;
        ruler[marks[i]]=1;
    }
    vector<Jump> jumps(g.m);
    auto compute=[&](int x) {
        int h=g.dict.code[x];
        Jump out{g.f[x],int(g.dict.entries[h].bytes.size()),dict[h]};
        int pops=0;
        while (!ruler[out.next] && (ruler[x] || out.next<x)) {
            int y=out.next;
            assert(!used[y]); // unique consumer, audit only
            used[y]=1;
            const Jump& z=jumps[y];
            out.size+=z.size;
            out.action=append(out.action,z.action);
            out.next=z.next;
            ++pops;
        }
        c.nonempty+=pops>0;
        c.max_chain=std::max(c.max_chain,static_cast<long long>(pops));
        c.pops+=pops;
        jumps[x]=out;
    };
    for (int x=0;x<g.m;++x) if (!ruler[x]) compute(x);
    for (int x:marks) compute(x);

    for (int x=0;x<g.m;++x) assert(used[x]==!ruler[x]);
    int x=g.mark,enc=0,dec=0,state=0;
    for (int i=0;i<k;++i) {
        auto& z=jumps[x];
        assert(ruler[x] && enc==g.pos[x] && state==states[enc] && dec==offsets[enc]);
        c.nonfresh+=state!=0;
        int p=profile(state,z.action.head);
        c.changed+=z.action.gain[p]!=z.size;
        enc+=z.size;
        dec+=z.action.gain[p];
        state=z.action.state[p]; x=z.next;
        assert((i+1==k)==(x==g.mark));
    }
    assert(enc==int(g.text.size()) && dec==offsets.back() && state==states.back());
    ++c.blocks; c.rows+=g.m; c.anchors+=k;
}

int main(int argc,char** argv) {
    array<Counts,2> counts{};
    for (int file=1;file<argc;++file) {
        std::ifstream input(argv[file],std::ios::binary);
        if (!input) return 2;
        vector<Byte> data((std::istreambuf_iterator<char>(input)),{});
        Reader in{data,0}; std::uint64_t magic=0;
        while (in.bit+48<data.size()*8) {
            magic=((magic<<1)|in.read(1))&0xffffffffffffULL;
            if (magic!=0x314159265359ULL) continue;
            Column col;
            try {col=unpack(in);} catch(Incomplete&) {break;}
            magic=0;
            if (col.n<65536) continue;
            Graph g(col);
            vector<Action> dict;
            for (const auto& e:g.dict.entries) dict.push_back(summarize(e.bytes));
            vector<int> states(col.n+1),offsets(col.n+1);
            for (int i=0;i<col.n;++i) {
                states[i+1]=states[i]; offsets[i+1]=offsets[i];
                consume(g.text[i],states[i+1],offsets[i+1]);
            }
            assert(offsets.back()==int(checked_bytes(col)));
            for (int i=0;i<2;++i) check(g,i?64:16,dict,states,offsets,counts[i]);
        }
    }
    std::cout<<"k,blocks,retained,rulers,pops,nonempty_folds,max_pops,nonfresh_starts,nonunit_segments\n";
    for (int i=0;i<2;++i) {
        auto& c=counts[i];
        std::cout<<(i?64:16)<<','<<c.blocks<<','<<c.rows<<','<<c.anchors<<','<<c.pops<<','
                 <<c.nonempty<<','<<c.max_chain<<','<<c.nonfresh<<','<<c.changed<<'\n';
    }
    return counts[0].blocks ? 0 : 1;
}

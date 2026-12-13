// Injected into the vendored weave.cpp before decode(). No change to construction.
#include <cstdint>
struct Measure {
    long visits=0, parts=0, children=0, ranges=0, batches=0, full=0;
    long starts=0, aborts=0, hit_reads=0, layers=0, flat_layers=0;
    long distinct=0, flat_bytes=0, flat_joins=0, ext_roots=0, max_height=0;
    long literal=0, longest=0, seen=0;
};
int block_id=-1;
long long cases=0, off_cycle=0;
bool external(const string& s) {
    auto p=reinterpret_cast<uintptr_t>(s.data()),b=reinterpret_cast<uintptr_t>(&s);
    return !s.empty() && (p<b || p>=b+sizeof(s));
}

// Test logical issue groups, not a timed decoder. Keep segment-local byte vectors.
// For K=1 use the original untagged serial cycle. K=4 samples 16 record IDs.
void replay(const vector<Record>& src,const vector<Step>& edge,const Arena& arena,
            int primary,const Stats& stats,const string& expected,int K) {
    const int n=int(src.size()), A=K==1 ? 1 : min(16,n);
    check(n>0 && primary>=0 && primary<n);
    vector<Record> r=src;
    V start(A), end(A,-1), tag(n,-1), lens(A), visited(n);
    vector<string> slabs(A);
    for(int j=0;j<A;++j) {
        int x=(primary+int(1LL*j*n/A))%n;
        check(tag[x]<0);
        start[j]=x;tag[x]=j;
        if(K>1) r[x].next=~r[x].next;
    }
    Measure m;
    vector<string> flat(arena.children.size());
    V h(257),bytes(257,1);
    bytes[0]=0;
    for(auto [a,b]:arena.children) {
        check(a>0 && b>0 && a<int(h.size()) && b<int(h.size()));
        h.push_back(1+max(h[a],h[b]));
        bytes.push_back(bytes[a]+bytes[b]);
    }
    // One access to the record and parallel access to its parts. From there
    // grammar paths and external literal ranges can proceed independently.
    int tree=0, spans=0;
    auto emit=[&](int seg,int x) {
        check(!visited[x]++); ++m.visits; ++lens[seg];
        const auto& rec=r[x]; check(1<=rec.n && rec.n<=4);
        for(int t=0;t<rec.n;++t) {
            const Step& s=edge.at(rec.parts[t]);
            ++m.parts; m.literal+=s.text.size(); slabs[seg]+=s.text;
            int w=s.word, ext=int(external(s.text));
            m.ranges+=ext;
            tree=max({tree,h.at(w),ext});
            spans=max({spans,int(w>256),ext});
            m.max_height=max<long>(m.max_height,h[w]);
            if(w>256) {
                auto& word=flat[w-257];
                if(word.empty()) {
                    word=arena.read(w); check(int(word.size())==bytes[w]);
                    ++m.distinct; m.flat_bytes+=bytes[w]; m.flat_joins+=bytes[w]-1;
                }
                ++m.ext_roots;
                m.children+=bytes[w]-1;
                // Cross-check the flattened span against reference spelling.
                check(arena.read(w)==word);
                slabs[seg]+=word;
            } else if(w) slabs[seg]+=char(w-1);
        }
        return rec.next<0 ? ~rec.next : rec.next;
    };
    auto charge=[&](int width) {
        ++m.batches; if(width==K)++m.full;
        m.layers+=2+tree; m.flat_layers+=2+spans; tree=spans=0;
    };
    if(K==1) {
        int x=primary;
        do { x=emit(0,x);charge(1); } while(x!=primary);
        end[0]=0;
    } else {
        // As in lanes.rs, issue the complete live batch before testing any
        // tag. Retire with swap_remove. Charge hit probes separately.
        struct Lane { int seg, x; };
        vector<Lane> active;
        int next=0;
        auto hit=[&](Lane l) {
            ++m.hit_reads;
            if(r.at(l.x).next>=0) return false;
            end[l.seg]=tag[l.x];check(end[l.seg]>=0);
            return true;
        };
        auto launch=[&](Lane& l) {
            while(next<A) {
                int j=next++; ++m.starts;
                l={j,emit(j,start[j])};charge(1);
                if(!hit(l))return true;
            }
            return false;
        };
        for(int i=0;i<K;++i) {Lane l{}; if(launch(l))active.push_back(l);}
        while(!active.empty()) {
            int width=int(active.size());
            bool stop=false;
            // Short-circuit the final tag test at the all-record budget.
            if(n-m.visits<width) {
                for(auto l:active) {++m.aborts;if(r[l.x].next<0){stop=true;break;}}
                check(stop);
            } else {
                for(auto l:active) stop|=r[l.x].next<0;
                if(stop) m.aborts+=width;
            }
            if(!stop) {
                for(auto& l:active) l.x=emit(l.seg,l.x);
                charge(width);
                continue;
            }
            for(size_t i=0;i<active.size();) {
                if(hit(active[i]) && !launch(active[i])) {
                    active[i]=active.back();active.pop_back();
                } else ++i;
            }
        }
        for(int x:start)r[x].next=~r[x].next;
        for(int x=0;x<n;++x) check(r[x].next==src[x].next);
    }
    string output;
    V where(A);
    int j=0;
    do {
        check(j>=0 && j<A && !where[j]++);
        output+=slabs[j]; m.seen+=lens[j]; j=end[j];
    } while(j);
    check(output==expected && m.seen==stats.visits);
    if(m.seen<m.visits) ++off_cycle;
    m.longest=*max_element(lens.begin(),lens.end());
    if(block_id<0)return;
    check(stats.period==stats.n && m.seen==n && m.visits==n && m.parts==stats.exit_rows);
    check(m.literal==stats.literal_bytes && m.visits>=m.batches && K*m.batches>=m.visits);
    cout<<block_id<<','<<stats.depth<<','<<K<<','<<A<<','<<m.visits<<','<<m.parts<<','
        <<m.children<<','<<m.ranges<<','<<m.batches<<','<<m.full<<','<<m.starts<<','
        <<m.aborts<<','<<m.hit_reads<<','<<m.longest<<','<<m.layers<<','<<m.max_height
        <<','<<m.ext_roots<<','<<m.flat_layers<<','<<m.distinct<<','<<m.flat_bytes
        <<','<<m.flat_joins<<','<<output.size()<<'\n';
}
void lanes_check(const vector<Record>& rec,const vector<Step>& edge,const Arena& arena,
                 int primary,const Stats& m,const string& expected) {
    ++cases;
    for(int k:{1,4}) replay(rec,edge,arena,primary,m,expected,k);
}

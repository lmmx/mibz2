// T18 (docs/journal/2026-12-08-routing-and-spelling, 18:01Z): the zero-payment Horn program in production.
// The bzip2 block parser below is copied unchanged from
// docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/strata/wikidata_strata.cpp (lines 1-123).
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <exception>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

using Byte = unsigned char;
struct Incomplete {};
struct Reader {
    const std::vector<Byte>& data;
    std::size_t bit;
    unsigned read(int k) {
        if (bit+k > 8*data.size()) throw Incomplete{};
        unsigned result=0;
        while (k) {
            const int avail=8-int(bit%8), take=std::min(k,avail);
            result=(result<<take) | ((data[bit/8]>>(avail-take)) & ((1U<<take)-1));
            k-=take;
            bit+=take;
        }
        return result;
    }
};

struct Huffman {
    std::array<int,21> first{}, count{}, base{};
    std::vector<int> syms;
    void init(const std::vector<int>& lengths) {
        for (int x:lengths) ++count.at(x);
        for (int h=1; h<=20; ++h) {
            first[h]=2*(first[h-1]+count[h-1]);
            base[h]=syms.size();
            for (int i=0; i<int(lengths.size()); ++i)
                if (lengths[i]==h) syms.push_back(i);
        }
    }
    int read(Reader& in) const {
        int code=0;
        for(int h=1; h<=20; ++h) {
            code=2*code+in.read(1);
            const int idx=code-first[h];
            if(idx>=0 && idx<count[h]) return syms[base[h]+idx];
        }
        throw std::runtime_error("invalid Huffman code");
    }
};

struct Run { int source, dest, len, symbol; };
struct Column {
    std::vector<Run> runs;
    int n=0, primary=0;
    std::uint32_t crc=0;
};

Column unpack(Reader& in) {
    Column col;
    col.crc=in.read(32);
    if(in.read(1)) throw std::runtime_error("randomized block");
    col.primary=in.read(24);
    unsigned used=in.read(16);
    std::vector<int> mtf;
    for(int g=0;g<16;++g) if((used>>(15-g))&1U) {
        unsigned mask=in.read(16);
        for(int j=0;j<16;++j) if((mask>>(15-j))&1U) mtf.push_back(16*g+j);
    }
    int alpha=mtf.size()+2, groups=in.read(3), selectors=in.read(15);
    if(groups<2 || groups>6 || !selectors) throw std::runtime_error("invalid selectors");
    std::vector<int> order(groups), which;
    for(int i=0;i<groups;++i)order[i]=i;
    for(int i=0;i<selectors;++i) {
        int pos=0;
        while(in.read(1)) ++pos;
        if(pos>=groups)throw std::runtime_error("invalid selector index");
        int g=order[pos];which.push_back(g);
        std::rotate(order.begin(),order.begin()+pos,order.begin()+pos+1);
    }
    std::vector<Huffman> huff(groups);
    for(int g=0;g<groups;++g) {
        int h=in.read(5);std::vector<int> lengths;
        for(int s=0;s<alpha;++s) {
            while(in.read(1)) h+=in.read(1)?-1:1;
            if(h<1||h>20)throw std::runtime_error("invalid code length");
            lengths.push_back(h);
        }
        huff[g].init(lengths);
    }
    std::array<int,256> counts{};
    auto append=[&](int c,int len) {
        if(len<=0)return;
        if(col.n+len>900000)throw std::runtime_error("oversized block");
        if(col.runs.empty()||col.runs.back().symbol!=c)
            col.runs.push_back({col.n,0,len,c});
        else col.runs.back().len+=len;
        counts[c]+=len;
        col.n+=len;
    };
    int zeros=0,mult=1;
    for(int index=0;;++index) {
        if(index/50>=selectors)throw std::runtime_error("missing selector");
        int s=huff[which[index/50]].read(in);
        if(s<2) {
            if(mult>900000)throw std::runtime_error("invalid zero run");
            zeros+=(s+1)*mult;mult*=2;continue;
        }
        append(mtf[0],zeros);
        zeros=0;mult=1;
        if(s==alpha-1)break;
        int j=s-1,c=mtf[j];
        std::rotate(mtf.begin(),mtf.begin()+j,mtf.begin()+j+1);
        append(c,1);
    }
    int sum=0;
    for(int& count:counts){int old=count;count=sum;sum+=old;}
    for(auto& run:col.runs){run.dest=counts[run.symbol];counts[run.symbol]+=run.len;}
    return col;
}

// ---------------------------------------------------------------------------------------------------------------
// Exchange geometry, in the conventions of rauzy_lane_packet_check.py: band i is run i of L, top = its start in L,
// bottom = C[c] + occ (its LF image), width = its length. Cut p (between rows p-1 and p) is a top cut when p is a run
// start, a bottom cut when p is a band bottom. F = T u B u {0, n}; atoms are the gaps [F_k, F_{k+1}).
// A connection runs from a bottom cut s through gaps h -> LF(h) to the first top cut t (horn_zero_payment_check.py).
#include <chrono>
#include <deque>
#include <sstream>

struct Result {
    long long n=0, r=0, F=0, facts=0, pairs=0, interior=0, sum_Be=0, sum_points=0, max_Be=0;
    long long marked=0, released_atoms=0, released_by_facts=0, released_rows=0, rounds=0, firings=0;
    long long wake_steps=0, wake_ties=0, wake_retests=0, wake_pops=0, wake_bands_left=0, wake_rows_left=0;
    bool verdict_agree=false, residual_agree=false, zero_payment=false;
    double t_build=0, t_dg=0, t_wake=0;
};

static double secs(std::chrono::steady_clock::time_point a) {
    return std::chrono::duration<double>(std::chrono::steady_clock::now()-a).count();
}

Result analyse(const std::vector<Run>& runs, int n) {
    Result R; R.n=n; R.r=runs.size();
    auto t0=std::chrono::steady_clock::now();
    const int r=runs.size();
    std::vector<int> lf(n);
    std::vector<char> top(n+1,0), bot(n+1,0);
    for (auto& b:runs) {
        for (int j=0;j<b.len;++j) lf[b.source+j]=b.dest+j;
        top[b.source]=1; bot[b.dest]=1;
    }
    top[0]=bot[0]=0;
    std::vector<int> F, fidx(n+1,-1);
    for (int p=0;p<=n;++p) if (p==0||p==n||top[p]||bot[p]) { fidx[p]=F.size(); F.push_back(p); }
    const int nF=F.size(), nA=nF-1; R.F=nF;
    // atom_of(y) for a gap that is not a cut: index k with F[k] < y < F[k+1]
    std::vector<int> atom(n+1,-1);
    for (int k=0;k<nA;++k) for (int y=F[k]+1;y<F[k+1];++y) atom[y]=k;
    std::vector<char> mark(nF,0);
    for (int k=0;k<nF;++k) { int p=F[k]; if (p==0||p==n||(top[p]&&bot[p])) { mark[k]=1; ++R.facts; } }
    // pairs: s bottom-only cut, chain to top cut t; blocker atoms of interior gaps; body points = their boundaries
    std::vector<int> ps, pt, por1, por2;                 // footprint indices of s, t, s+, t+
    std::vector<long long> body_off{0}; std::vector<int> body;  // distinct boundary points (footprint indices)
    std::vector<int> stamp_a(nA,-1), stamp_p(nF,-1);
    for (int s=1;s<n;++s) {
        if (!bot[s]||top[s]) continue;
        const int e=ps.size();
        int h=s; long long interior=0, nBe=0;
        while (true) {
            h=lf[h];
            if (top[h]) break;
            ++interior;
            const int k=atom[h]; if (k<0) throw std::runtime_error("interior gap on a cut");
            if (stamp_a[k]!=e) { stamp_a[k]=e; ++nBe;
                for (int q:{k,k+1}) if (stamp_p[q]!=e) { stamp_p[q]=e; body.push_back(q); } }
        }
        if (bot[h]) throw std::runtime_error("connection ends on a common cut");
        ps.push_back(fidx[s]); pt.push_back(fidx[h]);
        por1.push_back(fidx[s]+1); por2.push_back(fidx[h]+1);
        body_off.push_back(body.size());
        R.interior+=interior; R.sum_Be+=nBe; R.max_Be=std::max(R.max_Be,nBe);
    }
    const int P=ps.size(); R.pairs=P; R.sum_points=body.size();
    // watch lists
    std::vector<long long> woff(nF+1,0), ooff(nF+1,0);
    for (int q:body) ++woff[q+1];
    for (int e=0;e<P;++e) { ++ooff[por1[e]+1]; if (por2[e]!=por1[e]) ++ooff[por2[e]+1]; }
    for (int k=0;k<nF;++k) { woff[k+1]+=woff[k]; ooff[k+1]+=ooff[k]; }
    std::vector<int> wl(woff[nF]), ol(ooff[nF]);
    { auto wp=woff, op=ooff;
      for (int e=0;e<P;++e) {
        for (long long x=body_off[e];x<body_off[e+1];++x) wl[wp[body[x]]++]=e;
        ol[op[por1[e]]++]=e; if (por2[e]!=por1[e]) ol[op[por2[e]]++]=e; } }
    R.t_build=secs(t0);
    // Dowling-Gallier unit propagation, FIFO, so the level of a mark is its synchronous least-fixed-point round
    auto t1=std::chrono::steady_clock::now();
    std::vector<int> cnt(P), level(nF,-1); std::vector<char> orok(P,0), fired(P,0);
    for (int e=0;e<P;++e) cnt[e]=body_off[e+1]-body_off[e];
    std::vector<int> queue; queue.reserve(nF);
    for (int k=0;k<nF;++k) if (mark[k]) { level[k]=0; queue.push_back(k); }
    auto fire=[&](int e,int lv){ fired[e]=1; ++R.firings;
        for (int q:{ps[e],pt[e]}) if (!mark[q]) { mark[q]=1; level[q]=lv; queue.push_back(q); } };
    for (std::size_t head=0; head<queue.size(); ++head) {
        const int k=queue[head], lv=level[k]+1;
        for (long long x=woff[k];x<woff[k+1];++x) { int e=wl[x]; if (--cnt[e]==0 && orok[e] && !fired[e]) fire(e,lv); }
        for (long long x=ooff[k];x<ooff[k+1];++x) { int e=ol[x]; if (!orok[e]) { orok[e]=1; if (cnt[e]==0 && !fired[e]) fire(e,lv); } }
    }
    R.t_dg=secs(t1);
    for (int k=0;k<nF;++k) { R.marked+=mark[k]; R.rounds=std::max<long long>(R.rounds,level[k]); }
    std::vector<char> left_h(n,0);
    for (int k=0;k<nA;++k) {
        if (mark[k]&&mark[k+1]) { ++R.released_atoms; R.released_by_facts+=(level[k]==0&&level[k+1]==0); R.released_rows+=F[k+1]-F[k]; }
        else for (int y=F[k];y<F[k+1];++y) left_h[y]=1;
    }
    R.zero_payment = R.marked==nF;
    // T10 wake rule (wake_rule_check.closure_events), on fixed coordinates with holes
    auto t2=std::chrono::steady_clock::now();
    std::vector<int> bt(r), bb(r), bw(r); std::vector<char> alive(r,1);
    std::vector<int> te(n+1,-1), be(n+1,-1);
    for (int i=0;i<r;++i) { bt[i]=runs[i].source; bb[i]=runs[i].dest; bw[i]=runs[i].len; te[bt[i]+bw[i]]=i; be[bb[i]+bw[i]]=i; }
    std::deque<int> ready;
    for (int c=0;c<=n;++c) if (te[c]>=0 && be[c]>=0 && te[c]!=be[c]) ready.push_back(c);
    int bands=r;
    while (!ready.empty()) {
        const int c=ready.front(); ready.pop_front(); ++R.wake_pops;
        if (te[c]<0||be[c]<0||te[c]==be[c]) continue;
        const int i=te[c], j=be[c];
        int land=-1;
        if (bw[i]>bw[j]) land=bb[i]+bw[i]-bw[j]; else if (bw[j]>bw[i]) land=bt[j]+bw[j]-bw[i];
        if (land>=0 && te[land]<0 && be[land]<0) continue;          // paid: landing outside the footprint
        te[bt[i]+bw[i]]=-1; be[bb[i]+bw[i]]=-1; te[bt[j]+bw[j]]=-1; be[bb[j]+bw[j]]=-1;
        if (bw[i]>bw[j]) { bw[i]-=bw[j]; bb[j]=land; }
        else if (bw[j]>bw[i]) { bw[j]-=bw[i]; bt[i]=land; }
        else { alive[i]=0; bb[j]=bb[i]; --bands; ++R.wake_ties; }
        for (int k:{i,j}) if (alive[k]) { te[bt[k]+bw[k]]=k; be[bb[k]+bw[k]]=k; }
        ++R.wake_steps;
        for (int k:{i,j}) if (alive[k]) { ready.push_back(bt[k]+bw[k]); ready.push_back(bb[k]+bw[k]); R.wake_retests+=2; }
    }
    R.t_wake=secs(t2);
    R.wake_bands_left=bands;
    const bool done = bands==1;
    std::vector<char> left_w(n,0);
    if (!done) for (int i=0;i<r;++i) if (alive[i]) { R.wake_rows_left+=bw[i]; for (int y=bt[i];y<bt[i]+bw[i];++y) left_w[y]=1; }
    R.verdict_agree = done==R.zero_payment;
    R.residual_agree = done ? true : left_w==left_h;
    return R;
}

static void header() {
    std::cout<<"window,block,n,r,footprint,atoms,facts,pairs,interior_gaps,sum_Be,max_Be,body_points,marked,"
               "released_atoms,released_by_facts,released_rows,lfp_rounds,firings,wake_steps,wake_ties,wake_retests,wake_pops,"
               "wake_bands_left,wake_rows_left,zero_payment,verdict_agree,residual_agree,t_build,t_dg,t_wake\n";
}
static void row(const std::string& name,int number,const Result& R) {
    std::cout<<name<<','<<number<<','<<R.n<<','<<R.r<<','<<R.F<<','<<R.F-1<<','<<R.facts<<','<<R.pairs<<','
             <<R.interior<<','<<R.sum_Be<<','<<R.max_Be<<','<<R.sum_points<<','<<R.marked<<','<<R.released_atoms<<','<<R.released_by_facts<<','
             <<R.released_rows<<','<<R.rounds<<','<<R.firings<<','<<R.wake_steps<<','<<R.wake_ties<<','
             <<R.wake_retests<<','<<R.wake_pops<<','<<R.wake_bands_left<<','<<R.wake_rows_left<<','
             <<R.zero_payment<<','<<R.verdict_agree<<','<<R.residual_agree<<','
             <<R.t_build<<','<<R.t_dg<<','<<R.t_wake<<'\n';
}

// Columns given as text, one per line, symbols as characters (single-cycle columns only), for the cross-check.
static std::vector<Run> runs_of(const std::string& col) {
    std::vector<Run> runs; std::array<int,256> counts{};
    for (std::size_t x=0;x<col.size();++x) {
        int c=(unsigned char)col[x];
        if (runs.empty()||runs.back().symbol!=c) runs.push_back({int(x),0,0,c});
        ++runs.back().len; ++counts[c];
    }
    int sum=0; for (int& k:counts){int old=k;k=sum;sum+=old;}
    for (auto& b:runs){b.dest=counts[b.symbol];counts[b.symbol]+=b.len;}
    return runs;
}

int main(int argc,char** argv) {
    header();
    if (argc==2 && std::string(argv[1])=="--columns") {
        std::string line; int k=0;
        while (std::getline(std::cin,line)) if (!line.empty()) row(line,k++,analyse(runs_of(line),line.size()));
        return 0;
    }
    constexpr std::uint64_t magic=0x314159265359ULL, mask=(1ULL<<48)-1;
    for(int file=1;file<argc;++file) {
        std::ifstream stream(argv[file],std::ios::binary);
        if(!stream) return 2;
        std::vector<Byte> bytes((std::istreambuf_iterator<char>(stream)),{});
        Reader in{bytes,0};
        int nwhole=0; std::uint64_t window=0;
        try {
            while(in.bit<bytes.size()*8) {
                window=((window<<1)|in.read(1))&mask;
                if(window==magic) {
                    auto col=unpack(in);
                    const int number=nwhole++;
                    if (col.n>=65536) row(argv[file],number,analyse(col.runs,col.n));
                    window=0;
                }
            }
        } catch (Incomplete&) {}
    }
}

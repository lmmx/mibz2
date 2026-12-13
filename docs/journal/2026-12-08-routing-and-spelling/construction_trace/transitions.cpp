// Own experiment (09:41Z, 9 Dec; extends tie_zip.cpp): tie-streak exit direction from the first unequal width pair, and
// exit direction by the preceding strict direction; plus the 09:20Z certificates, survivor-reuse lags and
// greedy cross-disjoint segments, beside the 08:48Z anatomy of ties and step outcomes in right-end induction on real Wikidata blocks.
// Reuses discover.cpp (everything before `struct Grammar`) verbatim; words omitted. Usage:
//   c++ -O2 -std=c++17 -I../bwt_surface_and_output_cuts/grammar transitions.cpp -o $TMPDIR/transitions
//   git show origin/bench-data:windows/wikidata-20261019/w00.bin > $TMPDIR/w00.bin  (likewise w03, w07, w10)
//   $TMPDIR/transitions $TMPDIR/w00.bin $TMPDIR/w03.bin $TMPDIR/w07.bin $TMPDIR/w10.bin
// Output at 09:41Z: transitions.txt. "T" = top (image-order) last band wider; "B" = bottom (source-order) last band wider.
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


#include <map>
// Right-end induction trace (same loop as grammar() in discover.cpp, words omitted): per block, the T/B/E step
// sequence and the widths at each step. Prints aggregate statistics over all blocks of the given windows.
int main(int argc,char**argv){
    long long steps=0,T=0,B=0,E=0,E1=0,Eloser1=0,blocks=0,rsum=0;
    std::map<long long,long long> estreak, wE; long long trans[3][3]={{0}}; long long hist2[9][3]={{0}};
    long long phase_end_by_tie=0, phases=0, chainA=0, chainZ=0, chainNone=0; std::map<long long,long long> lag, seglen; long long cert_eq=0, cert_ne=0, cert_short=0, cert_long=0; std::map<long long,long long> certdiff; long long exitdir[3][2]={{0}}; long long dirok=0, dirbad=0, closure_after_strict=0, exits_by_len[2][2]={{0}};
    for(int f=1;f<argc;++f){
      std::ifstream src(argv[f],std::ios::binary);
      std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
      Reader in{data,0};std::uint64_t window=0;
      while(in.bit+48<data.size()*8){
        window=((window<<1)|in.read(1))&0xffffffffffffULL;
        if(window!=0x314159265359ULL) continue;
        Column c; try { c=unpack(in); } catch(...) { break; }
        if(c.n<65536) continue;
        int r=c.runs.size(); blocks++; rsum+=r;
        std::vector<int> bottom(r),width(r); std::iota(bottom.begin(),bottom.end(),0);
        auto top=bottom;
        std::stable_sort(top.begin(),top.end(),[&](int a,int b){return c.runs[a].symbol<c.runs[b].symbol;});
        BandList t(top),b(bottom);
        for(int i=0;i<r;++i) width[i]=c.runs[i].len;
        int prev=-1,prev2=-1,streak=0,lastwin=-1,lastside=-1,surv=-1; std::map<int,int> segsurv; int tieidx=0, seg=0, predicted=-1, laststrict=2, cert_dir=-1;
        for(;;){
          int a=t.last,z=b.last; if(a==z) break;
          int k; steps++;
          bool is_tie = width[a]==width[z];
          if(is_tie && prev!=2){ // streak start: width-prefix certificate along both tails
            int x=a,y=z,m=0; while(x>=0&&y>=0&&x!=y&&width[x]==width[y]&&m<100000){m++; x=t.prev[x]; y=b.prev[y];}
            predicted=m; cert_dir = (x>=0&&y>=0&&x!=y) ? (width[x]>width[y]?0:1) : -1;
          }
          if(prev==2){ if(a==surv) chainA++; else if(z==surv) chainZ++; else chainNone++; }
          if(width[a]>width[z]){k=0;T++; width[a]-=width[z]; b.remove(z); b.insert_after(z,a);}
          else if(width[a]<width[z]){k=1;B++; width[z]-=width[a]; t.remove(a); t.insert_after(a,z);}
          else {k=2;E++;
            tieidx++; int dep=-1; auto ia=segsurv.find(a); auto iz=segsurv.find(z);
            if(ia!=segsurv.end()) dep=ia->second; if(iz!=segsurv.end()) dep=std::max(dep,iz->second);
            if(dep>=0){ lag[std::min(tieidx-dep,64)]++; seglen[std::min(seg,64)]++; segsurv.clear(); seg=0; }
            seg++; segsurv[z]=tieidx; wE[std::min(width[a],64)]++; if(width[a]==1)E1++; t.remove(a); b.remove(z); b.replace(a,z); surv=z;}
          if(k!=2 && prev==2){ exitdir[laststrict][k]++; if(cert_dir>=0){ if(cert_dir==k) dirok++; else dirbad++; } exits_by_len[streak>=4][k]++; }
          if(k!=2) laststrict=k;
          if(k==2){streak++;} else { if(streak){ estreak[std::min(streak,64)]++; long long d=(long long)streak-predicted; certdiff[std::max(-3LL,std::min(d,3LL))]++; } streak=0; if(seg){seglen[std::min(seg,64)]++; seg=0;} segsurv.clear(); }
          if(prev>=0) trans[prev][k]++;
          if(prev>=0&&prev2>=0) hist2[prev2*3+prev][k]++;
          prev2=prev; prev=k;
        }
        if(streak) estreak[std::min(streak,64)]++;
      }
    }
    printf("blocks %lld, r %lld, steps %lld (%.3f r): T %.2f%%  B %.2f%%  E %.2f%% (E/r %.4f)\n",blocks,rsum,steps,(double)steps/rsum,100.*T/steps,100.*B/steps,100.*E/steps,(double)E/rsum);
    printf("ties at width 1: %.2f%% of ties\n",100.*E1/E);
    printf("tie width distribution:"); for(auto&kv:wE) if(kv.first<=8||kv.first==64) printf(" w%lld:%.1f%%",kv.first,100.*kv.second/E); printf("\n");
    long long tot=0; for(auto&kv:estreak) tot+=kv.second;
    printf("tie streaks: %lld; length distribution:",tot); for(auto&kv:estreak) if(kv.first<=8||kv.first==64) printf(" %lld:%.1f%%",kv.first,100.*kv.second/tot); printf("\n");
    const char*nm="TBE"; printf("transition matrix P(next|prev):\n");
    for(int i=0;i<3;i++){long long s=trans[i][0]+trans[i][1]+trans[i][2]; printf("  %c ->",nm[i]); for(int j=0;j<3;j++) printf(" %c %.3f",nm[j],(double)trans[i][j]/s); printf("\n");}
    long long ok1=0,ok2=0,n1=0; for(int i=0;i<3;i++){long long m=0,s=0; for(int j=0;j<3;j++){m=std::max(m,trans[i][j]);s+=trans[i][j];} ok1+=m;n1+=s;}
    for(int h=0;h<9;h++){long long m=0; for(int j=0;j<3;j++) m=std::max(m,hist2[h][j]); ok2+=m;}
    printf("step after a tie involves the tie's survivor: as top-last %lld, as bottom-last %lld, neither %lld\n",chainA,chainZ,chainNone);
    { long long tot=0,w=0; for(auto&kv:seglen){tot+=kv.second; w+=kv.first*kv.second;} printf("cross-disjoint tie segments (greedy maximal): %lld, mean length %.2f; distribution:",tot,(double)w/tot); for(auto&kv:seglen) if(kv.first<=8||kv.first==64) printf(" %lld:%.1f%%",kv.first,100.*kv.second/tot); printf("\n"); }
    { long long tot=0; for(auto&kv:lag) tot+=kv.second; printf("survivor-reuse dependencies inside streaks: %lld (%.2f%% of ties); lag distribution:",tot,100.*tot/E); for(auto&kv:lag) if(kv.first<=8||kv.first==64) printf(" %lld:%.1f%%",kv.first,100.*kv.second/tot); printf("\n"); }
    { long long tot=0; for(auto&kv:certdiff) tot+=kv.second; printf("streak length minus width-prefix certificate (clamped to +-3):"); for(auto&kv:certdiff) printf(" %+lld:%.2f%%",kv.first,100.*kv.second/tot); printf("\n"); }
    printf("tie-streak exit direction predicted by the first unequal width pair: %lld correct, %lld wrong\n",dirok,dirbad);
    printf("exit direction after a tie streak, by the strict direction before it: after T: T %.1f%% B %.1f%%; after B: T %.1f%% B %.1f%%\n",
      100.*exitdir[0][0]/(exitdir[0][0]+exitdir[0][1]),100.*exitdir[0][1]/(exitdir[0][0]+exitdir[0][1]),100.*exitdir[1][0]/(exitdir[1][0]+exitdir[1][1]),100.*exitdir[1][1]/(exitdir[1][0]+exitdir[1][1]));
    printf("raw exit counts: afterT->T %lld afterT->B %lld afterB->T %lld afterB->B %lld; return-to-previous-direction static accuracy %.1f%%, always-B %.1f%%\n",exitdir[0][0],exitdir[0][1],exitdir[1][0],exitdir[1][1],100.*(exitdir[0][0]+exitdir[1][1])/(exitdir[0][0]+exitdir[0][1]+exitdir[1][0]+exitdir[1][1]),100.*(exitdir[0][1]+exitdir[1][1])/(exitdir[0][0]+exitdir[0][1]+exitdir[1][0]+exitdir[1][1]));
    printf("exit direction by streak length: short (<4): T %.1f%%; long (>=4): T %.1f%%\n",100.*exits_by_len[0][0]/(exits_by_len[0][0]+exits_by_len[0][1]),100.*exits_by_len[1][0]/(exits_by_len[1][0]+exits_by_len[1][1]));
    printf("best static predictor accuracy: order-1 %.2f%%, order-2 %.2f%%\n",100.*ok1/n1,100.*ok2/n1);
}

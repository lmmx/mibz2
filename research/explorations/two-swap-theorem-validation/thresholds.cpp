// Independent recomputation of the two-swap shortest determining window per block, written
// from gaporder.md's text only (not gaporder.hpp / unamb.hpp). Input: bzblocks output.
// Per block prints: block n primitive near_height far_height height, where X_height = D_X + 2
// (D_X the largest qualifying weight) or 1 when nothing qualifies; height = max of the two.
// Also writes the RLE1-decoded concatenation to argv[2] for an end-to-end byte check.
#include <cstdio>
#include <cstdint>
#include <cstdlib>
#include <vector>
#include <algorithm>
#include <cassert>
using namespace std;
typedef int64_t i64;

// Does any pair of chords (with distinct endpoints) cross?  Chords are (a<b) on positions.
static bool anyCross(vector<pair<i64,i64>>& ch){
    // events: sort by left; at equal left take longer first (larger b first)
    sort(ch.begin(),ch.end(),[](auto&x,auto&y){return x.first!=y.first? x.first<y.first : x.second>y.second;});
    vector<i64> st; // stack of right endpoints
    for(auto&c:ch){
        while(!st.empty() && st.back()<=c.first) st.pop_back();   // closed at or before this opening
        if(!st.empty() && c.second>st.back()) return true;          // opens inside innermost, ends beyond it
        st.push_back(c.second);
    }
    return false;
}
// Laminarity of the popped stack: when popping st.back()<=c.first we only pop the top; an
// entry below the top that ends earlier than the top would itself have been a crossing,
// detected at the time the top was pushed. Hence the stack is nested and the test is exact.

int main(int argc,char**argv){
    FILE*f=fopen(argv[1],"rb"); FILE*raw=fopen(argv[2],"wb");
    printf("block\tn\tprimitive\tnear_height\tfar_height\theight\n");
    for(int blk=0;;blk++){
        uint32_t hdr[2]; if(fread(hdr,4,2,f)!=2)break;
        i64 n=hdr[0],orig=hdr[1]; vector<uint8_t>L(n); if((i64)fread(L.data(),1,n,f)!=n)return 2;
        vector<i64>C(257,0); for(auto x:L)C[x+1]++; for(int i=0;i<256;i++)C[i+1]+=C[i];
        vector<i64>LF(n); {vector<i64>occ(C.begin(),C.end()-1); for(i64 i=0;i<n;i++)LF[i]=occ[L[i]]++;}
        // text and positions
        vector<uint8_t>T(n); vector<i64>pos(n,-1); i64 r=orig; bool prim=true;
        for(i64 k=n-1;k>=0;k--){ if(pos[r]!=-1){prim=false;break;} pos[r]=(k+1)%n; T[k]=L[r]; r=LF[r]; }
        // row r is the rotation whose last char is L[r]; row orig starts at text position 0.
        if(prim && r!=orig) prim=false;
        if(prim){ for(i64 i=0;i<n;i++) if(pos[i]<0){prim=false;break;} }
        // fix: we assigned pos[r]=(k+1)%n for the row whose L is T[k], i.e. rotation starting at k+1.
        // RLE1 decode of T for an end-to-end check
        {vector<uint8_t>o;o.reserve(n*2);i64 i=0;while(i<n){uint8_t c=T[i];int run=1;o.push_back(c);i++;
            while(i<n&&run<4&&T[i]==c){o.push_back(c);i++;run++;}
            if(run==4){ if(i>=n){fprintf(stderr,"bad rle1\n");return 3;} for(int t=0;t<T[i];t++)o.push_back(c); i++; }}
         fwrite(o.data(),1,o.size(),raw);}
        if(!prim){printf("%d\t%lld\t0\t-\t-\t-\n",blk,(long long)n);continue;}
        // check: row orig starts at position 0
        if(pos[orig]!=0){fprintf(stderr,"pos mismatch\n");return 4;}
        vector<i64>rank(n); for(i64 i=0;i<n;i++)rank[pos[i]]=i;
        // cyclic Kasai: h[i] = lcp(rotation at row i, row i+1), i<n-1
        vector<i64>h(n>0?n-1:0,0); i64 q=0;
        for(i64 p=0;p<n;p++){ i64 rk=rank[p]; if(rk==n-1){q=0;continue;} i64 p2=pos[rk+1];
            while(q<n && T[(p+q)%n]==T[(p2+q)%n])q++; h[rk]=q; if(q>0)q--; }
        // spot check a few lcps directly
        for(i64 t=0;t<n-1 && t<2000;t+=97){i64 a=pos[t],b=pos[t+1],z=0;while(z<n&&T[(a+z)%n]==T[(b+z)%n])z++; if(z!=h[t]){fprintf(stderr,"kasai\n");return 5;}}
        // far: disjoint run-boundary pairs whose chords strictly alternate
        i64 hmax=0; for(auto x:h)hmax=max(hmax,x);
        auto chordsAt=[&](i64 w){vector<pair<i64,i64>>ch; for(i64 i=0;i+1<n;i++) if(L[i]!=L[i+1]&&h[i]>=w){i64 a=pos[i],b=pos[i+1]; if(a>b)swap(a,b); ch.push_back({a,b});} return ch;};
        i64 farD=-1; { i64 lo=0,hi=hmax; auto c0=chordsAt(0); if(anyCross(c0)){ while(lo<hi){i64 mid=(lo+hi+1)/2; auto c=chordsAt(mid); if(anyCross(c))lo=mid; else hi=mid-1;} farD=lo; } }
        // near: triples i,i+1,i+2; simulate both orders exactly on the 3 marked ranks
        i64 nearD=-1;
        for(i64 i=0;i+2<n;i++){
            uint8_t a=L[i],b=L[i+1],c=L[i+2]; if(a==c)continue;
            i64 w=min(h[i],h[i+1]); if(w<=nearD)continue;
            // order of the three ranks along LF (pos decreasing cyclically): succ = next marked
            i64 R[3]={i,i+1,i+2}; i64 P[3]={pos[i],pos[i+1],pos[i+2]};
            // LF moves pos -> pos-1. Next marked after u following LF: the marked v minimizing (P[u]-P[v]) mod n, v!=u
            int succ[3]; for(int u=0;u<3;u++){i64 best=n+1;int bv=-1;for(int v=0;v<3;v++)if(v!=u){i64 d=((P[u]-P[v])%n+n)%n; if(d<best){best=d;bv=v;}} succ[u]=bv;}
            (void)R;
            auto oneCycle=[&](const int sig[3]){ // node u now carries the original image of sig[u]
                int m[3]; for(int u=0;u<3;u++) m[u]=succ[sig[u]]; int x=0,len=0; do{x=m[x];len++;}while(x!=0&&len<4); return x==0&&len==3; };
            bool ok=false;
            if(a!=b){ int sig[3]={1,2,0}; if(oneCycle(sig))ok=true; }   // swap(i,i+1) then (i+1,i+2): i<-LF(i+1), i+1<-LF(i+2), i+2<-LF(i)
            if(!ok && b!=c){ int sig[3]={2,0,1}; if(oneCycle(sig))ok=true; } // swap(i+1,i+2) then (i,i+1)
            if(ok) nearD=w;
        }
        auto H=[](i64 D){return D<0?(i64)1:D+2;};
        printf("%d\t%lld\t1\t%lld\t%lld\t%lld\n",blk,(long long)n,(long long)H(nearD),(long long)H(farD),(long long)max(H(nearD),H(farD)));
        fflush(stdout);
    }
    fclose(raw); return 0;
}

#pragma once
#include "layers.hpp"
namespace records{
using U=uint32_t;
using W=uint64_t;
struct Stats{
    int transfers=0,bulk=0,zero=0,unit=0,longer=0,maxq=0;
    int overflow=0,depth=1;
    W cells=0,moves=0,clock=0;
    void add(int d,int q,int r){
        transfers+=q;bulk+=q>0;zero+=q==0;unit+=q==1;longer+=q>8;maxq=std::max(maxq,q);
        overflow+=d>=16;depth=std::max(depth,d+1);
        cells+=((q+7)/8)*8;moves+=r;clock+=d+1;
    }
};
constexpr U tag=0xff000000u;
struct Result{
    vector<U> answer;
    Stats z;
    void use(U&v,int i,U&end,U w){
        answer[i]=end-v;end+=w;
        v=(v&tag)+end;
    }
};
inline U init(int j){return 0u-(U(j)<<24);}
struct Shift:Result{
    [[gnu::noipa]] void run(const Raw&r,int m){
        U a[256],end=0;int n=r.rank.size();
        for(int j=0;j<m;j++)a[j]=init(j);
        for(int i=0;i<n;i++){
            int k=r.rank[i];U w=a[k];
            std::memmove(a+1,a,k*sizeof(U));use(w,i,end,r.width[i]);a[0]=w;
        }
    }
};
struct Sweep:Result{
    static constexpr int stride=256,mask=stride-1;
    U area[257][stride+8]={};
    int h[256],bias[257];
    U load(int j,int i)const{return area[j][i&mask];}
    void set(int j,int i,U x){area[j][i&mask]=x;}
    void carry(int d,int t,int u,int q){
        if(!q)return;
        int i=t&mask,j=u&mask;
        while(q){
            int k=std::min({q,stride-i,stride-j});
            std::memcpy(&area[d+1][j],&area[d][i],k*sizeof(U));
            q-=k;i=(i+k)&mask;j=(j+k)&mask;
        }
    }
    template<bool audit>[[gnu::noipa]] void run(const Raw&r,int m){
        U end=0;
        std::fill_n(h,m,m);std::fill_n(bias,m+1,m);
        int n=r.rank.size();
        for(int j=0;j<m;j++)set(0,m-j-1,init(j));
        for(int i=0;i<n;i++){
            int k=r.rank[i],d=0;
            while(h[d]<=k){++h[d];++bias[d];d++;}
            int a=h[d],q=a-k-1;
            if constexpr(audit)z.add(d,q,k);
            U v=load(d,bias[d]-1-k);
            carry(d,bias[d]-a,bias[d+1]-a,q);
            h[d]=k+1;++bias[d];
            use(v,i,end,r.width[i]);set(0,bias[0]-1,v);
        }
    }
};
// Each interval between claims is independently generated without letter
// identifiers. Group by following the original time edges; use only one
// initial alphabet index on each chain. Recover the full encoded psi by
// the first difference of its displacement, including the boundary jumps.
struct Integrate{
    vector<U> difference;
    VI perm;
    Bytes letters;
    int seams=0,ends=0;
    void build(const Raw&r,const Outputs&o,int m,const Bytes&alpha){
        int n=r.rank.size();VI next(n+m,-1),start(n+1);
        for(int i=0;i<n;i++){
            int j=o.hit[i]+m;assert(j<i+m&&next[j]<0);
            next[j]=i;start[i+1]=start[i]+r.width[i];
        }
        difference.resize(r.n);int f=0;U last=0;
        for(int j=0;j<m;j++){
            int i=next[m-1-j];
            if(i<0)continue;
            int end=0;
            U high=U(alpha[j])<<24;
            while(i>=0){
                U change=U(start[i]-end);
                if(!end){change+=high-last;seams++;}
                difference[f]=change;f+=r.width[i];
                end=start[i+1];i=next[i+m];
                ends++;
            }
            last=high+end;
        }
        assert(f==r.n&&ends==n);
        U s=0;perm.resize(r.n);letters.resize(r.n);
        for(int i=0;i<r.n;i++){
            s+=difference[i];U code=s+i;
            perm[i]=int(code&~tag);letters[i]=Byte(code>>24);
        }
    }
};
} // records

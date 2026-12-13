// Structural experiment for primitive columns. No dense LF, Open table or
// charged performance claims. The independent dense byte/CRC oracle runs last.
#include "bzip_column.hpp"
#ifdef NDEBUG
#error "keep assertions enabled"
#endif
#include <array>
#include <cstdlib>
#include <cstring>
#include <numeric>
using namespace std;

struct Piece { int src,end,delta,symbol; int begin=0,limit=0; bool child=false,entry=false; };
struct Bucket { uint64_t bits=0; int prefix=0; };
struct Jump { int end,delta,start,bytes,seam,back; bool terminal; };
struct Word { int offset,length; };

#include "after.hpp"

void test(const Column& c, int block, int sep){
    array<int,257> counts{};
    for(auto r:c.runs)counts[r.symbol+1]+=r.len;
    partial_sum(counts.begin(),counts.end(),counts.begin());
    int first=counts[sep],last=counts[sep+1],m=last-first;
    if(!m)return;
    vector<Piece> a;
    array<int,257> cursor{};
    for(auto r:c.runs){
        int p=r.source,z=p+r.len;
        while(p<z){
            int q=min(z,p<first?first:p<last?last:c.n);
            a.push_back({p,q,r.dest-r.source,r.symbol});
            ++cursor[r.symbol+1];p=q;
        }
    }
    int n=int(a.size());
    // Stable byte scatter, then a single merge by image start.
    partial_sum(cursor.begin(),cursor.end(),cursor.begin());
    vector<int> order(n);
    for(int i=0;i<n;i++)order[cursor[a[i].symbol]++]=i;
    int l=0,unary=0,ones=0,entries=0;
    for(int i=0;i<n;i++){
        auto& v=a[i];
        if(v.src>=first && v.src<last){
            v.entry=true;
            while(l<n && a[order[l]].src+a[order[l]].delta<v.end){
                assert(a[order[l]].symbol==sep);++l;
            }
        }else{
            // F intervals with start before v.src already consumed. The
            // contained ones cover v iff every incoming piece is unary.
            int cover=0;
            v.begin=v.limit=l;
            while(l<n){
                auto& b=a[order[l]];
                if(b.src+b.delta>=v.end)break;
                assert(b.src+b.delta>=v.src && b.symbol!=sep);
                ++l;
                if(b.end+b.delta>v.end)break;
                b.child=true;v.limit=l;cover+=b.end-b.src;
                ++unary;ones+=b.end-b.src==1;
            }
            v.entry=cover<v.end-v.src;
        }
        entries+=v.entry;
    }
    assert(l==n);
    vector<Bucket> heads((c.n+63)/64);
    for(auto& v:a)if(v.entry)heads[v.src/64].bits|=1ull<<(v.src%64);
    int k=0;
    for(auto &h:heads){h.prefix=k;k+=__builtin_popcountll(h.bits);}
    assert(k==entries);
    auto locate=[&](int x){
        auto h=heads.at(x/64);
        return h.prefix+__builtin_popcountll(h.bits & (~0ull>>(63-x%64)))-1;
    };
    vector<Jump> jump(entries);
    string word,pool;
    int leaves=0,visited=0,maxjump=0;
    // Each root is a terminal or a branch. Its byte is the first character
    // of the forward segment. Descending one child appends one byte.
    auto grow=[&](auto& self,int i,int shift,bool terminal,int seam,int back)->void{
        auto& v=a[i];
        ++visited;
        shift+=v.delta;
        if(v.src<=c.primary && c.primary<v.end) {
            assert(seam<0);seam=c.primary;back=0;
        }
        word+=char(v.symbol);
        int start=int(pool.size()),height=int(word.size());
        maxjump=max(maxjump,height);
        if(v.entry){
            int j=locate(v.src);
            jump.at(j)={v.end,shift,start,height,seam,back,terminal};
        }
        if(v.begin==v.limit){
            assert(v.entry);pool.append(word);++leaves;
        }
        for(int j=v.begin;j<v.limit;j++){
            const auto& b=a[order[j]];
            int t=seam-b.delta;
            if(seam<0 || t<b.src || t>=b.end)t=-1;
            self(self,order[j],shift,terminal,t,t<0?-1:back+1);
        }
        word.pop_back();
    };
    for(int i=0;i<n;i++)if(!a[i].child)grow(grow,i,0,a[i].symbol==sep,-1,-1);
    assert(visited==n && word.empty());
    size_t treeBytes=a.size()*sizeof(Piece)+order.size()*sizeof(int);
    size_t chartBytes=jump.size()*sizeof(Jump)+heads.size()*sizeof(Bucket);
    size_t poolBytes=pool.size(),buildBytes=treeBytes+chartBytes+poolBytes+maxjump;
    // The DFS no longer needs the forest. The shared pool becomes the prefix of the dictionary.
    vector<Piece>().swap(a);vector<int>().swap(order);
    vector<uint32_t> edges(m,~0u);
    int bits=1;while((1<<bits)<m)++bits;
    After after(sep);
    vector<Word> spells; // raw spellings maintained only for the comparison reader
    string store=std::move(pool),stack(c.n,'\0');
    int direct=0,directBytes=0,directVisits=0,totalBytes=0;
    int short_mass=0,steps=0,raw=0,lookups=0,unit=0,peak=0,mark=-1,back=-1,maxdepth=0;
    auto dfs=[&](auto& self,int x,int stop,int root,int bytes,int depth)->void{
        ++lookups;maxdepth=max(maxdepth,depth);
        int i=locate(x);
        while(x<stop){
            const auto &j=jump.at(i);
            int width=min(stop,j.end)-x;
            assert(width>0);
            ++steps;raw+=j.bytes;unit+=width==1;
            if(x<=j.seam&&j.seam<x+width){
                assert(mark<0);mark=root+(j.seam-x);back=bytes+j.back;
            }
            int len=bytes+j.bytes;
            assert(len<=c.n && j.start+j.bytes<=int(poolBytes));
            peak=max(peak,len);
            char* ptr=stack.data()+c.n-len;
            if(bytes || !j.terminal)memcpy(ptr,store.data()+j.start,j.bytes);
            int dest=x+j.delta;
            if(j.terminal){
                assert(first<=dest && dest+width<=last);
                uint32_t id=spells.size();
                assert(id<(1u<<(31-bits)));
                totalBytes+=len;
                after.make(bytes?ptr:store.data()+j.start,len,dest-first,root,width,mark,back);
                if(!bytes) {
                    ++direct;directBytes+=len;directVisits+=width;
                    spells.push_back({j.start,len});
                }else {
                    spells.push_back({int(store.size()),len});
                    store.append(ptr,len);
                }
                short_mass+=(len<=16)*width;
                for(int t=0;t<width;t++){
                    assert(edges.at(dest-first+t)==~0u);
                    edges[dest-first+t]=(id<<bits)|(root+t);
                }
            }else self(self,dest,dest+width,root,len,depth+1);
            x+=width;root+=width;++i;
        }
    };
    dfs(dfs,first,last,0,0,1);
    assert(mark>=0 && 0<=back && back<c.n);
    assert(after.start==mark);
    auto final=after.consume(edges,bits,c.crc);
    // Separate raw reader for comparison. No such array in After.
    // Start at the delimiter back bytes after the primary. The last word wraps.
    string output(c.n,'\0');int row=mark,at=back;
    for(int j=0;j<m;j++){
        assert(j==0 || row!=mark);
        auto e=edges.at(row);auto w=spells.at(e>>bits);
        int p=min(w.length,c.n-at);
        memcpy(&output[at],store.data()+w.offset,p);
        at+=p;if(at==c.n)at=0;
        if(p<w.length){assert(j==m-1);memcpy(&output[at],store.data()+w.offset+p,w.length-p);at+=w.length-p;}
        row=e&((1<<bits)-1);
    }
    assert(row==mark && at==back);

    // Independent dense oracle outside the candidate. Byte equality and CRC.
    vector<int> psi(c.n);
    vector<Byte> out(c.n);
    for(auto r:c.runs)for(int i=0;i<r.len;i++){
        psi[r.dest+i]=r.source+i;out[r.dest+i]=Byte(r.symbol);
    }
    int p=c.primary,previous=-1,streak=0;size_t decoded=0;
    for(int i=0;i<c.n;i++){
        assert((!i||p!=c.primary)&&Byte(output[i])==out[p]);int val=out[p];p=psi[p];
        if(streak==4) {
            for(int j=0;j<val;j++)assert(Byte(final.at(decoded++))==previous);
            streak=0;previous=-1;
        } else {
            assert(Byte(final.at(decoded++))==val);
            streak=previous==val?streak+1:1;previous=val;
        }
    }
    assert(p==c.primary && streak!=4 && decoded==final.size());
    cout<<block<<","<<c.crc<<","<<sep<<","<<c.n<<","<<m<<","<<n<<","<<unary<<","<<ones<<","<<entries<<","<<leaves<<","<<poolBytes<<","<<steps<<","<<raw<<","<<unit<<","<<lookups<<","<<spells.size()<<","<<totalBytes<<","<<short_mass<<","<<maxjump<<","<<maxdepth<<","<<peak<<','<<direct<<','<<directBytes<<','<<directVisits<<','<<treeBytes<<','<<chartBytes<<','<<buildBytes<<','<<store.size()<<','<<final.size()<<','<<after.singletons.size()<<','<<after.checks<<','<<after.counted<<','<<after.rawBytes<<','<<after.pool.size()<<','<<after.changed<<"\n";
}
int main(int argc,char** argv){
    int b=0;
    cout<<"block,crc,sep,n,m,r,unary,ones,entries,leaf_count,pool_bytes,steps,raw,unit,lookups,terminals,bytes,short_mass,maxjump,maxdepth,peak,direct,direct_bytes,direct_visits,tree_bytes,chart_bytes,build_bytes,store,decoded,singleton_edges,guard_steps,delimiter_counts,compile_input,compiled_bytes,changed\n";
    for(int i=1;i<argc;++i){
        ifstream src(argv[i],ios::binary);assert(src);
        vector<Byte> data((istreambuf_iterator<char>(src)),{});
        Reader in{data,0};uint64_t win=0;
        while(in.bit+48<data.size()*8){
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if(win!=0x314159265359ULL)continue;
            Column c;try{c=unpack(in);}catch(Incomplete&){break;}win=0;
            if(c.n>=65536){for(int ch:{58,44})test(c,b,ch);checked_bytes(c);++b;}
        }
    }
    return !b;
}

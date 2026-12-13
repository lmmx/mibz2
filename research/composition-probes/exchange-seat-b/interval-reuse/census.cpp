// Dense oracle for structural counts only. No build or hardware timing.
#include "bzip_column.hpp"
#include <algorithm>
#include <climits>
#include <numeric>

static void census(const Column& c, int block) {
    const int n=c.n;
    std::vector<int> psi(n),cell(n),order(n),heads;
    for(const auto& run:c.runs) {
        heads.push_back(run.source);
        for(int i=0;i<run.len;++i) {
            psi[run.dest+i]=run.source+i;
            cell[run.dest+i]=run.source;
        }
    }
    std::vector<int> inverse_order(n,-1);
    int x=c.primary;
    for(int j=0;j<n;++j) {
        if(inverse_order[x]>=0) std::abort();
        inverse_order[x]=j;
        order[j]=x;
        x=psi[x];
    }
    if(x!=c.primary) std::abort();
    std::vector<unsigned char> boundary(n);
    for(int h:heads) boundary[inverse_order[h]]=1;
    // H_p is the union of p successive LF images of L-run starts.
    // In forward text order these are the p positions immediately before a marked head.
    std::vector<int> next_head(n);
    int nearest=n+int(std::find(boundary.begin(),boundary.end(),1)-boundary.begin());
    for(int j=n-1;j>=0;--j) {
        next_head[j]=nearest-j;
        if(boundary[j]) nearest=j;
    }
    for(int p:{1,2,4,8,16,32}) {
        int pieces=0;
        std::vector<int> id(n);
        for(int q=0;q<n;++q) {
            if(next_head[inverse_order[q]]<=p) ++pieces;
            id[q]=pieces-1;
        }
        if(id[0]!=0) std::abort();
        if(p==1) {
            for(int q=1;q<n;++q)
                if((id[q]!=id[q-1])!=(cell[q]!=cell[q-1])) std::abort();
        }
        std::vector<int> first(pieces,-1),last(pieces,-1);
        int reads=0, prev=-1, hits=0, unique=0;
        for(int j=0;j<n;j+=p) {
            int key=id[order[j]];
            hits+=key==prev;
            prev=key;
            if(first[key]<0) {first[key]=reads; ++unique;}
            last[key]=reads++;
        }
        // Number held between two successive requests when each distinct
        // record must be fetched just once. Single-use records can be streamed.
        std::vector<int> delta(reads+1);
        for(int i=0;i<pieces;++i) if(first[i]>=0 && last[i]>first[i]) {
            ++delta[first[i]];
            --delta[last[i]];
        }
        int live=0, peak=0;
        for(int d:delta) {live+=d;peak=std::max(peak,live);}
        std::cout<<block<<','<<c.crc<<','<<p<<','<<n<<','<<heads.size()<<','<<pieces
                 <<','<<reads<<','<<hits<<','<<unique<<','<<peak<<'\n';
    }
}

int main(int argc,char** argv) {
    std::cout<<"block,crc,p,n,r,pieces,reads,repeat_hits,distinct,peak_live\n";
    int blocks=0;
    for(int f=1;f<argc;++f) {
        std::ifstream file(argv[f],std::ios::binary);
        if(!file) return 2;
        std::vector<Byte> data((std::istreambuf_iterator<char>(file)),{});
        Reader in{data,0}; std::uint64_t bits=0;
        while(in.bit+48<data.size()*8) {
            bits=((bits<<1)|in.read(1))&0xffffffffffffULL;
            if(bits!=0x314159265359ULL) continue;
            Column c;
            try { c=unpack(in); } catch(Incomplete&) { break; }
            bits=0;
            if(c.n>=65536) {checked_bytes(c); census(c,blocks++);}
        }
    }
    return blocks==233?0:1;
}

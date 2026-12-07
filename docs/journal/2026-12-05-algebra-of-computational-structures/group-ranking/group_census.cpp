// Count exact route-free fragment assembly. No timings are reported.
// Link with assembly-checks/assembly_open_census.cpp's original_column/rle1.
// The offline recorder may walk dense FL; Assembly receives only wiring events,
// actual word lengths, and the native sixteen retained-rank anchors.
#include <algorithm>
#include <array>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <iterator>
#include <limits>
#include <map>
#include <memory>
#include <numeric>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

namespace fs = std::filesystem;
using U8 = std::uint8_t;
using U32 = std::uint32_t;
using U64 = std::uint64_t;
using Bytes = std::vector<unsigned char>;
constexpr U32 none = std::numeric_limits<U32>::max();
constexpr U32 K = 16, page_chunks = 256;
Bytes original_column(const fs::path &, int, int);
Bytes rle1(const Bytes &);
static void need(bool b, const char *s) { if (!b) throw std::runtime_error(s); }

static U32 block_crc(const Bytes &out) {
    static const auto table = [] {
        std::array<U32,256> t{};
        for (U32 b=0; b<256; ++b) {
            U32 c=b<<24;
            for (int k=0;k<8;++k) c=(c<<1)^((c&0x80000000u)?0x04c11db7u:0);
            t[b]=c;
        }
        return t;
    }();
    U32 c=none;
    for (U8 b:out) c=(c<<8)^table[(c>>24)^b];
    return ~c;
}

static Bytes expand_rle(const Bytes &stage) {
    Bytes out;
    unsigned run=0,last=0;
    for (U8 b:stage) {
        if (run==4) { out.insert(out.end(),4+b,last);run=0; }
        else if (!run || last==b) { last=b;++run; }
        else { out.insert(out.end(),run,last);last=b;run=1; }
    }
    need(run!=4,"unfinished RLE1 run");
    out.insert(out.end(),run,last);
    return out;
}

struct Prior { U32 n,m,words; };
struct Event { U32 src,dst,code; };
static_assert(sizeof(Event)==12);
struct Recording {
    U32 m,mark;
    std::array<U32,K> anchors;
    std::vector<std::string> words;
    std::vector<Event> events;
};

// Reference extraction, not an acquisition step and not charged as one.
static Recording record(const Bytes &last,U32 primary,const Bytes &text,Prior p) {
    U32 n=last.size();
    need(n && n==p.n && n==text.size() && primary<n,"bad recorded extent");
    Bytes retained(n);
    for (U32 a=0,b;a<n;a=b) {
        for (b=a+1;b<n && last[b]==last[a];++b) {}
        if (b-a<=16) std::fill(retained.begin()+a,retained.begin()+b,1);
    }
    retained[primary]=1;
    std::vector<U32> rank(n);
    std::exclusive_scan(retained.begin(),retained.end(),rank.begin(),U32{0});
    U32 m=rank.back()+retained.back();
    need(m==p.m && m>=K,"wrong retained count");
    Recording r;
    r.m=m;r.mark=rank[primary];
    for (U32 k=0;k<K;++k) r.anchors[k]=(r.mark+U64(k)*m/K)%m;
    std::array<U32,256> frequency{},cursor{};
    for (U8 b:last) ++frequency[b];
    std::exclusive_scan(frequency.begin(),frequency.end(),cursor.begin(),U32{0});
    std::vector<U32> fl(n);
    for (U32 i=0;i<n;++i) fl[cursor[last[i]]++]=i;
    std::vector<Event> by_dest(m,{none,none,none});
    std::map<std::string,U32> dict;
    std::string word;
    U32 row=primary,source=r.mark;
    for (U32 i=0;i<n;++i) {
        row=fl[row];
        need(last[row]==text[i] && (row==primary)==(i+1==n),"not a full marked lap");
        word+=static_cast<char>(last[row]);
        if (!retained[row]) continue;
        U32 code=dict.emplace(word,dict.size()).first->second;
        U32 dst=rank[row];
        need(by_dest[dst].code==none,"repeated destination");
        by_dest[dst]={source,dst,code};
        source=dst;word.clear();
    }
    need(word.empty() && source==r.mark && dict.size()==p.words,"recorded dictionary differs");
    r.words.resize(dict.size());
    for (const auto &[s,id]:dict) r.words[id]=s;
    std::array<std::vector<Event>,256> buckets;
    for (U32 i=0;i<n;++i) if (retained[i]) {
        Event e=by_dest[rank[i]];
        need(e.code!=none && static_cast<U8>(r.words[e.code].back())==last[i],"bad terminal bucket");
        buckets[last[i]].push_back(e);
    }
    r.events.reserve(m);
    for (const auto &b:buckets) r.events.insert(r.events.end(),b.begin(),b.end());
    need(r.events.size()==m,"incomplete record");
    return r;
}

struct Endpoint { U32 mate,chunk; };
struct Header { U32 prev,next,lo,count,weight; };
static_assert(sizeof(Endpoint)==8 && sizeof(Header)==20);
static_assert(sizeof(void*)==8,"directory accounting assumes 64-bit pointers");
struct Counters {
    U64 endpoint_init=0,endpoint_read=0,mate_write=0,chunk_write=0;
    U64 header_read=0,header_write=0,neighbor_write=0,free_read=0,free_write=0;
    U64 directory_read=0,directory_write=0,code_init=0,code_move=0;
    U64 length_read=0,anchor_divisions=0;
    U64 allocations=0,reuses=0,merges=0,moved=0,links=0;
    U64 births=0,unary=0,binary=0;
};

// The counted indexed-RAM implementation uses fixed 256-chunk pages and
// uninitialized payload storage. Directory storage is reserved once, and
// actual page pointers are written only when a page is allocated. Shadow
// occurrence IDs, live bits and move counts below are checker-only diagnostics.
template<U32 C> class Arena {
public:
    struct Storage { Header h; std::array<U32,C> code; };
    static_assert(sizeof(Storage)==20+4*C);
    std::vector<std::unique_ptr<Storage[]>> pages;
    std::vector<std::array<U32,C>> shadow;
    std::vector<U8> moved,alive;
    Counters &c;
    U32 free_head=none,highwater=0,live=0,peak=0;
    U64 directory_capacity;
    explicit Arena(U32 m,Counters &count):moved(m),c(count) {
        const U32 maxpages=(m+page_chunks-1)/page_chunks;
        pages.reserve(maxpages);
        directory_capacity=8*U64(pages.capacity());
    }
    Storage &raw(U32 id) { need(id<highwater,"arena index");return pages[id/page_chunks][id%page_chunks]; }
    const Storage &raw(U32 id) const { need(id<highwater,"arena index");return pages[id/page_chunks][id%page_chunks]; }
    Storage &address(U32 id) { c.directory_read+=8;return raw(id); }
    Header load(U32 id) { c.header_read+=20;return address(id).h; }
    void store(U32 id,Header h) { c.header_write+=20;address(id).h=h; }
    void next(U32 id,U32 value) { c.neighbor_write+=4;++c.links;address(id).h.next=value; }
    void prev(U32 id,U32 value) { c.neighbor_write+=4;++c.links;address(id).h.prev=value; }
    U32 create(U32 code,U32 occurrence,U32 length,U32 prev=none,U32 next=none) {
        U32 id;
        ++c.allocations;
        if (free_head!=none) {
            id=free_head;c.free_read+=4;free_head=address(id).h.next;++c.reuses;
            need(!alive[id],"live reused chunk");alive[id]=1;
        } else {
            id=highwater++;
            if (id%page_chunks==0) {
                pages.emplace_back(new Storage[page_chunks]);c.directory_write+=8;
            }
            shadow.emplace_back();alive.push_back(1);
        }
        ++live;peak=std::max(peak,live);
        store(id,{prev,next,0,1,length});
        address(id).code[0]=code;c.code_init+=4;
        shadow[id][0]=occurrence;
        return id;
    }
    void retire(U32 id) {
        need(alive[id],"double free");alive[id]=0;--live;
        c.free_write+=4;address(id).h.next=free_head;free_head=id;
    }
    void add(U32 id,Header &h,U32 code,U32 occurrence,U32 length,bool front) {
        need(h.count<C,"full insertion");
        if (front) h.lo=(h.lo+C-1)%C;
        U32 pos=front?h.lo:(h.lo+h.count)%C;
        address(id).code[pos]=code;c.code_init+=4;shadow[id][pos]=occurrence;
        ++h.count;h.weight+=length;
    }
    // Each consolidation obtains two page pointers once, then copies exactly
    // the live source members. Source/destination occupancy is in local headers.
    void move_front(U32 from,const Header &a,U32 to,Header &b) {
        auto &src=address(from);auto &dst=address(to);
        U32 newlo=(b.lo+C-a.count)%C;
        for (U32 i=0;i<a.count;++i) {
            U32 si=(a.lo+i)%C,di=(newlo+i)%C;
            dst.code[di]=src.code[si];shadow[to][di]=shadow[from][si];
            ++moved[shadow[from][si]];
        }
        c.moved+=a.count;c.code_move+=8*U64(a.count);
        b.lo=newlo;b.count+=a.count;b.weight+=a.weight;
    }
    void move_back(U32 from,const Header &b,U32 to,Header &a) {
        auto &src=address(from);auto &dst=address(to);
        for (U32 i=0;i<b.count;++i) {
            U32 si=(b.lo+i)%C,di=(a.lo+a.count+i)%C;
            dst.code[di]=src.code[si];shadow[to][di]=shadow[from][si];
            ++moved[shadow[from][si]];
        }
        c.moved+=b.count;c.code_move+=8*U64(b.count);
        a.count+=b.count;a.weight+=b.weight;
    }
};

template<U32 C> class Assembly {
public:
    const U32 m,mark;
    const std::array<U32,K> anchors;
    Counters c;
    std::unique_ptr<Endpoint[]> ep;
    Arena<C> arena;
    U64 forward_adj=0,reverse_adj=0;
    U32 old_src=none,old_dst=none;
    int span_direction=0;
    Assembly(U32 rows,std::array<U32,K> cuts):m(rows),mark(cuts[0]),anchors(cuts),ep(new Endpoint[m+K]),arena(m,c) {
        for (U32 k=0;k<K;++k) need(anchors[k]==(mark+U64(k)*m/K)%m,"not native anchors");
        for (U32 i=0;i<m+K;++i) ep[i]={i,none};
        c.endpoint_init=8*U64(m+K);
    }
    // One variable integer division per event; /16 below is a fixed shift.
    // No per-word cut bitset or uncharged destination-to-cut gather is used.
    U32 split(U32 v) {
        U32 d=v>=mark?v-mark:v+(m-mark);
        U32 k=(U64(K)*(d+1)-1)/m;
        ++c.anchor_divisions;
        return U64(k)*m/K==d?m+k:v;
    }
    void chunk(U32 endpoint,U32 id) {
        // Caller proves this endpoint's first/last chunk actually changes.
        need(ep[endpoint].chunk!=id,"redundant endpoint chunk update");
        ep[endpoint].chunk=id;c.chunk_write+=4;
    }
    void insert(Event e,U32 occurrence,U32 length) {
        need(e.src<m && e.dst<m && length>0,"bad event");
        U32 u=e.src,v=split(e.dst);
        if (old_src!=none) {
            bool f=old_dst==u,r=v==old_src;
            need(!(f&&r),"two-cycle outside full-lap scope");
            if (f||r) {
                int d=f?1:-1;
                need(span_direction==0 || span_direction==d,"wire interval direction flipped");
                span_direction=d;forward_adj+=f;reverse_adj+=r;
            } else span_direction=0;
        }
        old_src=u;old_dst=v;
        Endpoint left=ep[u],right=ep[v];c.endpoint_read+=16;
        U32 h=left.mate,t=right.mate;
        need(h!=v && t!=u && u!=v,"uncut cycle in full-lap census");
        bool has_left=left.chunk!=none,has_right=right.chunk!=none;
        need(has_left || h==u,"bad left isolate");need(has_right || t==v,"bad right isolate");
        c.length_read+=1+(length>16?8:0);
        if (has_left) {
            U32 x=left.chunk;
            Header a=arena.load(x);
            need(a.next==none,"left endpoint not a tail");
            if (a.count<C) {
                arena.add(x,a,e.code,occurrence,length,false);
                arena.store(x,a);
            } else {
                U32 q=arena.create(e.code,occurrence,length,x);
                arena.next(x,q);x=q;a={left.chunk,none,0,1,length};
            }
            if (has_right) {
                ++c.binary;
                U32 y=right.chunk;
                Header b=arena.load(y);
                need(b.prev==none && x!=y,"right endpoint not a head");
                if (a.count+b.count<=C) {
                    ++c.merges;
                    if (a.count<=b.count) {
                        arena.move_front(x,a,y,b);b.prev=a.prev;
                        arena.store(y,b);
                        if (a.prev!=none) arena.next(a.prev,y);else chunk(h,y);
                        arena.retire(x);
                    } else {
                        arena.move_back(y,b,x,a);a.next=b.next;
                        arena.store(x,a);
                        if (b.next!=none) arena.prev(b.next,x);else chunk(t,x);
                        arena.retire(y);
                    }
                } else {
                    arena.next(x,y);arena.prev(y,x);
                }
            } else {
                ++c.unary;chunk(t,x);
            }
        } else if (has_right) {
            ++c.unary;
            U32 y=right.chunk;
            Header b=arena.load(y);
            need(b.prev==none,"right endpoint not a head");
            if (b.count<C) {
                arena.add(y,b,e.code,occurrence,length,true);arena.store(y,b);
            } else {
                U32 q=arena.create(e.code,occurrence,length,none,y);
                arena.prev(y,q);y=q;
            }
            chunk(h,y);
        } else {
            ++c.births;
            U32 q=arena.create(e.code,occurrence,length);
            chunk(h,q);chunk(t,q);
        }
        ep[h].mate=t;ep[t].mate=h;c.mate_write+=8;
    }
};

struct Delivery {
    U64 root_anchor=0,root_endpoint=0,root_schedule_write=0,root_offset_write=0,root_schedule_read=0;
    U64 rank_headers=0,rank_directory=0,expand_headers=0,expand_directory=0,expand_codes=0;
    U64 expand_lengths=0,groups=0;
};
static bool header_written=false;

template<U32 C> static void run(const std::string &id,const Recording &r,const Bytes &reference,
                                const Bytes &decoded,U32 crc) {
    Assembly<C> a(r.m,r.anchors);
    U32 longs=0;
    for (U32 i=0;i<r.m;++i) {
        const Event &e=r.events[i];
        U32 len=r.words.at(e.code).size();longs+=len>16;
        a.insert(e,i,len);
    }
    Delivery d;
    struct Segment { U32 first,bytes; };
    std::array<Segment,K> segments;
    std::array<U32,K> offsets;
    U32 which=0,total=0;
    std::array<bool,K> seen_roots{};
    std::set<U32> seen_chunks; // diagnostic only
    std::vector<U8> seen_events(r.m); // diagnostic only
    U64 move_sum=0;
    for (U8 x:a.arena.moved) { need(x<=std::numeric_limits<U32>::digits-__builtin_clz(C)-1,"copy doubling bound");move_sum+=x; }
    need(move_sum==a.c.moved,"move counter differs");
    for (U32 s=0;s<K;++s) {
        need(which<K && !seen_roots[which],"root order not a cycle");seen_roots[which]=true;
        U32 start=r.anchors[which];d.root_anchor+=4;
        Endpoint ep=a.ep[start];d.root_endpoint+=8;
        need(ep.mate>=r.m && ep.mate<r.m+K && ep.chunk!=none,"unclosed anchor path");
        U32 next_root=ep.mate-r.m;
        need(a.ep[ep.mate].mate==start,"endpoint mate mismatch"); // diagnostic
        offsets[s]=total;d.root_offset_write+=4;
        U32 bytes=0,prev=none,x=ep.chunk,last=none,expected_source=start;
        while (x!=none) {
            d.rank_headers+=20;d.rank_directory+=8;
            Header h=a.arena.raw(x).h;
            // Offline validation only: this per-member loop is excluded from
            // the group-prefix schedule. That schedule reads the header and
            // advances bytes += h.weight without visiting any member code.
            need(a.arena.alive[x] && seen_chunks.insert(x).second,"repeated or dead chunk");
            need(h.prev==prev && h.count>0 && h.count<=C && h.weight>0,"invalid chunk header");
            if (prev!=none) need(a.arena.raw(prev).h.count+h.count>C,"mergeable adjacent chunks");
            U32 weighted=0;
            const auto &storage=a.arena.raw(x);
            for (U32 j=0;j<h.count;++j) {
                U32 pos=(h.lo+j)%C,oid=a.arena.shadow[x][pos],code=storage.code[pos];
                need(oid<r.m && !seen_events[oid]++,"repeated occurrence");
                const Event &e=r.events[oid];
                need(code==e.code && e.src==expected_source,"member order differs from edges");
                expected_source=e.dst;
                if (j+1<h.count || h.next!=none) need(expected_source!=r.anchors[next_root],"path passes its anchor");
                weighted+=r.words[code].size();
            }
            need(weighted==h.weight,"chunk byte weight differs");
            // End offline validation; the charged group-prefix step follows.
            bytes+=h.weight;++d.groups;last=x;prev=x;x=h.next;
        }
        need(last==a.ep[ep.mate].chunk && expected_source==r.anchors[next_root],"path endpoint differs");
        segments[s]={ep.chunk,bytes};d.root_schedule_write+=8;
        total+=bytes;which=next_root;
    }
    need(which==0 && total==reference.size(),"root byte total differs");
    need(seen_chunks.size()==a.arena.live && std::count(seen_events.begin(),seen_events.end(),U8{1})==r.m,"missing member or chunk");
    need(a.c.births==a.c.binary+K && a.c.births+a.c.unary+a.c.binary==r.m,"component count identity");
    need(a.c.allocations-a.c.merges==d.groups && a.c.allocations-a.c.reuses==a.arena.highwater,"allocation identity");
    need(U64(C)*(d.groups-K)<2*U64(r.m),"group count bound");
    need(a.c.code_init==4*U64(r.m) && a.c.code_move==8*a.c.moved,"payload accounting identity");
    need(a.arena.highwater==a.arena.peak,"recycled high-water differs from live peak");

    Bytes output(reference.size());
    U64 seen=0;
    for (U32 s=0;s<K;++s) {
        d.root_schedule_read+=12;
        U32 cursor=offsets[s],x=segments[s].first;
        while (x!=none) {
            d.expand_headers+=20;d.expand_directory+=8;
            const auto &storage=a.arena.raw(x);Header h=storage.h;
            U32 beginning=cursor;
            for (U32 j=0;j<h.count;++j) {
                U32 code=storage.code[(h.lo+j)%C];d.expand_codes+=4;++seen;
                const auto &w=r.words.at(code);
                d.expand_lengths+=1+(w.size()>16?8:0);
                need(cursor+w.size()<=output.size(),"expansion overflow");
                std::copy(w.begin(),w.end(),output.begin()+cursor);cursor+=w.size();
            }
            need(cursor-beginning==h.weight,"group prefix differs at expansion");
            x=h.next;
        }
        need(cursor==offsets[s]+segments[s].bytes,"segment prefix differs");
    }
    need(seen==r.m && output==reference,"pre-RLE1 bytes differ");
    Bytes final=expand_rle(output);
    need(final==decoded && block_crc(final)==crc,"decoded bytes or CRC differ");

    const Counters &c=a.c;
    U64 endpoint=c.endpoint_init+c.endpoint_read+c.mate_write+c.chunk_write;
    U64 headers=c.header_read+c.header_write+c.neighbor_write+c.free_read+c.free_write;
    U64 builder_directory=c.directory_read+c.directory_write;
    U64 roots=d.root_anchor+d.root_endpoint+d.root_schedule_write+d.root_offset_write+d.root_schedule_read;
    U64 delivery=roots+d.rank_headers+d.rank_directory+d.expand_headers+d.expand_directory+d.expand_codes;
    U64 acquisition=endpoint+headers+builder_directory+c.code_init+c.code_move+c.length_read;
    U64 arena_capacity=U64(a.arena.pages.size())*page_chunks*sizeof(typename Arena<C>::Storage);
    U64 endpoint_capacity=8*U64(r.m+K),root_capacity=12*K;
    U64 total_capacity=arena_capacity+a.arena.directory_capacity+endpoint_capacity+root_capacity+4*K;
    U64 intervals=U64(r.m)-a.forward_adj-a.reverse_adj;
    const std::vector<std::pair<std::string,U64>> fields{
        {"capacity",C},{"pre_rle1_B",reference.size()},{"decoded_B",decoded.size()},
        {"tokens",r.m},{"words",r.words.size()},{"long_words",longs},
        {"wire_intervals",intervals},{"wire_adj_forward",a.forward_adj},{"wire_adj_reverse",a.reverse_adj},
        {"groups",d.groups},{"chunk_merges",c.merges},{"code_moves",c.moved},
        {"component_births",c.births},{"unary_events",c.unary},{"binary_events",c.binary},
        {"chunk_allocations",c.allocations},{"chunk_reuses",c.reuses},{"peak_live_chunks",a.arena.peak},
        {"highwater_chunks",a.arena.highwater},{"reserved_chunks",a.arena.pages.size()*page_chunks},
        {"final_chunk_image_B",d.groups*sizeof(typename Arena<C>::Storage)},
        {"peak_live_chunk_B",U64(a.arena.peak)*sizeof(typename Arena<C>::Storage)},
        {"arena_capacity_B",arena_capacity},{"directory_capacity_B",a.arena.directory_capacity},
        {"endpoint_capacity_B",endpoint_capacity},{"root_capacity_B",root_capacity+4*K},
        {"total_capacity_B",total_capacity},
        {"endpoint_init_B",c.endpoint_init},{"endpoint_read_B",c.endpoint_read},
        {"endpoint_mate_write_B",c.mate_write},{"endpoint_chunk_write_B",c.chunk_write},
        {"endpoint_logical_B",endpoint},
        {"header_read_B",c.header_read},{"header_write_B",c.header_write},
        {"neighbor_write_B",c.neighbor_write},{"freelist_read_B",c.free_read},
        {"freelist_write_B",c.free_write},{"header_logical_B",headers},{"neighbor_links",c.links},
        {"builder_directory_read_B",c.directory_read},{"builder_directory_write_B",c.directory_write},
        {"builder_directory_B",builder_directory},
        {"code_initial_write_B",c.code_init},{"code_move_B",c.code_move},
        {"producer_length_B",c.length_read},{"anchor_divisions",c.anchor_divisions},
        {"root_anchor_read_B",d.root_anchor},{"root_endpoint_read_B",d.root_endpoint},
        {"root_schedule_write_B",d.root_schedule_write},{"root_offset_write_B",d.root_offset_write},
        {"root_schedule_read_B",d.root_schedule_read},{"root_logical_B",roots},
        {"group_rank_header_B",d.rank_headers},{"group_rank_directory_B",d.rank_directory},
        {"group_expand_header_B",d.expand_headers},{"group_expand_directory_B",d.expand_directory},
        {"group_expand_code_B",d.expand_codes},{"common_expand_length_B",d.expand_lengths},
        {"acquisition_logical_B",acquisition},{"delivery_logical_B",delivery},
        {"special_total_logical_B",acquisition+delivery},
        // Primary supplied form keeps the producer's pages and unchanged chunk
        // IDs, including high-water holes. Its root image replaces the endpoint
        // map. The compact-live number is an offline lower diagnostic only;
        // this constructor contains no compaction or ID-remapping pass.
        {"supplied_sparse_resident_B",arena_capacity+a.arena.directory_capacity+12*K},
        {"sparse_consumer_with_schedule_B",arena_capacity+a.arena.directory_capacity+24*K},
        {"offline_compact_live_image_B",d.groups*sizeof(typename Arena<C>::Storage)+12*K},
        {"wire_interval_descriptor_B",12*intervals},{"baseline_slot_B",8*U64(r.m)},
        {"baseline_position_B",4*U64(r.m)},{"baseline_code_B",4*U64(r.m)},
        {"baseline_header_B",128},{"ordinary_edge_write_B",4*U64(r.m)}
    };
    if (!header_written) {
        std::cout<<"block";
        for (const auto &[name,value]:fields) { (void)value;std::cout<<'\t'<<name; }
        std::cout<<"\tcrc32_bzip2\n";header_written=true;
    }
    std::cout<<id;
    for (const auto &[name,value]:fields) { (void)name;std::cout<<'\t'<<value; }
    std::cout<<'\t'<<std::hex<<std::setw(8)<<std::setfill('0')<<crc<<std::dec<<'\n';
}

int main(int argc,char **argv) {
    try {
        need(argc==3,"usage: group_census OPEN_WORD_COUNTS BLOCKS");
        std::ifstream in(argv[1]);std::string line;
        need(bool(std::getline(in,line)) && line.find("block\tadmitted\tn\tm\twords\t")==0,"invalid ledger");
        std::map<std::string,Prior> prior;
        while (std::getline(in,line)) {
            std::istringstream row(line);std::string id;U32 admitted;Prior p{};
            need(bool(row>>id>>admitted>>p.n>>p.m>>p.words) && admitted==1,"bad ledger row");
            need(prior.emplace(id,p).second,"duplicate ledger block");
        }
        need(prior.size()==233,"incomplete ledger");
        for (const auto &[id,p]:prior) {
            fs::path dir=argv[2];std::ifstream f(dir/(id+".block"),std::ios::binary);
            std::array<U8,4> head{};f.read(reinterpret_cast<char*>(head.data()),4);
            need(f.good() && head[3]==0,"bad block header");
            U32 primary=head[0]|(U32(head[1])<<8)|(U32(head[2])<<16);
            Bytes decoded{std::istreambuf_iterator<char>(f),{}};Bytes text=rle1(decoded);
            fs::path coded=dir/(id+".coded");
            Recording r=record(original_column(coded,primary,900000),primary,text,p);
            std::ifstream encoded(coded,std::ios::binary);encoded.seekg(10);U32 crc=0;
            for (U32 i=0;i<4;++i) { int b=encoded.get();need(b>=0,"missing stored CRC");crc=(crc<<8)|U32(b); }
            need(block_crc(decoded)==crc,"reference CRC differs");
            run<32>(id,r,text,decoded,crc);run<16>(id,r,text,decoded,crc);run<64>(id,r,text,decoded,crc);
        }
    } catch (const std::exception &e) { std::cerr<<"FAIL: "<<e.what()<<'\n';return 1; }
}

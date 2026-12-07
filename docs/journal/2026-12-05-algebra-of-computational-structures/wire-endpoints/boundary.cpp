// Use the frozen arena primitives and the old mate builder as an independent
// comparator. Only NearChunks below acquires the candidate representation.
// boundary.py inserts this file between the original definitions and main.

constexpr U32 edge_tag = U32{1} << 31;
static U32 endpoint_tag(U32 rank) { return edge_tag | rank; }
static bool boundary(U32 link) { return (link & edge_tag) != 0; }
static U32 endpoint_id(U32 link) { return link & ~edge_tag; }

struct NearChunks {
    static constexpr U32 C = 32;
    U32 m, mark;
    Counters c;
    Arena<C> arena;
    std::vector<U32> cid;
    U64 head_near = 0, tail_near = 0, head_repair = 0, tail_repair = 0;

    explicit NearChunks(U32 rows, U32 origin)
        : m(rows), mark(origin), arena(m,c), cid(m+K,none) {
        need(m + K < edge_tag, "tag range");
        c.endpoint_init = 4 * U64(m+K);
    }

    U32 split(U32 v) {
        U32 d = v >= mark ? v-mark : v+(m-mark);
        U32 k = (U64(K)*(d+1)-1)/m;
        ++c.anchor_divisions;
        return U64(k)*m/K == d ? m+k : v;
    }

    void put(U32 rank, U32 id, U64 &counter) {
        need(cid[rank] != id, "redundant change"); // checker-only
        cid[rank] = id;
        ++counter;
        c.chunk_write += 4;
    }

    void insert(Event e, U32 occurrence, U32 length) {
        const U32 u = e.src, v = split(e.dst);
        U32 x = cid[u], y = cid[v];
        c.endpoint_read += 8;
        c.length_read += 1 + (length > 16 ? 8 : 0);
        if (x == none && y == none) {
            ++c.births;
            U32 q = arena.create(e.code, occurrence, length, endpoint_tag(u), endpoint_tag(v));
            put(u,q,head_near);
            put(v,q,tail_near);
            return;
        }
        if (x == none) {
            ++c.unary;
            Header b = arena.load(y);
            need(b.prev == endpoint_tag(v), "incorrect right head");
            if (b.count < C) {
                arena.add(y,b,e.code,occurrence,length,true);
                b.prev = endpoint_tag(u);
                arena.store(y,b);
            } else {
                U32 q = arena.create(e.code,occurrence,length,endpoint_tag(u),y);
                arena.prev(y,q);
                y = q;
            }
            put(u,y,head_near);
            return;
        }

        Header a = arena.load(x);
        need(a.next == endpoint_tag(u), "incorrect left tail");
        // During a binary join this tag is temporary: the next operation
        // connects the right operand. The unary case leaves v as the new tail.
        U32 end = endpoint_tag(y == none ? v : u);
        if (a.count < C) {
            arena.add(x,a,e.code,occurrence,length,false);
            a.next = end;
            arena.store(x,a);
        } else {
            U32 q = arena.create(e.code,occurrence,length,x,end);
            arena.next(x,q);
            a = {x,end,0,1,length};
            x = q;
        }
        if (y == none) {
            ++c.unary;
            put(v,x,tail_near);
            return;
        }

        ++c.binary;
        Header b = arena.load(y);
        need(b.prev == endpoint_tag(v) && x != y, "not two cut paths");
        if (a.count+b.count > C) {
            arena.next(x,y);
            arena.prev(y,x);
        } else if (a.count <= b.count) {
            ++c.merges;
            arena.move_front(x,a,y,b);
            b.prev = a.prev;
            arena.store(y,b);
            if (boundary(a.prev)) put(endpoint_id(a.prev),y,head_repair);
            else arena.next(a.prev,y);
            arena.retire(x);
        } else {
            ++c.merges;
            arena.move_back(y,b,x,a);
            a.next = b.next;
            arena.store(x,a);
            if (boundary(b.next)) put(endpoint_id(b.next),x,tail_repair);
            else arena.prev(b.next,x);
            arena.retire(y);
        }
    }
};

// Compare ALL live headers and all occupied code slots with the original,
// allowing only its absent links to become boundary tags.
static void check_partitions(NearChunks &builder, Assembly<32> &original) {
    auto &a = builder.arena;
    auto &b = original.arena;
    need(a.highwater == b.highwater && a.peak == b.peak && a.alive == b.alive,
         "physical chunk populations differ");
    for (U32 i=0; i<a.highwater; ++i) {
        if (!a.alive[i]) continue;
        const auto &left = a.raw(i);
        const auto &right = b.raw(i);
        Header h = left.h, ref = right.h;
        need(h.lo == ref.lo && h.count == ref.count && h.weight == ref.weight, "header differs");
        auto link = [](U32 q){ return boundary(q) ? none : q; };
        need(link(h.prev) == ref.prev && link(h.next) == ref.next, "links differ");
        for (U32 j=0; j<h.count; ++j) {
            U32 k = (h.lo+j)%32;
            need(left.code[k] == right.code[k] && a.shadow[i][k] == b.shadow[i][k],
                 "original partition or code differs");
        }
    }
}

static void boundary_run(const std::string &id,const std::string &order,const Recording &r,
                         const Bytes &stage,const Bytes &decoded,U32 crc) {
    NearChunks builder(r.m,r.mark);
    Assembly<32> original(r.m,r.anchors); // independent, diagnostic only
    std::unique_ptr<U32[]> forward(new U32[r.m]); // existing write, retained
    U32 bits = std::numeric_limits<U32>::digits - __builtin_clz(r.m-1);
    need(r.words.size()-1 <= (none >> bits), "recorder code does not fit");
    for (U32 i=0; i<r.m; ++i) {
        Event e = r.events[i];
        U32 len = r.words[e.code].size();
        builder.insert(e,i,len);
        forward[e.src] = e.dst | (e.code << bits);
        original.insert(e,i,len);
    }
    for (const Event &e:r.events)
        need(forward[e.src] == (e.dst | (e.code << bits)), "packed wire differs");
    check_partitions(builder,original);
    const auto &arena = builder.arena;
    const auto &c = builder.c;
    // Diagnostic equality for ALL operations that are meant to be shared
    // with the original indexed builder. There is no sharing with Open here.
#define SAME(field) need(c.field == original.c.field, "mismatch in " #field)
    SAME(chunk_write); SAME(header_read); SAME(header_write); SAME(neighbor_write);
    SAME(free_read); SAME(free_write); SAME(directory_read); SAME(directory_write);
    SAME(code_init); SAME(code_move); SAME(length_read); SAME(anchor_divisions);
    SAME(allocations); SAME(reuses); SAME(merges); SAME(moved); SAME(links);
    SAME(births); SAME(unary); SAME(binary);
#undef SAME

    struct Segment { U32 first, extent, base; };
    std::array<Segment,K> segments;
    U32 seen=0, which=0, total=0, groups=0, words=0;
    for (U32 s=0; s<K; ++s) {
        need(which<K && !(seen & (1u<<which)), "invalid root");
        seen |= 1u<<which;
        U32 head=r.anchors[which], first=builder.cid[head], x=first;
        U32 previous=endpoint_tag(head), count=0;
        U32 base=total;
        for (;;) {
            need(x<arena.highwater && ++groups<=arena.live, "invalid path");
            Header h=arena.raw(x).h;
            need(h.prev==previous && h.weight>0 && h.lo<32 && h.count>0 && h.count<=32,
                 "invalid header");
            need(arena.alive[x], "retired chunk"); // verifier only, outside delivery
            need(h.count<=r.m-words && h.weight<=stage.size()-base-count, "invalid extent");
            count+=h.weight;
            words+=h.count;
            if (boundary(h.next)) {
                U32 sink = endpoint_id(h.next);
                need(sink >= r.m && sink < r.m+K, "bad sink");
                need(builder.cid[sink]==x, "tail Cid differs"); // verifier only
                need(original.ep[head].mate==sink, "anchor order differs"); // diagnostics
                which=sink-r.m;
                break;
            }
            previous=x;
            x=h.next;
        }
        segments[s]={first,count,base};
        total+=count;
    }
    need(groups==arena.live && total==stage.size() && words==r.m && which==0,
         "incomplete extent scan");
    Bytes out(total);
    for (Segment seg:segments) {
        U32 pos=seg.base, x=seg.first;
        for (;;) {
            const auto &storage=arena.raw(x);
            Header h=storage.h;
            for (U32 j=0; j<h.count; ++j) {
                const auto &word=r.words.at(storage.code[(h.lo+j)%32]);
                need(word.size()<=seg.base+seg.extent-pos, "overflow at expansion");
                std::copy(word.begin(),word.end(),out.begin()+pos);
                pos+=word.size();
            }
            if (boundary(h.next)) break;
            x=h.next;
        }
        need(pos==seg.base+seg.extent, "extent sum differs");
    }
    Bytes result=expand_rle(out);
    need(out==stage && result==decoded && block_crc(result)==crc,"output/CRC differ");

    U64 directory=c.directory_read+c.directory_write;
    U64 header=c.header_read+c.header_write+c.neighbor_write+c.free_read+c.free_write;
    U64 endpoint=c.endpoint_init+c.endpoint_read+c.chunk_write;
    U64 acquisition=directory+header+endpoint+c.code_init+c.code_move+c.length_read;
    U64 capacity=U64(arena.pages.size())*page_chunks*sizeof(Arena<32>::Storage);
    U64 root_reads=4*K+4*K, root_writes=8*K+4*K, schedule_reads=12*K;
    U64 delivery=root_reads+root_writes+schedule_reads+56*U64(groups)+4*U64(r.m);
    U64 cid_bytes=4*U64(r.m+K);
    const std::vector<std::pair<std::string,U64>> fields{
        {"m",r.m},{"groups",groups},{"moves",c.moved},{"peak_chunks",arena.peak},
        {"reserved_chunks",arena.pages.size()*page_chunks},{"arena_capacity_B",capacity},
        {"directory_capacity_B",arena.directory_capacity},{"cid_capacity_B",cid_bytes},
        {"producer_capacity_excl_F_B",capacity+arena.directory_capacity+cid_bytes+16*K},
        {"shared_F_capacity_B",4*U64(r.m)},{"supplied_sparse_B",capacity+arena.directory_capacity+8*K},
        {"cid_init_B",c.endpoint_init},{"cid_near_read_B",c.endpoint_read},
        {"cid_head_near_write_B",4*builder.head_near},{"cid_tail_near_write_B",4*builder.tail_near},
        {"cid_head_repair_write_B",4*builder.head_repair},{"cid_tail_repair_write_B",4*builder.tail_repair},
        {"header_read_B",c.header_read},{"header_write_B",c.header_write},
        {"neighbor_write_B",c.neighbor_write},{"free_read_B",c.free_read},{"free_write_B",c.free_write},
        {"directory_read_B",c.directory_read},{"directory_write_B",c.directory_write},
        {"first_code_write_B",c.code_init},{"code_move_read_B",c.code_move/2},
        {"code_move_write_B",c.code_move/2},{"length_read_B",c.length_read},
        {"acquisition_logical_B",acquisition},{"anchor_divisions",c.anchor_divisions},
        {"shared_F_write_B",4*U64(r.m)},{"root_reads_B",root_reads},
        {"root_schedule_write_B",root_writes},{"root_schedule_read_B",schedule_reads},
        {"rank_header_directory_B",28*U64(groups)},{"expand_header_directory_B",28*U64(groups)},
        {"expand_code_B",4*U64(r.m)},{"delivery_logical_B",delivery}
    };
    static bool heading=true;
    if (heading) {
        std::cout<<"block\torder";
        for (const auto &kv:fields) std::cout<<'\t'<<kv.first;
        std::cout<<"\tcrc32_bzip2\n";
        heading=false;
    }
    std::cout<<id<<'\t'<<order;
    for (const auto &kv:fields) std::cout<<'\t'<<kv.second;
    std::cout<<'\t'<<std::hex<<std::setw(8)<<std::setfill('0')<<crc<<std::dec<<'\n';
}

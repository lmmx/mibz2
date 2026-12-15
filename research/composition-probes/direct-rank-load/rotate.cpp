// Local controls on III's trusted compiled tables. No production input surface.
#include "room.hpp"
#include <chrono>
#include <span>
#include <time.h>

#ifdef NDEBUG
#error "The checks must run"
#endif
using namespace room;
using Clock = std::chrono::steady_clock;
static_assert(sizeof(u) == 4 && std::endian::native == std::endian::little);
template <u K> using Lanes = std::array<u,K>;

u& cell(Table& t, u x) { return t.data[x >> 4].word[x & 15]; }

// The kth most recent site can now be patched to the current one.
// Its original successor was read before the patch. No order tape.
template <u K>
[[gnu::noipa]] Lanes<K> compose(Table& t, u count) {
    Lanes<K> seed{}, pending{};
    if constexpr (K == 1) return {t.start};
    u x = t.start;
    auto patch = [&](u from, u to) {
        u& w = cell(t, from);
        w = (w & ~address) | to;
    };
    if (count < K) {
        for (u j=0; j<K; ++j) {
            seed[j] = x;
            x = cell(t, x) & address;
        }
        for (u j=0; j<count; ++j) patch(seed[j], seed[(j+K)%count]);
        return seed;
    }
    for (u j=0; j<K; ++j) {
        seed[j] = pending[j] = x;
        x = cell(t, x) & address;
    }
    for (u i=K; i<count; ++i) {
        u j = i%K;
        u next = cell(t, x) & address;
        patch(pending[j], x);
        pending[j] = x;
        x = next;
    }
    for (u j=0; j<K; ++j) patch(pending[(count+j)%K], seed[j]);
    return seed;
}

template <u K>
void returned(const Lanes<K>& lane, const Lanes<K>& seed, u count) {
    for (u j=0; j<K; ++j) assert(lane[(count+j)%K] == seed[j]);
}

// Same physical allocation, K chains with either ordinary 20-bit or bare indices.
// The caller has checked every address and every register path before timing.
alignas(64) static u flat[900000];
template <u K, bool mask>
[[gnu::noipa]] Lanes<K> links(Lanes<K> x, u n) {
    auto step = [](u a) {
        if constexpr (mask) return flat[a] & address;
        else return flat[a];
    };
    u groups = n/K;
    for (u i=0; i<groups; ++i)
        for (u j=0; j<K; ++j) x[j] = step(x[j]);
    for (u j=0; j<n%K; ++j) x[j] = step(x[j]);
    return x;
}

template <u K> struct State { Lanes<K> x; u bytes; };

// Issue a group before interpreting its letters. Always store four bytes,
// advancing by the true width. Exactly three writable pad bytes suffice.
template <u K>
[[gnu::noipa]] State<K> raw(const Line* __restrict lines, u size, Lanes<K> x,
                           u count, b* __restrict out) {
    auto bytes = std::as_bytes(std::span(lines, size));
    auto load = [&](u loc) {
        u r;
        std::memcpy(&r, bytes.data() + 4*loc, 4);
        return r;
    };
    b* dst = out;
    auto emit = [&](u loc, u r) {
        u w = lines[loc>>4].read(loc&15, r);
        u little = __builtin_bswap32(w << 8);
        std::memcpy(dst, &little, 4);
        dst += 1 + ((r>>20)&3);
    };
    for (u i=0; i<count/K; ++i) {
        Lanes<K> old = x, words;
        for (u j=0; j<K; ++j) {
            words[j] = load(old[j]);
            x[j] = words[j] & address;
        }
        for (u j=0; j<K; ++j) emit(old[j], words[j]);
    }
    for (u j=0; j<count%K; ++j) {
        u loc = x[j], word = load(loc);
        x[j] = word & address;
        emit(loc, word);
    }
    return {x, u(dst-out)};
}

struct Ticks {
    wide wall, cpu;
    static Ticks now() {
        timespec ts{};
        assert(!clock_gettime(CLOCK_THREAD_CPUTIME_ID, &ts));
        return {wide(std::chrono::duration_cast<std::chrono::nanoseconds>(
                    Clock::now().time_since_epoch()).count()),
                wide(ts.tv_sec)*1000000000 + wide(ts.tv_nsec)};
    }
    Ticks operator-(Ticks old) const { return {wall-old.wall,cpu-old.cpu}; }
    void write() const { std::cout << '\t' << wall << '\t' << cpu; }
};

struct Census {
    wide lines[17]{}, mono[17]{}, length[4]{}, missed=0, uncovered=0, slots=0;
    wide expanded=0, bytes=0, checksum=0, rotated[5]{}, events=0;
    u max_events=0, max_raw=0;
    void count(const Table& t, const V<u>& visited) {
        for (u i=0; i<t.data.size(); ++i) {
            const auto& l = t.data[i];
            u k = std::popcount(visited[i]);
            assert(visited[i] == (1u<<k)-1);
            ++lines[k];
            if (!k) continue;
            slots += k;
            for (u j=0; j<k; ++j) ++length[1+((l.word[j]>>20)&3)];
            if ((l.word[0]>>30)==Mono) {
                ++mono[k];
                if (24+2*k <= 32*(16-k)) {
                    // Explicitly pack a 24-bit common triple and the lengths
                    // into the last two vacant slots. Verify all readbacks.
                    wide payload = l.read(0,l.word[0]);
                    for (u j=0; j<k; ++j)
                        payload |= wide((l.word[j]>>20)&3) << (24+2*j);
                    Line direct{};
                    for (u j=0; j<k; ++j) direct.word[j] = l.word[j]&address;
                    direct.word[14] = u(payload);
                    direct.word[15] = u(payload>>32);
                    wide packed = direct.word[14] | (wide(direct.word[15])<<32);
                    for (u j=0; j<k; ++j) {
                        assert(direct.word[j] == (l.word[j]&address));
                        assert((packed&0xffffff) == l.read(j,l.word[j]));
                        assert(((packed>>(24+2*j))&3) == ((l.word[j]>>20)&3));
                    }
                    continue;
                }
            }
            ++missed;
            uncovered += k;
        }
    }
    void report() const {
        std::cerr << "occupancy total_lines mono_lines\n";
        for (u k=0; k<=16; ++k) std::cerr << k << " " << lines[k] << " " << mono[k] << "\n";
        std::cerr << "uncovered lines " << missed << " visits " << uncovered << "\n"
                  << "lengths " << length[1] << " " << length[2] << " " << length[3] << "\n"
                  << "raw " << bytes << " expanded " << expanded << " visits " << slots
                  << " peak-visits " << max_events << " peak-raw " << max_raw << "\n"
                  << "rotated K=2 " << rotated[2] << " K=4 " << rotated[4] << "\n"
                  << "fold x4 " << 4*checksum << "\n";
        assert(bytes == 209706557 && expanded == 209700196 && slots == 71751214);
        assert(slots == events && 4*checksum == 2207528678264994632ULL);
    }
};

struct Job {
    Table original, t;
    Phase q;
    Bytes expected, scratch;
    V<u> order;
    u idx, crc, count;
    void load(std::istream& room_file, std::istream& phase, u id, Census& z) {
        u h[4];
        room_file.read(reinterpret_cast<char*>(h),sizeof(h));
        assert(room_file && h[0]==id && h[1] && h[1]<=900000 && h[2]<h[1]);
        idx=id; original.raw=h[1]; original.start=h[2]; crc=h[3];
        original.data.resize((h[1]+15)/16);
        room_file.read(reinterpret_cast<char*>(original.data.data()),64*original.data.size());
        assert(room_file);
        q.load(phase);
        assert(q.raw.size()==h[1]);
        assert(original.emit(expected,crc,count) && count);
        z.expanded+=expected.size();
        z.checksum+=consume(expected);
        z.bytes+=original.raw;
        z.max_raw=std::max(z.max_raw,original.raw);
        z.events+=count;
        z.max_events=std::max(z.max_events,count);
        for (u k:{2,4}) z.rotated[k]+=bool(count%k);
        V<u> marks(original.data.size());
        u x=original.start, offset=0;
        order.clear();
        for (u i=0; i<count; ++i) {
            assert(x<original.raw && offset<original.raw && (x>>4)==(q.rank[offset]>>4));
            auto& l=original.data[x>>4];
            u j=x&15;
            assert(!(marks[x>>4]&(1u<<j)));
            marks[x>>4]|=1u<<j;
            order.push_back(x);
            u word=cell(original,x), n=1+((word>>20)&3), letters=l.read(j,word);
            assert(n<=3 && offset+n<=original.raw);
            for (u a=0; a<n; ++a)
                assert(b(letters>>(16-8*a))==q.raw[offset++]);
            x=word&address;
        }
        assert(offset==original.raw && x==original.start);
        z.count(original,marks);
        scratch.resize(original.raw+4);
        scratch.back()=0x65;
    }

    template <u K> void assay(u rep, u pos) {
        // The representation already exists. Copy only to reset the same
        // writable array before each measurement of in-place conversion.
        t=original;
        Ticks a=Ticks::now();
        Lanes<K> seed=compose<K>(t,count);
        Ticks c=K==1 ? a : Ticks::now();
        // Validate every address, length, line and letter before any timed
        // traversal on this block/K, even if a register wraps several times.
        if (rep==0) {
            Lanes<K> x=seed;
            for (u i=0; i<count; ++i) {
                u j=i%K, y=x[j];
                assert(y==order[i]);
                u w=cell(t,y), old=cell(original,y);
                assert(!((w^old)&~address));
                assert((w&address)==order[(i+K)%count]);
                assert(t.data[y>>4].read(y&15,w)==original.data[y>>4].read(y&15,old));
                x[j]=w&address;
            }
            returned<K>(x,seed,count);
        }
        auto emit=[&] {return raw<K>(t.data.data(),u(t.data.size()),seed,count,scratch.data());};
        auto check=[&](const auto& s) {
            returned<K>(s.x,seed,count);
            assert(s.bytes==t.raw && scratch.back()==0x65);
            assert(std::equal(q.raw.begin(),q.raw.end(),scratch.begin()));
        };
        auto first=emit();
        Ticks d=Ticks::now();
        check(first);
        check(emit());
        Ticks e=Ticks::now();
        auto supplied=emit();
        Ticks f=Ticks::now();
        check(supplied);

        auto time_links=[&]<bool masked>() {
            // Only a control. Unmasked words give up the spelling.
            std::memcpy(flat,t.data.data(),t.data.size()*64);
            if constexpr (!masked) for (u i=0; i<t.raw; ++i) flat[i]&=address;
            auto warm=links<K,masked>(seed,count);
            returned<K>(warm,seed,count);
            Ticks start=Ticks::now();
            auto done=links<K,masked>(seed,count);
            Ticks stop=Ticks::now();
            returned<K>(done,seed,count);
            return stop-start;
        };
        Ticks masked{},bare{};
        if ((idx+rep)%2) {
            masked=time_links.template operator()<true>();
            bare=time_links.template operator()<false>();
        } else {
            bare=time_links.template operator()<false>();
            masked=time_links.template operator()<true>();
        }
        if (!rep) return;
        std::cout<<idx<<'\t'<<count<<'\t'<<rep<<'\t'<<pos<<'\t'<<K;
        for (auto t:{bare,masked,f-e,c-a,d-c,d-a}) t.write();
        std::cout<<'\n';
    }
};

// The corpus is fixed. Exercise short jobs and every remainder separately.
template <u K> void tails() {
    for (u n=1; n<=2*K+1; ++n) {
        Table t;
        t.raw=n; t.start=n-1; t.data.resize(1);
        for (u i=0; i<n; ++i) t.data[0].word[i]=(i<<22)|((i+n-1)%n);
        auto seed=compose<K>(t,n), x=seed;
        for (u i=0; i<n; ++i) {
            u at=n-1-i;
            assert(x[i%K]==at);
            assert(cell(t,at)==((at<<22)|((at+n-(K%n))%n)));
            x[i%K]=cell(t,at)&address;
        }
        returned<K>(x,seed,n);
    }
}

#ifndef BUILD_FROM_RANKS
int main(int argc, char** argv) {
    assert(argc==3);
    tails<1>(); tails<2>(); tails<4>();
    std::ifstream source(argv[1],std::ios::binary), phase(argv[2],std::ios::binary);
    assert(source && phase);
    constexpr u perms[6][3]={{1,2,4},{4,2,1},{2,4,1},{1,4,2},{4,1,2},{2,1,4}};
    std::cout<<"block\tcount\tround\tposition\tk";
    for (auto name:{"bare","masked","supplied","convert","first","combined"})
        std::cout<<"\t"<<name<<"_ns\t"<<name<<"_cpu_ns";
    std::cout<<"\n";
    Job job;
    Census z;
    for (u i=0; i<431; ++i) {
        job.load(source,phase,i,z);
        for (u r=0; r<=6; ++r) for (u j=0; j<3; ++j) {
            switch (perms[r?r-1:0][j]) {
                case 1: job.assay<1>(r,j); break;
                case 2: job.assay<2>(r,j); break;
                case 4: job.assay<4>(r,j); break;
            }
        }
    }
    assert(source.peek()==EOF && phase.peek()==EOF);
    z.report();
}
#endif

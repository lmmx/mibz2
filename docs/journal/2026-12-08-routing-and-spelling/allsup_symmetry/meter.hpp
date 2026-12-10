#include <cstdlib>
#include <cstddef>
#include <cstdint>
#include <new>
#include <string>
static bool compact;
#ifdef PROFILE
#include <valgrind/callgrind.h>
#define END_PHASE(label) CALLGRIND_DUMP_STATS_AT(label)
#define LOG(x) ((void)0)
#else
#define END_PHASE(label) ((void)0)
#define LOG(x) do { x; } while(0)
static size_t grammar,roots,batches,parts,ranges,external_bytes,literal_bytes;
static void literal(const std::string& s) {
    literal_bytes += s.size();
    auto src = reinterpret_cast<uintptr_t>(s.data());
    auto base = reinterpret_cast<uintptr_t>(&s);
    if(!s.empty() && (src<base || src>=base+sizeof(s))) {
        ++ranges;
        external_bytes += s.size();
    }
}
// Plain C++ new/delete cover this program's buffers and node containers.
// Count requested live bytes, excluding the prefix and allocator overhead.
struct alignas(std::max_align_t) Header { size_t n; };
static size_t live,peak;
void* operator new(size_t n) {
    if (n>SIZE_MAX-sizeof(Header)) throw std::bad_alloc();
    Header* p=static_cast<Header*>(std::malloc(sizeof(Header)+n));
    if(!p) throw std::bad_alloc();
    ::new(p) Header{n};
    live+=n;
    if(live>peak) peak=live;
    return p+1;
}
void operator delete(void* raw) noexcept {
    if(raw) {
        Header* p=static_cast<Header*>(raw)-1;
        live-=p->n;
        std::free(p);
    }
}
void operator delete(void* raw,size_t) noexcept { ::operator delete(raw); }
void* operator new[](size_t n) { return ::operator new(n); }
void operator delete[](void* raw) noexcept { ::operator delete(raw); }
void operator delete[](void* raw,size_t) noexcept { ::operator delete(raw); }
#endif

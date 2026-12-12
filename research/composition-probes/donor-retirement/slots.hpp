// Directory keys are source tile numbers. Only live slots carry counters.
// A free slot recycles the very same counter as its next pointer.
struct Lines {
    static constexpr u none=65535;
#ifdef FIXED32
    static_assert(TILE == 32);
    alignas(64) array<uint16_t,28125> directory;
    alignas(64) array<array<b,32>,5240> cells;
    alignas(64) array<u,5240> count;
    u used=0;
    explicit Lines(u n) {
        assert(n<=900000);
        length=n;
        directory.fill(none);
    }
    u allocated() const {return used;}
    u entries() const {return (length+31)/32;}
    u length=0;
#else
    V<uint16_t> directory;
    V<array<b,TILE>> cells;
    V<u> count;


    explicit Lines(u n):directory((n+TILE-1)/TILE,none) {
        assert(directory.size()<none);
    }
    u allocated() const {return cells.size();}
    u entries() const {return directory.size();}
#endif
    u live=0, peak=0, head=none;
    wide credits=0, debits=0;
    u due(u line) const {
        auto k=directory.at(line);
        return k==none?0:count.at(k);
    }
    bool resident(u line) const { return directory.at(line)!=none; }
    u bytes() const {
        auto round=[](u x) {return (x+63u)/64*64;};
        return round(peak*TILE)+round(peak*4)+round(entries()*2);
    }
    void drop(u line) {
        auto &slot=directory.at(line);
        assert(slot!=none && live);
        if (count.at(slot)) return;
        count.at(slot)=head;
        head=slot;
        slot=none;
        --live;
    }
    void transfer(u dst,u src,u n,u w,b literal,Bytes& audit) {
        const u to=dst/TILE;
        auto &slot=directory.at(to);
        if (slot==none) {
            if (head==none) {
#ifdef FIXED32
                if (used>=cells.size()) throw std::length_error("fixed donor limit");
                slot=used++;
                count.at(slot)=0;
#else
                assert(cells.size()<none);
                slot=cells.size();
                cells.emplace_back();
                count.push_back(0);
#endif
            } else {
                slot=head;
                head=count.at(slot);
                count.at(slot)=0;
            }
            peak=max(peak,++live);
        }
        auto &line=cells.at(slot);
        assert(n && dst%TILE+n<=TILE && w);
        if (src!=inf) {
            const u other=directory.at(src/TILE);
            assert(src>=dst+n && src%TILE+n<=TILE && other!=none);
            assert(wide(count.at(other))>=wide(n)*w);
            copy_n(cells.at(other).begin()+src%TILE,n,line.begin()+dst%TILE);
            count.at(other)-=n*w;
            ++debits;
            if (src/TILE!=to) drop(src/TILE);
        } else {
            assert(n==1);
            line.at(dst%TILE)=literal;
        }
        copy_n(line.begin()+dst%TILE,n,audit.begin()+dst);
        if (w>1) {
            assert(wide(count.at(slot))+wide(n)*(w-1)<=audit.size());
            count.at(slot)+=n*(w-1);
            ++credits;
        }
        if (!(dst%TILE)) drop(to);
    }
};

#ifdef FIXED32
static_assert(sizeof(Lines)<=256*1024);
#endif

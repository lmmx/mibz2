/* A Valgrind tool that writes what a program executes as 8-byte records, buffered.

   It says what lackey's --trace-mem says (every instruction with its length, every load, store and
   modify with its address), only between a program's marks and in binary, so that a trace of forty
   million instructions takes seconds. The program gives the address of a 256-byte pad by a client
   request; a one-byte store at pad + id is the mark `id`, and mark 0 leaves the region.

   A record: address in bits 0-47, bytes in bits 48-55, kind in bits 56-63
   (1 instruction, 2 load, 3 store, 4 modify, 5 mark). Checked against lackey: see check-tracer.sh. */
#include "pub_tool_basics.h"
#include "pub_tool_tooliface.h"
#include "pub_tool_libcassert.h"
#include "pub_tool_libcbase.h"
#include "pub_tool_libcfile.h"
#include "pub_tool_libcprint.h"
#include "pub_tool_options.h"
#include "pub_tool_machine.h"
#include "pub_tool_vki.h"
#include "valgrind.h"

extern Int VG_(safe_fd)(Int);

#define N (1 << 17)
static ULong buf[N];
static UInt used = 0;
static Int fd = -1;
static const HChar *path = NULL;
static Addr pad = 0;
static Bool inside = False;

static void flush(void)
{
    const HChar *p = (const HChar *)buf;
    Int left = used * 8;
    while (left > 0) {
        Int n = VG_(write)(fd, p, left);
        tl_assert(n > 0);
        p += n;
        left -= n;
    }
    used = 0;
}

static inline void put(ULong x)
{
    buf[used++] = x;
    if (UNLIKELY(used == N))
        flush();
}

#define REC(kind, a, n) ((ULong)(kind) << 56 | (ULong)((n) & 255) << 48 | ((ULong)(a) & 0xffffffffffffULL))

static VG_REGPARM(1) void step(ULong rec)
{
    if (inside)
        put(rec);
}
static VG_REGPARM(2) void load(Addr a, SizeT n)
{
    if (inside)
        put(REC(2, a, n));
}
static VG_REGPARM(2) void modify(Addr a, SizeT n)
{
    if (inside)
        put(REC(4, a, n));
}
static VG_REGPARM(2) void store(Addr a, SizeT n)
{
    if (UNLIKELY(n == 1 && pad != 0 && a >= pad && a < pad + 256)) {
        put(REC(5, a - pad, 0));
        inside = a != pad;
        return;
    }
    if (inside)
        put(REC(3, a, n));
}

/* a load that a store to the same place may turn into a modify */
static IRExpr *held = NULL;
static Int held_n = 0;

static void call(IRSB *sb, const HChar *name, void *f, IRExpr *a, Int n, IRExpr *guard)
{
    IRDirty *d = unsafeIRDirty_0_N(2, name, VG_(fnptr_to_fnentry)(f), mkIRExprVec_2(a, mkIRExpr_HWord(n)));
    if (guard)
        d->guard = guard;
    addStmtToIRSB(sb, IRStmt_Dirty(d));
}
static void let_go(IRSB *sb)
{
    if (held)
        call(sb, "load", load, held, held_n, NULL);
    held = NULL;
}
static void reads(IRSB *sb, IRExpr *a, Int n)
{
    let_go(sb);
    held = a;
    held_n = n;
}
static void writes(IRSB *sb, IRExpr *a, Int n)
{
    if (held && held_n == n && eqIRAtom(held, a)) {
        held = NULL;
        call(sb, "modify", modify, a, n, NULL);
        return;
    }
    let_go(sb);
    call(sb, "store", store, a, n, NULL);
}

static void start(void)
{
    if (!path)
        VG_(tool_panic)("--out=FILE is needed");
    SysRes r = VG_(open)(path, VKI_O_WRONLY, 0);
    if (sr_isError(r))
        VG_(tool_panic)("cannot open --out");
    fd = VG_(safe_fd)(sr_Res(r)); /* out of the program's way */
}

static IRSB *instrument(VgCallbackClosure *c, IRSB *in, const VexGuestLayout *l, const VexGuestExtents *e,
                        const VexArchInfo *h, IRType g, IRType w)
{
    IRSB *sb = deepCopyIRSBExceptStmts(in);
    IRTypeEnv *t = in->tyenv;
    Int i = 0;
    held = NULL;
    while (i < in->stmts_used && in->stmts[i]->tag != Ist_IMark)
        addStmtToIRSB(sb, in->stmts[i++]);
    for (; i < in->stmts_used; i++) {
        IRStmt *s = in->stmts[i];
        if (!s || s->tag == Ist_NoOp)
            continue;
        switch (s->tag) {
        case Ist_IMark: {
            let_go(sb);
            IRDirty *d = unsafeIRDirty_0_N(1, "step", VG_(fnptr_to_fnentry)(step),
                                           mkIRExprVec_1(IRExpr_Const(IRConst_U64(REC(1, s->Ist.IMark.addr, s->Ist.IMark.len)))));
            addStmtToIRSB(sb, IRStmt_Dirty(d));
            break;
        }
        case Ist_WrTmp: {
            IRExpr *x = s->Ist.WrTmp.data;
            if (x->tag == Iex_Load)
                reads(sb, x->Iex.Load.addr, sizeofIRType(x->Iex.Load.ty));
            break;
        }
        case Ist_Store:
            writes(sb, s->Ist.Store.addr, sizeofIRType(typeOfIRExpr(t, s->Ist.Store.data)));
            break;
        case Ist_StoreG: {
            IRStoreG *x = s->Ist.StoreG.details;
            let_go(sb);
            call(sb, "store", store, x->addr, sizeofIRType(typeOfIRExpr(t, x->data)), x->guard);
            break;
        }
        case Ist_LoadG: {
            IRLoadG *x = s->Ist.LoadG.details;
            IRType r = Ity_INVALID, wide = Ity_INVALID;
            typeOfIRLoadGOp(x->cvt, &wide, &r);
            let_go(sb);
            call(sb, "load", load, x->addr, sizeofIRType(r), x->guard);
            break;
        }
        case Ist_Dirty: {
            IRDirty *d = s->Ist.Dirty.details;
            if (d->mFx != Ifx_None) {
                if (d->mFx == Ifx_Read || d->mFx == Ifx_Modify)
                    reads(sb, d->mAddr, d->mSize);
                if (d->mFx == Ifx_Write || d->mFx == Ifx_Modify)
                    writes(sb, d->mAddr, d->mSize);
            }
            let_go(sb);
            break;
        }
        case Ist_CAS: {
            IRCAS *x = s->Ist.CAS.details;
            Int n = sizeofIRType(typeOfIRExpr(t, x->dataLo)) * (x->dataHi ? 2 : 1);
            reads(sb, x->addr, n);
            writes(sb, x->addr, n);
            break;
        }
        case Ist_LLSC:
            VG_(tool_panic)("LL/SC on this machine");
        case Ist_Exit:
            let_go(sb);
            break;
        default:
            break;
        }
        addStmtToIRSB(sb, s);
    }
    let_go(sb);
    return sb;
}

static Bool request(ThreadId tid, UWord *arg, UWord *ret)
{
    if (!VG_IS_TOOL_USERREQ('C', 'F', arg[0]))
        return False;
    pad = arg[1];
    *ret = 1;
    return True;
}

static Bool option(const HChar *arg)
{
    return VG_STR_CLO(arg, "--out", path) ? True : False;
}
static void usage(void) { VG_(printf)("    --out=FILE    where the records go (a pipe)\n"); }
static void debug_usage(void) {}
static void fini(Int code)
{
    flush();
    VG_(close)(fd);
}

static void pre(void)
{
    VG_(details_name)("steps");
    VG_(details_version)(NULL);
    VG_(details_description)("the instructions and addresses between a program's marks");
    VG_(details_copyright_author)("");
    VG_(details_bug_reports_to)("");
    VG_(details_avg_translation_sizeB)(400);
    VG_(basic_tool_funcs)(start, instrument, fini);
    VG_(needs_command_line_options)(option, usage, debug_usage);
    VG_(needs_client_requests)(request);
}

VG_DETERMINE_INTERFACE_VERSION(pre)

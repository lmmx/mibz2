#!/usr/bin/env python3
"""Model of regrouping adjacent ports with different path durations.

The explicit lane lists are for verifying the semantics. Regrouping and
updates over a range are charged separately from the geometry actions.
"""

from port_groups import Arrow, initial


def times(a):
    return a.durations if a.port() else [a.time] * a.width


def combine_ports(lst):
    count = 0
    new = []
    for a in lst:
        if new and a.port() and new[-1].port():
            prev = new[-1]
            assert bool(a.start) == bool(prev.start)
            prev.start.extend(a.start)
            prev.stop.extend(a.stop)
            prev.durations.extend(a.durations)
            prev.marks.extend((h, j + prev.width, t) for h, j, t in a.marks)
            prev.width += a.width
            count += 1
        else:
            new.append(a)
    lst[:] = new
    return count


def cut(lst, take):
    a = lst[-1]
    t = times(a)
    x = a.suffix(take)
    if a.port() or x.port():
        a.durations = t[: a.width]
        x.durations = t[a.width :]
    if not a.width:
        lst.pop()
    return x


def paths(records, primary, selected=None):
    top, bot, end, result, owner, wanted, b, s = initial(records, primary, selected)
    for a in top + bot:
        if a.port():
            a.durations = [a.time] * a.width
    actions = z = count = splits = repeated = 0
    port_losses = port_steps = inner_losses = 0
    while top:
        count += combine_ports(top) + combine_ports(bot)
        x, y = top[-1], bot[-1]
        assert x is not y
        domain = x.width > y.width
        win, order = (x, bot) if domain else (y, top)
        if x.width != y.width and not win.port():
            D, q, losers = 0, 0, []
            for a in reversed(order):
                if a is win:
                    q = (win.width - 1) // D
                    break
                if D + a.width >= win.width:
                    break
                losers.append(a)
                D += a.width
            assert losers
            d = p = 0
            for a in losers:
                if d + a.width >= win.width - q * D:
                    break
                p += 1
                d += a.width
            orig = win.width
            win.width -= q * D + d
            todo, retained = [], []
            for h, j, t in win.marks:
                if j < win.width:
                    retained.append((h, j, t))
                else:
                    lap, depth = divmod(orig - 1 - j, D)
                    todo.append((h, lap, depth, t))
            win.marks = retained
            before = 0
            for i, a in enumerate(losers):
                k = q + (i < p)
                actions += 1
                repeated += k - 1
                if a.port():
                    port_losses += k * a.width
                    port_steps += k
                else:
                    inner_losses += k
                if not domain:
                    a.marks = [(h, j, t + k * win.time) for h, j, t in a.marks]
                for h, lap, depth, t in todo:
                    if before <= depth < before + a.width:
                        j = a.width - 1 - (depth - before)
                        off = times(a)[j] + lap * win.time if domain else (k - 1 - lap) * win.time
                        a.marks.append((h, j, t + off))
                if a.port():
                    a.durations = [v + k * win.time for v in a.durations]
                else:
                    a.time += k * win.time
                before += a.width
            if p:
                tail = order[-p:]
                del order[-p:]
                after = order.index(win) + 1
                order[after:after] = tail
            continue
        take = min(x.width, y.width)
        splits += int(x.width != y.width)
        if x.port() != y.port():
            # The internal arrow retires at the final unit tie.
            port_losses += take - 1
        actions += 1
        xo, yi = cut(top, take), cut(bot, take)
        left = times(yi)
        wt = [u + v for u, v in zip(left, times(xo))]
        joint = Arrow(
            take, wt[0], yi.start, xo.stop, yi.marks + [(h, j, t + left[j]) for h, j, t in xo.marks]
        )
        if joint.port():
            joint.durations = wt
        else:
            assert min(wt) == max(wt)
        if not joint.start:
            top[top.index(y)] = joint
        if not joint.stop:
            bot[bot.index(x)] = joint
        if joint.start and joint.stop:
            z += 1
            for i in reversed(range(take)):
                h, e = joint.start[i], joint.stop[i]
                result[h] = (wt[i], e, end[e])
            for h, j, t in joint.marks:
                assert h not in owner
                owner[h] = joint.start[j], t
    assert not bot and set(result) == set(end.values()) and set(owner) == wanted
    assert actions + repeated == b + z + inner_losses + port_steps
    return (
        result,
        owner,
        dict(
            port_losses=port_losses,
            port_steps=port_steps,
            inner=inner_losses,
            actions=actions,
            z=z,
            splits=splits,
            merges=count,
            revisits=repeated,
        ),
    )

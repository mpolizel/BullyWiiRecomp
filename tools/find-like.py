"""Finds in one game the functions known in another, by comparing their code.

    python tools/find-like.py <known main.dol> <its code/> <new main.dol> <its code/> <address>... [=<data address>...]

`code/` is what `sb4 recompile` makes (its table has where the functions start). The console's
libraries are linked into every game from much the same sources, so a function of theirs differs
between games in the addresses it uses and sometimes in version. Prints for each address the best
matches: how alike (1 is the same but for addresses), and where an address within the function
lies. For `=<data address>` (reached from r2, r13 or `lis`) it prints what the new game's matching
functions use in its place, and how many of them agree.
"""
import re, struct, sys, difflib
from bisect import bisect_right

def dol(path):
    d = open(path, 'rb').read(); u = struct.unpack('>64I', d[:256])
    return [(u[18+i], d[u[i]:u[i]+u[36+i]]) for i in range(18) if u[36+i]], d

class Game:
    def __init__(self, path, code):
        self.sections, _ = dol(path)
        text = open(code + '/table/src/lib.rs', encoding='utf-8').read()
        self.at = [int(a, 16) for a in re.findall(r'^    \((0x[0-9a-f]+), sb4_code_', text, re.M)]
    def words(self, addr, end):
        for base, data in self.sections:
            if base <= addr < base + len(data):
                end = min(end, base + len(data)); return struct.unpack('>%dI' % ((end-addr)//4), data[addr-base:end-base])
        return ()
    def start(self, addr): return self.at[bisect_right(self.at, addr) - 1]
    def function(self, start):
        i = bisect_right(self.at, start); end = self.at[i] if i < len(self.at) else start + 0x4000
        w = list(self.words(start, min(end, start + 0x8000)))
        while w and w[-1] == 0: w.pop()
        return w

def refs(game, start, words):
    """(instruction's place, address) of each address a function makes: from r13, r2 or a `lis`."""
    high = {}
    for k, w in enumerate(words):
        op, rt, ra, imm = w >> 26, w >> 21 & 31, w >> 16 & 31, (w & 0xffff) - ((w & 0x8000) << 1)
        if op == 15 and ra == 0: high[rt] = (w & 0xffff) << 16; continue
        if op == 14 or op >= 32:
            base = game.r[ra] if ra in game.r else high.get(ra) if ra else None
            if base is not None: yield k, (base + imm) & 0xffffffff
            if op == 14 and ra in high: high[rt] = high[ra] + imm
            elif op == 14 or 32 <= op < 36 or 40 <= op < 44: high.pop(rt, None)

def shape(w):
    """What an instruction does, without addresses: of an immediate, only small ones are kept."""
    op = w >> 26
    if op == 18: return (op, w & 3)
    if op == 16: return w
    if op in (19, 31, 63, 59, 4): return w
    ra = w >> 16 & 31
    if op == 15: return (op, w >> 21 & 31, 'hi' if ra == 0 and (w & 0xffff) >= 0x8000 else w & 0xffff)
    if op >= 32 or op == 14:
        return (op, w >> 21 & 31, ra, 'sda' if ra in (2, 13) else '?' if (w & 0xffff) >= 0x0800 and (w & 0xffff) < 0xf800 else w & 0xffff)
    return w

def small_data(game, entry):
    """r13 and r2, as the program's first function loads them."""
    for a in range(entry, entry + 0x400, 4):
        w = game.words(a, a + 8)
        if len(w) == 2 and w[0] >> 26 == 15 and w[0] >> 21 & 31 in (2, 13) and w[1] >> 26 == 24:
            game.r[w[0] >> 21 & 31] = (w[0] & 0xffff) << 16 | w[1] & 0xffff

def like(mine, shapes, bags):
    bag, n = set(mine), len(mine)
    near = sorted((-len(bag & bags[a]) / (len(bag | bags[a]) or 1), a) for a, s in shapes.items() if n * .5 <= len(s) <= n * 2 + 4)[:12]
    return sorted(((difflib.SequenceMatcher(None, mine, shapes[a], False).ratio(), a) for _, a in near), reverse=True)

def data(old, new, shapes, bags, addr):
    votes = {}
    for f in old.at:
        words = old.function(f); used = [k for k, a in refs(old, f, words) if a == addr]
        if not used or len(words) < 6: continue
        mine = [shape(w) for w in words]; ratio, g = like(mine, shapes, bags)[0]
        if ratio < .8: continue
        there = dict(refs(new, g, new.function(g)))
        for _, i1, i2, j1, j2 in difflib.SequenceMatcher(None, mine, shapes[g], False).get_opcodes():
            for k in used:
                if i1 <= k < i2 and i2 - i1 == j2 - j1 and j1 + k - i1 in there: votes.setdefault(there[j1 + k - i1], []).append('%08x' % f)
    print('=%08x  ' % addr + '  '.join('%08x (%d: %s)' % (a, len(v), ' '.join(v[:3])) for a, v in sorted(votes.items(), key=lambda x: -len(x[1]))[:4]))

def main():
    old, new = Game(*sys.argv[1:3]), Game(*sys.argv[3:5])
    for g, path in ((old, sys.argv[1]), (new, sys.argv[3])):
        g.r = {}; small_data(g, struct.unpack('>I', dol(path)[1][0xe0:0xe4])[0])
        print('%s: r2 %08x r13 %08x' % (path, g.r.get(2, 0), g.r.get(13, 0)))
    shapes = {a: [shape(w) for w in new.function(a)] for a in new.at}
    bags = {a: set(s) for a, s in shapes.items()}
    for word in sys.argv[5:]:
        if word[0] == '=': data(old, new, shapes, bags, int(word[1:], 16)); continue
        addr = int(word, 16); start = old.start(addr); mine = [shape(w) for w in old.function(start)]
        n = len(mine); best = like(mine, shapes, bags)[:3]
        inside = ''
        if addr != start and best:
            for tag, i1, i2, j1, _ in difflib.SequenceMatcher(None, mine, shapes[best[0][1]], False).get_opcodes():
                k = (addr - start) // 4
                if i1 <= k < i2: inside = ' -> %08x (%s)' % (best[0][1] + 4 * (j1 + k - i1), tag)
        print('%08x %4d instructions: ' % (addr, n) + '  '.join('%08x %.2f (%d)' % (a, r, len(shapes[a])) for r, a in best) + inside)

if __name__ == '__main__': main()

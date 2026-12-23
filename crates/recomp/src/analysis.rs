//! Function discovery.
//!
//! The executable carries no symbols, so function boundaries are recovered from the code itself:
//!
//! 1. **Call entries**: the program entry point and every `bl` target.
//! 2. **Gap entries**: after tracing everything reachable from call entries, the first untraced
//!    instruction after traced code starts a new function (this finds functions that are only
//!    reached through vtables or callbacks, since functions are laid out back to back).
//! 3. **Pointer entries**: code addresses stored in data or built by `lis`/`addi` that are not
//!    already entries and are not switch-table targets. These get their own function so an
//!    indirect call to them always resolves.
//!
//! A function's body is every instruction reachable from its entry by jumps and fallthrough. A
//! jump to another call or gap entry is a tail call and ends the body there. Bodies may overlap
//! (shared tails are duplicated), which keeps every choice here safe: a wrong guess costs code
//! size, never correctness.

use sb4_dol::{Dol, SectionKind};
use sb4_ppc::{Ins, Op, spr};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// How a function entry was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryKind {
    /// The program entry point or the target of a `bl`.
    Call,
    /// The first instruction after the end of the preceding function.
    Gap,
    /// Referenced only by a code address in data or one built by `lis`/`addi`.
    Pointer,
}

/// A recovered switch table: the `bctr` that uses it dispatches to one of `targets`.
#[derive(Clone, Debug)]
pub struct JumpTable {
    pub table: u32,
    pub targets: Vec<u32>,
}

/// A run of instructions `[start, end)` entered only at `start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub entry: u32,
    pub kind: EntryKind,
    /// Sorted by address.
    pub blocks: Vec<Block>,
}

impl Function {
    pub fn instruction_count(&self) -> u32 {
        self.blocks.iter().map(|b| (b.end - b.start) / 4).sum()
    }
}

/// All text sections as one word-addressed image.
pub struct Code {
    lo: u32,
    words: Vec<u32>,
    is_code: Vec<bool>,
    /// `blr`s that jump to an address worked out from the code's own words (see
    /// [`Code::worked_out_jump`]): the `blr`'s address → where it goes.
    jumps: HashMap<u32, u32>,
}

impl Code {
    pub fn new(dol: &Dol) -> Code {
        let lo = dol.text_sections().map(|s| s.address).min().unwrap_or(0) & !3;
        let hi = dol.text_sections().map(|s| s.end()).max().unwrap_or(0);
        let len = ((hi - lo) / 4) as usize;
        let mut code = Code { lo, words: vec![0; len], is_code: vec![false; len], jumps: HashMap::new() };
        for section in dol.text_sections() {
            for (addr, word) in dol.words(section) {
                let i = ((addr - lo) / 4) as usize;
                code.words[i] = word;
                code.is_code[i] = true;
            }
        }
        let mut jumps = HashMap::new();
        for (addr, word) in code.iter() {
            if let Some(start) = code.pc_load(&Ins::new(word, addr))
                && let Some((blr, target)) = code.worked_out_jump(addr + 4, start)
            {
                jumps.insert(blr, target);
            }
        }
        code.jumps = jumps;
        code
    }

    /// How many `blr`s are jumps worked out from the code's own words.
    pub fn worked_out_jumps(&self) -> usize {
        self.jumps.len()
    }

    /// Where the `blr` at `addr` goes, if it is a jump worked out from the code's own words.
    pub fn jump(&self, addr: u32) -> Option<u32> {
        self.jumps.get(&addr).copied()
    }

    /// From the `mflr` a `bl` over data lands on (at `start`, the `bl`'s next address in LR),
    /// follows the straight run of code after it to a `blr`, keeping the values it can know: the
    /// registers, words of the stack frame, and words of the code itself. If the address the
    /// `blr` goes to is known and is code, the `blr` is a jump there, not a return. An obfuscator
    /// (Kirby's Return to Dreamland's) hides its jumps so: an address taken from words of data
    /// beside the code, added to and xored, put in LR. Anything else it cannot follow, nothing.
    fn worked_out_jump(&self, lr: u32, start: u32) -> Option<(u32, u32)> {
        let mut gpr: [Option<u32>; 32] = [None; 32];
        let mut lr = Some(lr);
        // Only an address put in LR by the code itself: a plain `blr` there is still a return.
        let mut moved = false;
        let mut frame: HashMap<i32, Option<u32>> = HashMap::new();
        let mut pc = start;
        for _ in 0..256 {
            let w = self.word(pc)?;
            let (op, d, a, b) = (w >> 26, ((w >> 21) & 31) as usize, ((w >> 16) & 31) as usize, ((w >> 11) & 31) as usize);
            let simm = (w & 0xFFFF) as u16 as i16 as i32;
            let uimm = w & 0xFFFF;
            let base = |gpr: &[Option<u32>; 32]| if a == 0 { Some(0) } else { gpr[a] };
            match op {
                14 => gpr[d] = base(&gpr).map(|v| v.wrapping_add(simm as u32)),
                15 => gpr[d] = base(&gpr).map(|v| v.wrapping_add((simm as u32) << 16)),
                24 => gpr[a] = gpr[d].map(|v| v | uimm),
                25 => gpr[a] = gpr[d].map(|v| v | (uimm << 16)),
                26 => gpr[a] = gpr[d].map(|v| v ^ uimm),
                27 => gpr[a] = gpr[d].map(|v| v ^ (uimm << 16)),
                21 => {
                    // rlwinm
                    let (sh, mb, me) = ((w >> 11) & 31, (w >> 6) & 31, (w >> 1) & 31);
                    let mask = if mb <= me { (u32::MAX >> mb) & (u32::MAX << (31 - me)) } else { (u32::MAX >> mb) | (u32::MAX << (31 - me)) };
                    if w & 1 != 0 {
                        return None;
                    }
                    gpr[a] = gpr[d].map(|v| v.rotate_left(sh) & mask);
                }
                32 => {
                    gpr[d] = if a == 1 {
                        frame.get(&simm).copied().flatten()
                    } else {
                        base(&gpr).and_then(|at| self.word(at.wrapping_add(simm as u32)))
                    }
                }
                36 => {
                    if a == 1 {
                        frame.insert(simm, gpr[d]);
                    } else if a == d {
                        return None;
                    }
                }
                31 => {
                    let xo = (w >> 1) & 0x3FF;
                    if w & 1 != 0 && xo != 444 {
                        return None;
                    }
                    let both = |f: fn(u32, u32) -> u32, x: Option<u32>, y: Option<u32>| x.zip(y).map(|(x, y)| f(x, y));
                    match xo {
                        266 => gpr[d] = both(u32::wrapping_add, gpr[a], gpr[b]),
                        40 => gpr[d] = both(|x, y| y.wrapping_sub(x), gpr[a], gpr[b]),
                        316 => gpr[a] = both(|x, y| x ^ y, gpr[d], gpr[b]),
                        444 if w & 1 == 0 => gpr[a] = both(|x, y| x | y, gpr[d], gpr[b]),
                        28 => gpr[a] = both(|x, y| x & y, gpr[d], gpr[b]),
                        339 if (w >> 11) & 0x3FF == 8 << 5 => gpr[d] = lr,
                        467 if (w >> 11) & 0x3FF == 8 << 5 => {
                            lr = gpr[d];
                            moved = true;
                        }
                        _ => return None,
                    }
                }
                18 => {
                    let ins = Ins::new(w, pc);
                    let target = self.pc_load(&ins)?;
                    lr = Some(pc + 4);
                    moved = false;
                    pc = target;
                    continue;
                }
                19 if w == 0x4E80_0020 => {
                    let target = lr.filter(|_| moved)?;
                    return self.contains(target).then_some((pc, target));
                }
                _ => return None,
            }
            if d == 1 && matches!(op, 14 | 15 | 32) {
                return None;
            }
            pc += 4;
        }
        None
    }

    fn index(&self, addr: u32) -> Option<usize> {
        if addr & 3 != 0 || addr < self.lo {
            return None;
        }
        let i = ((addr - self.lo) / 4) as usize;
        (i < self.words.len() && self.is_code[i]).then_some(i)
    }

    /// True if `addr` is a word-aligned address inside a text section.
    pub fn contains(&self, addr: u32) -> bool {
        self.index(addr).is_some()
    }

    pub fn word(&self, addr: u32) -> Option<u32> {
        self.index(addr).map(|i| self.words[i])
    }

    pub fn ins(&self, addr: u32) -> Option<Ins> {
        self.word(addr).map(|w| Ins::new(w, addr))
    }

    /// Where a `bl` that only reads where its data is goes on: a `bl` a few words forward, over
    /// words of data, onto `mflr rN`, which takes their address. An obfuscator (Kirby's Return to
    /// Dreamland's code checks) writes it so; a compiler's call lands on `mflr r0` or `stwu`, and
    /// never that close.
    pub fn pc_load(&self, ins: &Ins) -> Option<u32> {
        if ins.op != Op::B || !ins.lk() {
            return None;
        }
        let target = ins.branch_target()?;
        let ahead = target.wrapping_sub(ins.addr);
        let word = self.word(target)?;
        let mflr = word & 0xFC1F_FFFF == 0x7C08_02A6 && (word >> 21) & 31 >= 14;
        (ahead > 4 && ahead <= 0x40 && mflr).then_some(target)
    }

    /// Iterates `(address, word)` over every code word in address order.
    pub fn iter(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.words
            .iter()
            .enumerate()
            .filter(|&(i, _)| self.is_code[i])
            .map(|(i, &w)| (self.lo + 4 * i as u32, w))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub call_entries: usize,
    pub gap_entries: usize,
    pub pointer_entries: usize,
    pub jump_tables: usize,
    pub jump_table_targets: usize,
    /// `bctr` instructions with no recovered table: emitted as indirect tail calls.
    pub indirect_jumps: Vec<u32>,
    pub blocks: usize,
    /// Instructions emitted across all functions (shared tails count once per function).
    pub emitted_instructions: u64,
    /// Distinct instructions reached.
    pub covered_instructions: u64,
    pub largest_function: (u32, u32),
}

pub struct Analysis {
    pub code: Code,
    pub entries: BTreeMap<u32, EntryKind>,
    /// Keyed by the address of the `bctr`.
    pub jump_tables: HashMap<u32, JumpTable>,
    pub functions: Vec<Function>,
    pub stats: Stats,
}

/// What one instruction does to control flow, as far as tracing is concerned.
enum Flow {
    /// Continue to the next instruction.
    Next,
    /// Continue to the next instruction; also may jump to this address.
    Branch(u32),
    /// Jump to this address; the next instruction is not reached from here.
    Jump(u32),
    /// Dispatch through a recovered switch table.
    Switch,
    /// Control leaves the function (return, indirect jump, trap, undecodable).
    Stop,
}

fn flow(code: &Code, ins: &Ins, has_table: bool) -> Flow {
    if let Some(target) = code.pc_load(ins).or_else(|| code.jump(ins.addr)) {
        return Flow::Jump(target);
    }
    match ins.op {
        Op::Illegal | Op::Rfi => Flow::Stop,
        Op::B if !ins.lk() => Flow::Jump(ins.branch_target().unwrap()),
        Op::Bc if !ins.lk() => {
            let target = ins.branch_target().unwrap();
            if ins.branch_always() { Flow::Jump(target) } else { Flow::Branch(target) }
        }
        Op::Bclr if !ins.lk() && ins.branch_always() => Flow::Stop,
        Op::Bcctr if !ins.lk() && ins.branch_always() => {
            if has_table { Flow::Switch } else { Flow::Stop }
        }
        _ => Flow::Next,
    }
}

impl Analysis {
    pub fn run(dol: &Dol) -> Analysis {
        Analysis::run_with(dol, &[])
    }

    /// Runs discovery. `extra_entries` are addresses that must be callable by address even though
    /// nothing in the executable points at them (for example, the point where a suspended thread
    /// resumes). They get their own function but do not split the function they sit in.
    pub fn run_with(dol: &Dol, extra_entries: &[u32]) -> Analysis {
        let code = Code::new(dol);
        let mut entries: BTreeMap<u32, EntryKind> = BTreeMap::new();

        // 1. Call entries.
        if code.contains(dol.entry) {
            entries.insert(dol.entry, EntryKind::Call);
        }
        for (addr, word) in code.iter() {
            let ins = Ins::new(word, addr);
            if matches!(ins.op, Op::B | Op::Bc) && ins.lk() {
                let target = ins.branch_target().unwrap();
                // `bl` to the very next instruction only reads the program counter, and one over
                // a few words of data where they are (`Code::pc_load`).
                if target != addr + 4 && code.pc_load(&ins).is_none() && code.contains(target) && code.word(target) != Some(0) {
                    entries.insert(target, EntryKind::Call);
                }
            }
        }

        // Trace reachability from the call entries, recovering switch tables on the way.
        let mut visited = vec![false; code.words.len()];
        let mut jump_tables: HashMap<u32, JumpTable> = HashMap::new();
        let mut indirect_jumps: BTreeSet<u32> = BTreeSet::new();
        let mut trace = |seed: u32, visited: &mut Vec<bool>| {
            let mut work = vec![seed];
            while let Some(start) = work.pop() {
                let mut pc = start;
                while let Some(i) = code.index(pc) {
                    if visited[i] {
                        break;
                    }
                    visited[i] = true;
                    let ins = Ins::new(code.words[i], pc);
                    if ins.op == Op::Bcctr && !ins.lk() && ins.branch_always() {
                        match recover_jump_table(&code, dol, pc) {
                            Some(table) => {
                                work.extend(table.targets.iter().copied());
                                jump_tables.insert(pc, table);
                            }
                            None => {
                                indirect_jumps.insert(pc);
                            }
                        }
                        break;
                    }
                    match flow(&code, &ins, false) {
                        Flow::Next => {}
                        Flow::Branch(t) => work.push(t),
                        Flow::Jump(t) => {
                            work.push(t);
                            break;
                        }
                        Flow::Switch | Flow::Stop => break,
                    }
                    pc += 4;
                }
            }
        };
        let seeds: Vec<u32> = entries.keys().copied().collect();
        for seed in seeds {
            trace(seed, &mut visited);
        }

        // 2. Gap entries: sweep in address order; each untraced non-zero word starts a function.
        // (The data a `bl` jumps over is not one.)
        let mut inline_data = vec![false; code.words.len()];
        for (addr, word) in code.iter() {
            if let Some(target) = code.pc_load(&Ins::new(word, addr)) {
                for a in (addr + 4..target).step_by(4) {
                    if let Some(i) = code.index(a) {
                        inline_data[i] = true;
                    }
                }
            }
        }
        for i in 0..code.words.len() {
            if code.is_code[i] && !visited[i] && !inline_data[i] && code.words[i] != 0 {
                let addr = code.lo + 4 * i as u32;
                entries.entry(addr).or_insert(EntryKind::Gap);
                trace(addr, &mut visited);
            }
        }
        drop(trace);

        // 3. Pointer entries.
        let table_targets: BTreeSet<u32> =
            jump_tables.values().flat_map(|t| t.targets.iter().copied()).collect();
        let mut pointers = address_pairs(&code);
        for section in dol.sections.iter().filter(|s| s.kind == SectionKind::Data) {
            for (_, word) in dol.words(section) {
                if code.contains(word) {
                    pointers.insert(word);
                }
            }
        }
        for addr in pointers {
            if !table_targets.contains(&addr) && code.word(addr) != Some(0) {
                entries.entry(addr).or_insert(EntryKind::Pointer);
            }
        }
        for &addr in extra_entries {
            if code.contains(addr) {
                entries.entry(addr).or_insert(EntryKind::Pointer);
            }
        }

        let mut analysis = Analysis {
            code,
            entries,
            jump_tables,
            functions: Vec::new(),
            stats: Stats::default(),
        };
        analysis.build_functions();

        let stats = &mut analysis.stats;
        stats.indirect_jumps = indirect_jumps.into_iter().collect();
        stats.covered_instructions = visited.iter().filter(|&&v| v).count() as u64;
        stats.jump_tables = analysis.jump_tables.len();
        stats.jump_table_targets = table_targets.len();
        for kind in analysis.entries.values() {
            match kind {
                EntryKind::Call => stats.call_entries += 1,
                EntryKind::Gap => stats.gap_entries += 1,
                EntryKind::Pointer => stats.pointer_entries += 1,
            }
        }
        analysis
    }

    /// True if a jump to `addr` leaves the current function as a tail call.
    pub fn is_boundary(&self, addr: u32) -> bool {
        matches!(self.entries.get(&addr), Some(EntryKind::Call | EntryKind::Gap))
    }

    fn build_functions(&mut self) {
        let entries: Vec<(u32, EntryKind)> = self.entries.iter().map(|(&a, &k)| (a, k)).collect();
        let mut functions = Vec::with_capacity(entries.len());
        for (entry, kind) in entries {
            let blocks = self.function_blocks(entry);
            let count: u32 = blocks.iter().map(|b| (b.end - b.start) / 4).sum();
            self.stats.blocks += blocks.len();
            self.stats.emitted_instructions += count as u64;
            if count > self.stats.largest_function.1 {
                self.stats.largest_function = (entry, count);
            }
            functions.push(Function { entry, kind, blocks });
        }
        self.functions = functions;
    }

    /// Collects the body of the function at `entry` and splits it into blocks.
    fn function_blocks(&self, entry: u32) -> Vec<Block> {
        let mut seen: BTreeSet<u32> = BTreeSet::new();
        let mut leaders: BTreeSet<u32> = BTreeSet::from([entry]);
        let mut work = vec![entry];
        // A jump stays inside the function unless it lands on another function's entry.
        let internal = |t: u32| (t == entry || !self.is_boundary(t)) && self.code.contains(t);

        while let Some(start) = work.pop() {
            let mut pc = start;
            loop {
                if seen.contains(&pc) || (pc != entry && self.is_boundary(pc)) {
                    break;
                }
                let Some(ins) = self.code.ins(pc) else { break };
                seen.insert(pc);
                let mut jump = |t: u32| {
                    if internal(t) {
                        leaders.insert(t);
                        work.push(t);
                    }
                };
                match flow(&self.code, &ins, self.jump_tables.contains_key(&pc)) {
                    Flow::Next => {}
                    Flow::Branch(t) => jump(t),
                    Flow::Jump(t) => {
                        jump(t);
                        break;
                    }
                    Flow::Switch => {
                        for &t in &self.jump_tables[&pc].targets {
                            jump(t);
                        }
                        break;
                    }
                    Flow::Stop => break,
                }
                pc += 4;
            }
        }

        let mut blocks = Vec::new();
        let mut current: Option<Block> = None;
        for &addr in &seen {
            match &mut current {
                Some(block) if block.end == addr && !leaders.contains(&addr) => block.end += 4,
                _ => {
                    blocks.extend(current.take());
                    current = Some(Block { start: addr, end: addr + 4 });
                }
            }
        }
        blocks.extend(current);
        blocks
    }
}

/// Finds code addresses built by `lis rX, hi` followed shortly by `addi`/`ori` on the same
/// register: how the compiler loads a function's address to pass as a callback.
fn address_pairs(code: &Code) -> BTreeSet<u32> {
    const WINDOW: u32 = 16 * 4;
    let mut found = BTreeSet::new();
    let mut high: [Option<(u32, u32)>; 32] = [None; 32];
    for (addr, word) in code.iter() {
        let ins = Ins::new(word, addr);
        match ins.op {
            Op::Addis if ins.a() == 0 => high[ins.d()] = Some((ins.uimm() << 16, addr)),
            Op::Addi if ins.a() != 0 => {
                if let Some((hi, at)) = high[ins.a()] {
                    let value = hi.wrapping_add(ins.simm() as u32);
                    if addr - at <= WINDOW && code.contains(value) {
                        found.insert(value);
                    }
                }
                high[ins.d()] = None;
            }
            Op::Ori => {
                if let Some((hi, at)) = high[ins.d()] {
                    let value = hi | ins.uimm();
                    if addr - at <= WINDOW && code.contains(value) {
                        found.insert(value);
                    }
                }
                high[ins.a()] = None;
            }
            Op::B | Op::Bc | Op::Bclr | Op::Bcctr => high = [None; 32],
            _ => {}
        }
    }
    found
}

/// Recovers the switch table behind a `bctr` by matching the compiler's dispatch sequence:
///
/// ```text
/// cmplwi  rI, N              ; bound: N + 1 entries
/// bgt     default
/// lis     rT, table@ha       ; or: addi rT, rBase, offset   with rBase set up in the prologue
/// slwi    rI, rI, 2
/// addi    rT, rT, table@l
/// lwzx    rX, rT, rI
/// mtctr   rX
/// bctr
/// ```
///
/// Candidate table addresses are checked against the data: every entry (up to the bound) must be
/// a code address close to the `bctr`.
fn recover_jump_table(code: &Code, dol: &Dol, bctr: u32) -> Option<JumpTable> {
    let back = |from: u32, k: u32| from.checked_sub(4 * k).and_then(|a| code.ins(a));

    // The register moved to CTR, within a few instructions of the jump.
    let mtctr = (1..=3).filter_map(|k| back(bctr, k)).find(|i| i.op == Op::Mtspr && i.spr() == spr::CTR)?;
    let ctr_reg = mtctr.d();

    // It must have been loaded by an indexed load; anything else is a virtual call or a
    // function-pointer tail call.
    let mut load = None;
    for k in 1..=4 {
        let ins = back(mtctr.addr, k)?;
        if ins.op == Op::Lwzx && ins.d() == ctr_reg {
            load = Some(ins);
            break;
        }
        let writes_d = matches!(ins.op, Op::Lwz | Op::Lwzu | Op::Lwzux | Op::Addi | Op::Addis | Op::Lbz | Op::Lhz);
        if (writes_d && ins.d() == ctr_reg) || (ins.op == Op::Or && ins.a() == ctr_reg) {
            return None;
        }
    }
    let load = load?;

    // Bound: `cmplwi` followed by `bgt`, just before the dispatch.
    let mut bound = None;
    let mut saw_gt_branch = false;
    for k in 1..=16 {
        let Some(ins) = back(load.addr, k) else { break };
        match ins.op {
            Op::Bc if ins.bo() & 0x1E == 0x0C && ins.bi() & 3 == 1 => saw_gt_branch = true,
            Op::Cmpli if saw_gt_branch => {
                bound = Some(ins.uimm() + 1);
                break;
            }
            Op::Bclr | Op::Bcctr | Op::B => break,
            _ => {}
        }
    }

    // Table address: one of the load's two registers holds it.
    let mut candidates: Vec<u32> = Vec::new();
    for reg in [load.a(), load.b()] {
        for k in 1..=8 {
            let Some(ins) = back(load.addr, k) else { break };
            if ins.op == Op::Addi && ins.d() == reg && ins.a() != 0 {
                let offset = ins.simm() as u32;
                candidates.extend(constant_defs(code, ins.addr, ins.a()).into_iter().map(|v| v.wrapping_add(offset)));
                break;
            }
            if ins.op == Op::Addis && ins.d() == reg && ins.a() == 0 {
                candidates.push(ins.uimm() << 16);
                break;
            }
        }
    }

    candidates.into_iter().find_map(|table| {
        read_jump_table(code, dol, table, bound, bctr).map(|targets| JumpTable { table, targets })
    })
}

/// Constants a register may hold before `from`, nearest definition first: `lis reg, hi`
/// optionally completed by `addi reg, reg, lo`. Scans straight back through the code, so the
/// caller must validate what it finds.
fn constant_defs(code: &Code, from: u32, reg: usize) -> Vec<u32> {
    const LIMIT: u32 = 4096;
    let mut out = Vec::new();
    let mut low: Option<(u32, u32)> = None;
    for k in 1..=LIMIT {
        let Some(ins) = from.checked_sub(4 * k).and_then(|a| code.ins(a)) else { break };
        match ins.op {
            Op::Addi if ins.d() == reg && ins.a() == reg => low = Some((ins.simm() as u32, ins.addr)),
            Op::Addis if ins.d() == reg && ins.a() == 0 => {
                let hi = ins.uimm() << 16;
                out.push(match low.take() {
                    Some((lo, at)) if at - ins.addr <= 32 => hi.wrapping_add(lo),
                    _ => hi,
                });
                if out.len() == 4 {
                    break;
                }
            }
            _ => {}
        }
    }
    out
}

/// Reads switch-table entries at `table`, or `None` if it does not look like a table for the
/// jump at `bctr`.
fn read_jump_table(code: &Code, dol: &Dol, table: u32, bound: Option<u32>, bctr: u32) -> Option<Vec<u32>> {
    const MAX_ENTRIES: u32 = 2048;
    const MAX_DISTANCE: u32 = 0x1_0000;
    if dol.section_at(table).map(|s| s.kind) != Some(SectionKind::Data) {
        return None;
    }
    let mut targets = Vec::new();
    for k in 0..bound.unwrap_or(MAX_ENTRIES).min(MAX_ENTRIES) {
        let entry = dol.read_u32(table.wrapping_add(4 * k));
        let valid = entry.is_some_and(|e| code.contains(e) && e.abs_diff(bctr) < MAX_DISTANCE);
        if !valid {
            if bound.is_some() {
                return None;
            }
            break;
        }
        targets.push(entry.unwrap());
    }
    // Without a bound, a single plausible entry is too weak to trust.
    let enough = if bound.is_some() { !targets.is_empty() } else { targets.len() >= 2 };
    enough.then_some(targets)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: u32 = 0x8000_4000;
    const DATA: u32 = 0x8000_5000;

    fn dol(text: &[u32], data: &[u32]) -> Dol {
        let mut d = vec![0u8; 0x100];
        let put = |d: &mut Vec<u8>, off: usize, v: u32| d[off..off + 4].copy_from_slice(&v.to_be_bytes());
        put(&mut d, 0x00, 0x100);
        put(&mut d, 0x48, BASE);
        put(&mut d, 0x90, 4 * text.len() as u32);
        if !data.is_empty() {
            put(&mut d, 0x1C, 0x100 + 4 * text.len() as u32);
            put(&mut d, 0x64, DATA);
            put(&mut d, 0xAC, 4 * data.len() as u32);
        }
        put(&mut d, 0xE0, BASE);
        for w in text.iter().chain(data) {
            d.extend(w.to_be_bytes());
        }
        Dol::parse(d).unwrap()
    }

    const BLR: u32 = 0x4E80_0020;
    const NOP: u32 = 0x6000_0000;

    fn b(from: u32, to: u32) -> u32 {
        0x4800_0000 | (to.wrapping_sub(from) & 0x03FF_FFFC)
    }
    fn bl(from: u32, to: u32) -> u32 {
        b(from, to) | 1
    }
    fn beq(from: u32, to: u32) -> u32 {
        0x4182_0000 | (to.wrapping_sub(from) & 0xFFFC)
    }

    fn starts(f: &Function) -> Vec<u32> {
        f.blocks.iter().map(|b| b.start - BASE).collect()
    }

    #[test]
    fn calls_gaps_and_blocks() {
        // 00: f0: beq +0xC ; 04: nop ; 08: bl f2 ; 0C: blr
        // 10: f1 (gap): nop ; 14: blr
        // 18: f2 (call): blr
        let text = [beq(0, 0xC), NOP, bl(8, 0x18), BLR, NOP, BLR, BLR];
        let a = Analysis::run(&dol(&text, &[]));
        let kinds: Vec<_> = a.entries.iter().map(|(&addr, &k)| (addr - BASE, k)).collect();
        assert_eq!(kinds, vec![(0, EntryKind::Call), (0x10, EntryKind::Gap), (0x18, EntryKind::Call)]);
        let f0 = &a.functions[0];
        assert_eq!(starts(f0), vec![0, 0xC], "split at the branch target only");
        assert_eq!(f0.blocks[0].end - BASE, 0xC);
        assert_eq!(f0.instruction_count(), 4);
        assert_eq!(a.stats.covered_instructions, 7);
    }

    #[test]
    fn a_bl_over_data_onto_mflr_only_reads_where_the_data_is() {
        // 00: f0: bl 0x0C (over two words of data) ; 04, 08: data ; 0C: mflr r18 ; 10: blr
        // 14: f1: bl 0x1C ; 18: blr ; 1C: f2: mflr r0 ; 20: blr     (a compiler's call)
        let mflr = |r: u32| 0x7C08_02A6 | (r << 21);
        let text = [bl(0, 0xC), 0xFF1A_65B0, 0x8046_F564, mflr(18), BLR, bl(0x14, 0x1C), BLR, mflr(0), BLR];
        let a = Analysis::run(&dol(&text, &[]));
        let kinds: Vec<_> = a.entries.iter().map(|(&addr, &k)| (addr - BASE, k)).collect();
        assert_eq!(kinds, vec![(0, EntryKind::Call), (0x14, EntryKind::Gap), (0x1C, EntryKind::Call)], "no function in the data or at the mflr");
        let f0 = &a.functions[0];
        assert_eq!(starts(f0), vec![0, 0xC], "the bl jumps on within its function");
        assert_eq!(f0.instruction_count(), 3);
    }

    #[test]
    fn a_blr_to_an_address_taken_from_the_code_is_a_jump() {
        // 00: bl 0x0C (over two words) ; 04: data: where to go (0x1C) ; 08: data
        // 0C: mflr r20 ; 10: lwz r24, 0(r20) ; 14: mtlr r24 ; 18: blr (a jump to 0x1C)
        // 1C: nop ; 20: blr (a return)
        let text = [bl(0, 0xC), BASE + 0x1C, 0, 0x7E88_02A6, 0x8314_0000, 0x7F08_03A6, BLR, NOP, BLR];
        let a = Analysis::run(&dol(&text, &[]));
        assert_eq!(a.code.jump(BASE + 0x18), Some(BASE + 0x1C));
        assert_eq!(a.code.jump(BASE + 0x20), None);
        assert_eq!(a.entries.len(), 1, "nothing after the jump starts a function");
        assert_eq!(starts(&a.functions[0]), vec![0, 0xC, 0x1C]);
    }

    #[test]
    fn tail_call_ends_body_and_shared_tail_is_duplicated() {
        // 00: f0: bl f1 ; 04: b f1          (tail call to a call entry: not included)
        // 08: f1: beq +8 → 0x10 ; 0C: blr ; 10: nop ; 14: blr
        // 18: f2 (gap): b 0x10               (jump into f1's tail: duplicated into f2)
        let text = [bl(0, 8), b(4, 8), beq(8, 0x10), BLR, NOP, BLR, b(0x18, 0x10)];
        let a = Analysis::run(&dol(&text, &[]));
        let f = |off: u32| a.functions.iter().find(|f| f.entry == BASE + off).unwrap();
        assert_eq!(starts(f(0)), vec![0]);
        assert_eq!(f(0).instruction_count(), 2);
        assert_eq!(starts(f(8)), vec![8, 0x10]);
        assert_eq!(starts(f(0x18)), vec![0x10, 0x18]);
        assert_eq!(f(0x18).instruction_count(), 3);
    }

    #[test]
    fn switch_table_is_recovered() {
        // 00: cmplwi r3, 2 ; 04: bgt 0x28 ; 08: lis r4, 0x8000 ; 0C: slwi r3, r3, 2
        // 10: addi r4, r4, 0x5000 ; 14: lwzx r4, r4, r3 ; 18: mtctr r4 ; 1C: bctr
        // 20: case 0: blr ; 24: case 1: blr ; 28: default / case 2: blr
        let text = [
            0x2803_0002,
            0x4181_0024,
            0x3C80_8000,
            0x5463_103A,
            0x3884_5000,
            0x7C84_182E,
            0x7C89_03A6,
            0x4E80_0420,
            BLR,
            BLR,
            BLR,
        ];
        let data = [BASE + 0x20, BASE + 0x24, BASE + 0x28];
        let a = Analysis::run(&dol(&text, &data));
        let table = &a.jump_tables[&(BASE + 0x1C)];
        assert_eq!(table.table, DATA);
        assert_eq!(table.targets, data.to_vec());
        assert_eq!(a.entries.len(), 1, "case labels are not functions");
        assert_eq!(starts(&a.functions[0]), vec![0, 0x20, 0x24, 0x28]);
        assert!(a.stats.indirect_jumps.is_empty());
    }

    #[test]
    fn data_pointer_becomes_pointer_entry() {
        // 00: f0: blr ; 04: f1 (gap): nop ; 08: (vtable target, mid-body) nop ; 0C: blr
        let text = [BLR, NOP, NOP, BLR];
        let a = Analysis::run(&dol(&text, &[BASE + 8, BASE + 4]));
        let kinds: Vec<_> = a.entries.iter().map(|(&addr, &k)| (addr - BASE, k)).collect();
        assert_eq!(kinds, vec![(0, EntryKind::Call), (4, EntryKind::Gap), (8, EntryKind::Pointer)]);
        // The gap function runs through the pointer entry (not a boundary) to the blr.
        assert_eq!(a.functions[1].instruction_count(), 3);
        assert_eq!(a.functions[2].instruction_count(), 2);
    }
}

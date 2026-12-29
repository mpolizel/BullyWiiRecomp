//! A game's modules (REL files) linked as the console's `OSLink` does, at the addresses where the
//! game loads them, so that their code can be recompiled from the disc alone.

/// A module to link: its file as on the disc (Nintendo's LZ forms are unpacked), where the game
/// loads it, and where its uninitialised data is.
pub struct Module {
    pub file: Vec<u8>,
    pub base: u32,
    pub bss: u32,
}

/// A section of a linked module.
pub struct Section {
    pub module: u32,
    pub index: usize,
    pub code: bool,
    pub address: u32,
    pub bytes: Vec<u8>,
}

struct Rel {
    data: Vec<u8>,
    id: u32,
    base: u32,
    bss: u32,
    imports: usize,
    imports_size: usize,
    /// Offset in the file (0: uninitialised), size, whether it is code.
    sections: Vec<(usize, usize, bool)>,
}

fn u32_at(data: &[u8], at: usize) -> Result<u32, String> {
    let bytes = data.get(at..).and_then(|rest| rest.first_chunk::<4>()).ok_or_else(|| format!("the file ends before {at:#x}"))?;
    Ok(u32::from_be_bytes(*bytes))
}

impl Rel {
    fn parse(module: &Module) -> Result<Rel, String> {
        let data = match module.file.first() {
            Some(0x10 | 0x11) => unpack_lz(&module.file)?,
            _ => module.file.clone(),
        };
        let word = |at: usize| u32_at(&data, at);
        let (count, table) = (word(0x0C)? as usize, word(0x10)? as usize);
        let mut sections = Vec::new();
        for i in 0..count {
            let (offset, size) = (word(table + 8 * i)?, word(table + 8 * i + 4)? as usize);
            let at = (offset & !1) as usize;
            if at != 0 && at.checked_add(size).is_none_or(|end| end > data.len()) {
                return Err(format!("section {i} reaches past the file's end"));
            }
            sections.push((at, size, offset & 1 != 0));
        }
        let (id, imports, imports_size) = (word(0)?, word(0x28)? as usize, word(0x2C)? as usize);
        Ok(Rel { id, base: module.base, bss: module.bss, imports, imports_size, sections, data })
    }

    /// Where a section is once loaded (one with nothing in it is at 0, as `OSLink` leaves it).
    fn address(&self, section: usize) -> Option<u32> {
        match *self.sections.get(section)? {
            (0, 0, _) => Some(0),
            (0, ..) => Some(self.bss),
            (at, ..) => Some(self.base.wrapping_add(at as u32)),
        }
    }
}

/// Links `modules` with the program and with each other. Gives their sections that are in the
/// files; the uninitialised ones hold nothing to recompile.
pub fn link(modules: &[Module]) -> Result<Vec<Section>, String> {
    let rels = modules.iter().map(Rel::parse).collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    for rel in &rels {
        let linked = relocate(rel, &rels).map_err(|e| format!("module {}: {e}", rel.id))?;
        for (index, &(at, size, code)) in rel.sections.iter().enumerate() {
            if at != 0 && size != 0 {
                let address = rel.base.wrapping_add(at as u32);
                out.push(Section { module: rel.id, index, code, address, bytes: linked[at..at + size].to_vec() });
            }
        }
    }
    Ok(out)
}

fn relocate(rel: &Rel, all: &[Rel]) -> Result<Vec<u8>, String> {
    let mut out = rel.data.clone();
    for import in (0..rel.imports_size).step_by(8) {
        let from = u32_at(&rel.data, rel.imports + import)?;
        let mut entry = u32_at(&rel.data, rel.imports + import + 4)? as usize;
        // (Module 0 is the program itself: its addresses are said whole.)
        let source = all.iter().find(|r| r.id == from);
        if from != 0 && source.is_none() {
            return Err(format!("it needs module {from}, which is not given"));
        }
        // Where in the file, and where in memory, the next change is.
        let (mut at, mut here) = (0usize, 0u32);
        loop {
            let head = u32_at(&rel.data, entry)?;
            let addend = u32_at(&rel.data, entry + 4)?;
            entry += 8;
            let (skip, kind, section) = (head >> 16, (head >> 8) as u8, (head & 0xFF) as usize);
            at += skip as usize;
            here = here.wrapping_add(skip);
            match kind {
                203 => break,
                202 => {
                    at = rel.sections.get(section).map(|s| s.0).filter(|&at| at != 0).ok_or_else(|| format!("it changes section {section}, which is not in the file"))?;
                    here = rel.base.wrapping_add(at as u32);
                    continue;
                }
                0 | 201 => continue,
                _ => {}
            }
            let to = match source {
                None => addend,
                Some(source) => source.address(section).ok_or_else(|| format!("module {from} has no section {section}"))?.wrapping_add(addend),
            };
            let (keep, value) = match kind {
                1 => (0, to),
                2 => (!0x03FF_FFFC, to),
                10 => (!0x03FF_FFFC, to.wrapping_sub(here)),
                11..=13 => (!0xFFFC, to.wrapping_sub(here)),
                3..=6 => {
                    let half = match kind {
                        3 | 4 => to,
                        5 => to >> 16,
                        _ => to.wrapping_add(0x8000) >> 16,
                    };
                    let place = out.get_mut(at..at + 2).ok_or("a change past the file's end")?;
                    place.copy_from_slice(&(half as u16).to_be_bytes());
                    continue;
                }
                _ => return Err(format!("a relocation of an unknown kind ({kind})")),
            };
            let word = u32_at(&out, at)? & keep | value & !keep;
            out[at..at + 4].copy_from_slice(&word.to_be_bytes());
        }
    }
    Ok(out)
}

/// Nintendo's LZ77 (0x10) and its longer form (0x11).
fn unpack_lz(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut bytes = data.iter().copied();
    let mut next = || bytes.next().map(usize::from).ok_or("the compressed file ends early");
    let long = next()? == 0x11;
    let mut size = next()? | next()? << 8 | next()? << 16;
    if size == 0 {
        size = next()? | next()? << 8 | next()? << 16 | next()? << 24;
    }
    let mut out: Vec<u8> = Vec::new();
    while out.len() < size {
        let flags = next()?;
        for bit in (0..8).rev() {
            if out.len() >= size {
                break;
            }
            if flags >> bit & 1 == 0 {
                out.push(next()? as u8);
                continue;
            }
            let a = next()?;
            let (length, high) = match (long, a >> 4) {
                (false, n) => (n + 3, a),
                (true, 0) => {
                    let b = next()?;
                    (((a & 15) << 4 | b >> 4) + 0x11, b)
                }
                (true, 1) => {
                    let (b, c) = (next()?, next()?);
                    (((a & 15) << 12 | b << 4 | c >> 4) + 0x111, c)
                }
                (true, n) => (n + 1, a),
            };
            let back = ((high & 15) << 8 | next()?) + 1;
            if back > out.len() {
                return Err("the compressed file points before its start".into());
            }
            for _ in 0..length.min(size - out.len()) {
                out.push(out[out.len() - back]);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module of one code section (four words) and 16 bytes uninitialised, with the changes given
    /// to its code: (from module, offset skipped to, kind, section, addend).
    fn module(changes: &[(u32, u16, u8, u8, u32)]) -> Vec<u8> {
        let mut d = vec![0u8; 0x80];
        let put = |d: &mut Vec<u8>, at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_be_bytes());
        for (at, v) in [(0x00, 7), (0x0C, 3), (0x10, 0x48), (0x28, 0x70), (0x2C, 8), (0x50, 0x61), (0x54, 16), (0x5C, 16)] {
            put(&mut d, at, v);
        }
        for (at, v) in [(0x60, 0x3C60_0000), (0x64, 0x3863_0000), (0x68, 0x4800_0001), (0x6C, 0)] {
            put(&mut d, at, v);
        }
        put(&mut d, 0x70, changes[0].0);
        put(&mut d, 0x74, 0x80);
        let mut list = |skip: u16, kind: u8, section: u8, addend: u32| {
            d.extend(skip.to_be_bytes());
            d.extend([kind, section]);
            d.extend(addend.to_be_bytes());
        };
        list(0, 202, 1, 0);
        for &(_, skip, kind, section, addend) in changes {
            list(skip, kind, section, addend);
        }
        list(0, 203, 0, 0);
        d
    }

    fn words(section: &Section) -> Vec<u32> {
        section.bytes.chunks(4).map(|w| u32::from_be_bytes(w.try_into().unwrap())).collect()
    }

    #[test]
    fn a_module_is_linked_where_it_loads() {
        // Its own uninitialised data's address in halves (the low one negative) and whole.
        let file = module(&[(7, 2, 6, 2, 8), (7, 4, 4, 2, 8), (7, 6, 1, 1, 4)]);
        let out = link(&[Module { file, base: 0x8050_0000, bss: 0x8060_9000 }]).unwrap();
        assert_eq!(out.len(), 1, "what is not in the file is not given");
        assert_eq!((out[0].module, out[0].index, out[0].code, out[0].address), (7, 1, true, 0x8050_0060));
        assert_eq!(words(&out[0]), [0x3C60_8061, 0x3863_9008, 0x4800_0001, 0x8050_0064]);
        // A call of the program's.
        let file = module(&[(0, 8, 10, 0, 0x8000_4000)]);
        let out = link(&[Module { file, base: 0x8050_0000, bss: 0 }]).unwrap();
        assert_eq!(words(&out[0])[2], 0x4800_0001 | 0x8000_4000u32.wrapping_sub(0x8050_0068) & 0x03FF_FFFC);
    }

    #[test]
    fn a_broken_module_is_an_error() {
        let file = module(&[(9, 0, 1, 1, 0)]);
        assert!(link(&[Module { file, base: 0, bss: 0 }]).is_err(), "module 9 is not there");
        let mut file = module(&[(7, 0, 1, 1, 0)]);
        file.truncate(0x84);
        assert!(link(&[Module { file, base: 0, bss: 0 }]).is_err());
        assert!(link(&[Module { file: vec![0x11, 9, 0, 0, 0x80, 0x20, 5], base: 0, bss: 0 }]).is_err());
    }

    #[test]
    fn both_lz_forms_unpack() {
        assert_eq!(unpack_lz(&[0x10, 7, 0, 0, 0x20, b'a', b'b', 0x20, 1]).unwrap(), b"abababa");
        assert_eq!(unpack_lz(&[0x11, 7, 0, 0, 0x20, b'a', b'b', 0x40, 1]).unwrap(), b"abababa");
    }
}

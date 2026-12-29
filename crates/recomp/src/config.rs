//! Per-game recompiler configuration: the handful of addresses where generated code must differ
//! from a straight translation.
//!
//! Plain text, one directive per line, `#` starts a comment, addresses in hex:
//!
//! ```text
//! entry    805bcc60              # also generate a function starting here (a resume point)
//! noreturn 805b5b70              # calls to this never come back: return right after them
//! idle     805bccb8              # this branch is an idle spin: wait for an interrupt instead
//! hook     805b5b70 os_load_context   # route this function to `hle_os_load_context`
//! module   8050bf60 809b8f20 rel/StaticR.rel   # a module of the disc's `files`: where it loads, its uninitialised data
//! text     80801fa4 modules/1-1-text-80801fa4.bin   # a module's code, linked where it loads
//! data     80cae240 modules/1-2-data-80cae240.bin   # and its data
//! patch    80825870 28000001     # recompile this instruction as another
//! poke     80cd7fa0 3d088889 3c888889   # once the module is in, this word of its data from that to this
//! intro    80453828 388de030     # a patch that skips an opening warning, unless the player says not
//! ```
//!
//! A `module` is linked from the disc's own file (see `rel.rs`). One that cannot be is given by its
//! sections (`text`, `data`), files beside the config written by the game as it ran
//! (`SB4_DUMP_MODULES`; a player has none, so not for a release). Either way its code is
//! recompiled with the rest, and runs as recompiled only while it is in memory where and as it
//! was then.
//!
//! A hooked function is still generated, as `orig_fn_<address>`, so the hook can call it.
//!
//! The addresses are those of the American version of the game; for another region's they are moved
//! as its map says (see `region.rs`).

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub entries: BTreeSet<u32>,
    pub noreturn: BTreeSet<u32>,
    pub idle: BTreeSet<u32>,
    /// Function address → hook name (the runtime function is `hle_<name>`).
    pub hooks: BTreeMap<u32, String>,
    /// A module's sections: whether it is code, where it is, and its file.
    pub modules: Vec<(bool, u32, String)>,
    /// Modules to link from the disc: where each loads, where its uninitialised data is, and its
    /// file in the disc's `files`.
    pub linked: Vec<(u32, u32, String)>,
    /// Instructions recompiled as others: where, and the one in their place. The game's code in
    /// memory stays its own (and is what is checked against), only the recompiled code differs.
    pub patches: BTreeMap<u32, u32>,
    /// Words of a module's data changed once it is linked: where, what it must be, what then.
    pub pokes: Vec<(u32, u32, u32)>,
    /// Patches (also in `patches`) that skip an opening warning. Where the player keeps the
    /// warnings (`play.skip_intro` off), the functions holding them run from memory instead,
    /// as the game's own code.
    pub intro: Vec<u32>,
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let mut config = Config::default();
        for (number, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap().trim();
            if line.is_empty() {
                continue;
            }
            let err = |what: &str| format!("line {}: {what}: `{}`", number + 1, raw.trim());
            let mut words = line.split_whitespace();
            let directive = words.next().unwrap();
            let addr = words.next().ok_or_else(|| err("missing address"))?;
            let addr = u32::from_str_radix(addr.trim_start_matches("0x"), 16).map_err(|_| err("bad address"))?;
            match directive {
                "entry" => {
                    config.entries.insert(addr);
                }
                "noreturn" => {
                    config.noreturn.insert(addr);
                }
                "idle" => {
                    config.idle.insert(addr);
                }
                "hook" => {
                    let name = words.next().ok_or_else(|| err("missing hook name"))?;
                    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        return Err(err("hook name must be an identifier"));
                    }
                    config.hooks.insert(addr, name.to_string());
                }
                "patch" | "intro" => {
                    let word = words.next().ok_or_else(|| err("missing instruction"))?;
                    let word = u32::from_str_radix(word.trim_start_matches("0x"), 16).map_err(|_| err("bad instruction"))?;
                    config.patches.insert(addr, word);
                    if directive == "intro" {
                        config.intro.push(addr);
                    }
                }
                "poke" => {
                    let mut word = || -> Result<u32, String> {
                        let w = words.next().ok_or_else(|| err("missing word"))?;
                        u32::from_str_radix(w.trim_start_matches("0x"), 16).map_err(|_| err("bad word"))
                    };
                    let (old, new) = (word()?, word()?);
                    config.pokes.push((addr, old, new));
                }
                "module" => {
                    let bss = words.next().ok_or_else(|| err("missing address of its data"))?;
                    let bss = u32::from_str_radix(bss.trim_start_matches("0x"), 16).map_err(|_| err("bad address"))?;
                    let file = words.next().ok_or_else(|| err("missing file"))?;
                    config.linked.push((addr, bss, file.to_string()));
                }
                "text" | "data" => {
                    let file = words.next().ok_or_else(|| err("missing file"))?;
                    config.modules.push((directive == "text", addr, file.to_string()));
                }
                _ => return Err(err("unknown directive")),
            }
            if words.next().is_some() {
                return Err(err("unexpected extra text"));
            }
        }
        Ok(config)
    }

    /// The same for another region's version of the game, where `map` says its addresses are.
    pub fn moved(&self, map: &crate::RegionMap) -> Result<Config, String> {
        let at = |addr: &u32| map.to(*addr).ok_or_else(|| format!("{addr:08x} has no counterpart in {}", map.game));
        Ok(Config {
            entries: self.entries.iter().map(at).collect::<Result<_, _>>()?,
            noreturn: self.noreturn.iter().map(at).collect::<Result<_, _>>()?,
            idle: self.idle.iter().map(at).collect::<Result<_, _>>()?,
            hooks: self.hooks.iter().map(|(addr, name)| Ok((at(addr)?, name.clone()))).collect::<Result<_, String>>()?,
            // A module is linked where that version loads it, so its own files say where.
            modules: self.modules.clone(),
            linked: self.linked.clone(),
            pokes: self.pokes.clone(),
            intro: self.intro.iter().map(at).collect::<Result<_, String>>()?,
            patches: self.patches.iter().map(|(addr, word)| Ok((at(addr)?, *word))).collect::<Result<_, String>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_directives() {
        let c = Config::parse(
            "# comment\nentry 805bcc60\nnoreturn 0x805b5b70 # trailing\n\nidle 805bccb8\nhook 805b5b70 os_load_context\nmodule 8050bf60 809b8f20 rel/a.rel\n",
        )
        .unwrap();
        assert!(c.entries.contains(&0x805b_cc60));
        assert!(c.noreturn.contains(&0x805b_5b70));
        assert!(c.idle.contains(&0x805b_ccb8));
        assert_eq!(c.hooks[&0x805b_5b70], "os_load_context");
        assert_eq!(c.linked, [(0x8050_bf60, 0x809b_8f20, "rel/a.rel".to_string())]);
    }

    #[test]
    fn rejects_bad_lines() {
        assert!(Config::parse("entry").is_err());
        assert!(Config::parse("entry zz").is_err());
        assert!(Config::parse("hook 80000000").is_err());
        assert!(Config::parse("hook 80000000 bad-name").is_err());
        assert!(Config::parse("frobnicate 80000000").is_err());
        assert!(Config::parse("entry 80000000 extra").is_err());
    }
}

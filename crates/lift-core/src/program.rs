//! The result of analysis: functions made of blocks of lifted instructions.

use crate::ir::{CodeAddr, Flow, Lifted};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

#[derive(Clone, Debug)]
pub struct Block {
    pub at: CodeAddr,
    pub insns: Vec<Lifted>,
}

impl Block {
    pub fn last(&self) -> &Lifted {
        self.insns.last().expect("blocks are never empty")
    }

    /// Addresses control may continue at inside the same function, assuming
    /// calls return. Some may turn out not to be blocks of the function.
    pub fn successors(&self) -> Vec<CodeAddr> {
        let l = self.last();
        let mut out = match &l.flow {
            Flow::Next => vec![l.next()],
            Flow::Jump(t) => vec![*t],
            Flow::Call { ret, .. } | Flow::IndirectCall { ret, .. } => vec![*ret],
            Flow::Indirect { known, .. } => known.clone(),
            Flow::Syscall { next, .. } => vec![*next],
        };
        if l.cond.is_some() && !out.contains(&l.next()) {
            out.push(l.next());
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct Function {
    pub at: CodeAddr,
    pub name: String,
    pub blocks: BTreeMap<CodeAddr, Block>,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub entry: CodeAddr,
    pub functions: BTreeMap<CodeAddr, Function>,
    /// Constant pool words, merged and sorted.
    pub literal_pools: Vec<Range<u64>>,
    pub jump_tables: Vec<JumpTable>,
    /// Functions that nothing leads to, taken for code because of where they
    /// are. They are lifted, but may well be data.
    pub guessed: BTreeSet<CodeAddr>,
}

#[derive(Clone, Debug)]
pub struct JumpTable {
    pub at: CodeAddr,
    pub targets: Vec<CodeAddr>,
    /// Bytes of the image the table occupies.
    pub data: Vec<Range<u64>>,
}

impl Program {
    /// Address ranges covered by lifted instructions that are known to be code,
    /// merged and sorted.
    pub fn code_ranges(&self) -> Vec<Range<u64>> {
        merge(
            self.functions
                .values()
                .filter(|f| !self.guessed.contains(&f.at))
                .flat_map(|f| f.blocks.values())
                .map(|b| b.at.addr..b.last().next().addr)
                .collect(),
        )
    }
}

/// Sort ranges and join those that touch.
pub fn merge(mut v: Vec<Range<u64>>) -> Vec<Range<u64>> {
    v.sort_by_key(|r| (r.start, r.end));
    let mut out: Vec<Range<u64>> = Vec::new();
    for r in v {
        match out.last_mut() {
            Some(l) if r.start <= l.end => l.end = l.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

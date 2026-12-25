//! Layout of the tables that `lift-llvm` emits.

use std::ffi::c_void;
use std::slice;

pub const VERSION: u32 = 1;

/// A lifted function. The argument is the guest CPU state.
pub type LiftedFn = unsafe extern "C" fn(*mut c_void);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FunctionEntry {
    /// Guest address, with the decoder mode in bit 0.
    pub key: u64,
    pub run: LiftedFn,
}

#[repr(C)]
struct DataEntry {
    addr: u64,
    len: u64,
    bytes: *const u8,
}

#[repr(C)]
struct DataTable {
    count: u64,
    entries: *const DataEntry,
}

/// The `@bl_program` constant.
#[repr(C)]
pub struct RawProgram {
    version: u32,
    _reserved: u32,
    entry: u64,
    functions: *const FunctionEntry,
    function_count: u64,
    data: *const DataTable,
}

/// A program as the runtime sees it. Without functions it is simply an image
/// to interpret.
#[derive(Clone, Default)]
pub struct Program {
    pub entry: u64,
    /// Sorted by key.
    pub functions: &'static [FunctionEntry],
    /// Guest address and contents of each piece of the original image.
    pub data: Vec<(u64, &'static [u8])>,
}

impl Program {
    /// # Safety
    /// `raw` must point to a `@bl_program` emitted by `lift-llvm`.
    pub unsafe fn from_raw(raw: *const RawProgram) -> Result<Program, String> {
        let raw = &*raw;
        if raw.version != VERSION {
            return Err(format!("program uses runtime interface {}, this runtime provides {VERSION}", raw.version));
        }
        let table = &*raw.data;
        let data = slice::from_raw_parts(table.entries, table.count as usize);
        Ok(Program {
            entry: raw.entry,
            functions: slice::from_raw_parts(raw.functions, raw.function_count as usize),
            data: data.iter().map(|d| (d.addr, slice::from_raw_parts(d.bytes, d.len as usize))).collect(),
        })
    }

    pub fn lookup(&self, key: u64) -> Option<LiftedFn> {
        let i = self.functions.binary_search_by_key(&key, |f| f.key).ok()?;
        Some(self.functions[i].run)
    }
}

//! What the program finds out about its system without calling it: the loader's
//! list of modules, with an `ntdll.dll` that says which system it belongs to.

use std::fmt::Write as _;

/// The product names in the system files of systems that run Windows programs.
/// LiberNT's own programs refuse to run on another one, while others do not
/// look, so its name is the default.
const PRODUCTS: [(&str, &str); 2] =
    [("libernt", "LiberNT Operating System"), ("windows", "Microsoft® Windows® Operating System")];

/// What to call the system: one of the names above, or any other text as it is.
pub fn product(name: Option<&str>) -> &str {
    let name = name.unwrap_or(PRODUCTS[0].0);
    PRODUCTS.iter().find(|p| p.0.eq_ignore_ascii_case(name)).map_or(name, |p| p.1)
}

const VERSION: &str = "10.0.26100.1";

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// A block of a version resource: its size, that of the value, whether that is
/// text, the key, the value, and further blocks.
fn block(key: &str, value: &[u8], text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    b.extend(wide(key));
    b.resize(b.len().next_multiple_of(4), 0);
    b.extend(value);
    for c in children {
        b.resize(b.len().next_multiple_of(4), 0);
        b.extend(c);
    }
    let size = b.len() as u16;
    let units = if text { value.len() / 2 } else { value.len() } as u16;
    b[..2].copy_from_slice(&size.to_le_bytes());
    b[2..4].copy_from_slice(&units.to_le_bytes());
    b[4..6].copy_from_slice(&u16::from(text).to_le_bytes());
    b
}

fn version(product: &str) -> Vec<u8> {
    let numbers = [10u32 << 16, 26100 << 16 | 1];
    let fixed: Vec<u8> = [0xfeef_04bd, 0x1_0000, numbers[0], numbers[1], numbers[0], numbers[1], 0x3f, 0, 0x4_0004, 2, 0, 0, 0]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let strings = [
        ("FileDescription", "NT Layer DLL"),
        ("FileVersion", VERSION),
        ("InternalName", "ntdll.dll"),
        ("OriginalFilename", "ntdll.dll"),
        ("ProductName", product),
        ("ProductVersion", VERSION),
    ];
    let strings: Vec<_> = strings.iter().map(|(k, v)| block(k, &wide(v), true, &[])).collect();
    let table = block("040904b0", &[], true, &strings);
    block("VS_VERSION_INFO", &fixed, false, &[block("StringFileInfo", &[], true, &[table])])
}

/// The headers and resources of an `ntdll.dll`, as in memory.
pub fn ntdll(product: &str) -> Vec<u8> {
    const PE: usize = 0x80;
    const RESOURCES: u32 = 0x1000;
    let info = version(product);
    let mut r: Vec<u8> = Vec::new();
    // Type 16 is a version; name 1, in US English.
    for (level, id) in [16u32, 1, 1033].into_iter().enumerate() {
        r.extend([0; 12]);
        r.extend([0, 0, 1, 0]);
        r.extend(id.to_le_bytes());
        let next = 24 * (level as u32 + 1);
        r.extend((if level < 2 { next | 0x8000_0000 } else { next }).to_le_bytes());
    }
    let data = r.len() as u32 + 16;
    for v in [RESOURCES + data, info.len() as u32, 0, 0] {
        r.extend(v.to_le_bytes());
    }
    r.extend(info);
    let size = (RESOURCES as usize + r.len()).next_multiple_of(0x1000);

    let mut b = vec![0; RESOURCES as usize];
    let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
    put(0, b"MZ");
    put(0x3c, &(PE as u32).to_le_bytes());
    put(PE, b"PE\0\0");
    put(PE + 4, &0x8664u16.to_le_bytes());
    put(PE + 20, &240u16.to_le_bytes());
    // A 64-bit DLL.
    put(PE + 22, &0x2022u16.to_le_bytes());
    let optional = PE + 24;
    put(optional, &0x20bu16.to_le_bytes());
    put(optional + 32, &0x1000u32.to_le_bytes());
    put(optional + 36, &0x200u32.to_le_bytes());
    put(optional + 56, &(size as u32).to_le_bytes());
    put(optional + 60, &RESOURCES.to_le_bytes());
    put(optional + 108, &16u32.to_le_bytes());
    put(optional + 112 + 16, &RESOURCES.to_le_bytes());
    put(optional + 112 + 20, &(r.len() as u32).to_le_bytes());
    b.extend(r);
    b.resize(size, 0);
    b
}

/// The loader's data as IR. `@bl.loader` is what the process block points to.
pub fn ir(product: &str, base: u64, size: u64) -> String {
    let bytes = ntdll(product);
    let quoted: String = bytes.iter().map(|b| format!("\\{b:02X}")).collect();
    let mut out = format!(
        "\n; The system's own DLL, for programs that ask it which system this is.\n@bl.ntdll = global [{} x i8] c\"{quoted}\", align 4096\n",
        bytes.len()
    );
    let modules =
        [("program.exe", format!("i64 {base}"), size), ("ntdll.dll", "ptr @bl.ntdll".into(), bytes.len() as u64)];
    // Three lists run through each entry, 16 bytes each; the heads are in
    // @bl.loader from byte 16 on.
    let link = |n: usize, list: usize| {
        if n < modules.len() {
            format!("ptr getelementptr (i8, ptr @bl.module{n}, i64 {})", 16 * list)
        } else {
            format!("ptr getelementptr (i8, ptr @bl.loader, i64 {})", 16 + 16 * list)
        }
    };
    let links = |n: usize| {
        let previous = n.checked_sub(1).unwrap_or(modules.len());
        let next = if n == modules.len() { 0 } else { n + 1 };
        (0..3).map(|l| format!("{}, {}", link(next, l), link(previous, l))).collect::<Vec<_>>().join(", ")
    };
    for (n, (name, address, size)) in modules.iter().enumerate() {
        let path = format!("C:\\Windows\\System32\\{name}");
        let units: Vec<String> = path.encode_utf16().chain([0]).map(|u| format!("i16 {u}")).collect();
        let (bytes, before) = (2 * path.len(), 2 * (path.len() - name.len()));
        let own = 2 * name.len();
        let _ = writeln!(out, "@bl.path{n} = global [{} x i16] [{}]", units.len(), units.join(", "));
        let kind = if address.starts_with("ptr") { "ptr" } else { "i64" };
        // Links, address, entry point, size, full name, own name.
        let _ = writeln!(
            out,
            "@bl.module{n} = global {{ ptr, ptr, ptr, ptr, ptr, ptr, {kind}, i64, i64, i16, i16, i32, ptr, i16, i16, i32, ptr, [128 x i8] }} {{ {}, {address}, i64 0, i64 {size}, i16 {bytes}, i16 {}, i32 0, ptr @bl.path{n}, i16 {own}, i16 {}, i32 0, ptr getelementptr (i8, ptr @bl.path{n}, i64 {before}), [128 x i8] zeroinitializer }}",
            links(n),
            bytes + 2,
            own + 2
        );
    }
    let _ = writeln!(
        out,
        "@bl.loader = global {{ i32, i32, i64, ptr, ptr, ptr, ptr, ptr, ptr, [40 x i8] }} {{ i32 88, i32 1, i64 0, {}, [40 x i8] zeroinitializer }}",
        links(modules.len())
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lift_formats::pe::{directory, Pe};

    #[test]
    fn products() {
        assert_eq!(product(None), "LiberNT Operating System");
        assert!(product(Some("Windows")).starts_with("Microsoft"));
        assert_eq!(product(Some("My System")), "My System");
    }

    #[test]
    fn is_a_dll_with_a_version() {
        let b = ntdll("Some System");
        let pe = Pe::parse(&b).unwrap();
        assert!(pe.wide && pe.characteristics & 0x2000 != 0);
        assert!(pe.directory(directory::RESOURCE).is_some());
        let name = wide("Some System");
        assert!(b.windows(name.len()).any(|w| w == name));
    }
}

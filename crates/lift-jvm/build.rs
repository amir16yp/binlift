//! Lists the sources in `java/`, to be built into the crate.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=java");
    let mut list = vec![];
    for module in ["base", "datatransfer", "desktop"] {
        let root = Path::new("java").join(module);
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).expect("java/") {
                let path = entry.expect("java/").path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "java") {
                    let name = path.strip_prefix(&root).expect("in root").with_extension("");
                    list.push((module, name.to_string_lossy().replace('\\', "/")));
                }
            }
        }
    }
    list.sort();
    let items: String = list.iter().map(|(m, f)| format!("\"{m}\" / \"{f}\" ")).collect();
    let text = format!(
        "static LIBRARY: [(&str, &str, &str); {}] = library! {{ {items} }};\n",
        list.len()
    );
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    std::fs::write(Path::new(&out).join("library.rs"), text).expect("write");
}

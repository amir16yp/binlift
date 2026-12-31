//! What the tests of rebuilt Windows programs share: a folder to compile them in.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn run(c: &mut Command) -> String {
    let out = c.output().unwrap_or_else(|e| panic!("cannot run {c:?}: {e}"));
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{c:?} failed: {text}");
    text
}

pub fn guest(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guest").join(file)
}

/// A folder to compile Windows programs in, with import libraries.
pub struct Shop(pub PathBuf);

impl Shop {
    pub fn new(name: &str) -> Shop {
        let dir = std::env::temp_dir().join(format!("binlift-{name}-{}", std::process::id()));
        fs::create_dir_all(dir.join("game")).unwrap();
        let shop = Shop(dir);
        let mut libraries = std::collections::BTreeMap::<String, Vec<String>>::new();
        for line in fs::read_to_string(guest("winweb/libraries.txt")).unwrap().lines() {
            let mut words = line.split(' ').map(String::from);
            libraries.entry(words.next().unwrap()).or_default().extend(words);
        }
        for (name, exports) in libraries {
            // A number after `#` is what it is imported by.
            let exports = exports.iter().map(|e| match e.split_once('#') {
                Some((name, ordinal)) => format!("{name} @{ordinal} NONAME\n"),
                None => format!("{e}\n"),
            });
            shop.library(&name, &format!("LIBRARY {name}.dll\nEXPORTS\n{}", exports.collect::<String>()));
        }
        shop
    }

    pub fn library(&self, name: &str, definition: &str) {
        let def = self.0.join(format!("{name}.def"));
        fs::write(&def, definition).unwrap();
        run(Command::new("llvm-dlltool").args(["-m", "i386", "-k", "-d"]).arg(def).arg("-l").arg(self.at(name, "lib")));
    }

    pub fn at(&self, name: &str, extension: &str) -> PathBuf {
        self.0.join(format!("{name}.{extension}"))
    }

    pub fn compile(&self, source: &str) -> PathBuf {
        let object = self.at(Path::new(source).file_stem().unwrap().to_str().unwrap(), "obj");
        run(Command::new("clang")
            .args(["--target=i686-pc-windows-msvc", "-O2", "-std=c++17", "-ffreestanding", "-fno-exceptions", "-fno-rtti"])
            .args(["-mno-sse2", "-mno-stack-arg-probe", "-fno-threadsafe-statics", "-c"])
            .arg(guest(source))
            .arg("-o")
            .arg(&object));
        object
    }

    /// Link `file` of the game from an object, with libraries by name.
    pub fn link(&self, file: &str, object: &Path, libraries: &[&str], flags: &[&str]) {
        run(Command::new("lld-link")
            .args(["/entry:start", "/subsystem:windows", "/safeseh:no", "/nodefaultlib"])
            .args(flags)
            .arg(format!("/out:{}", self.0.join("game").join(file).display()))
            .arg(object)
            .args(libraries.iter().map(|l| self.at(l, "lib"))));
    }

    pub fn report(&self) -> String {
        fs::read_to_string(self.0.join("written/report.txt")).unwrap().replace("\r\n", "\n")
    }
}

impl Drop for Shop {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}


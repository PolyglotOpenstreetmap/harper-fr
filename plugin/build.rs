//! Prepares what the crate includes. After `plugin/build.rs` of sk-spell/harper-sk (Apache-2.0).
//!
//! - the word list and annotations (`../data/dictionary.dict`, `../data/annotations.json`);
//! - `pack/french.pack`, the expanded dictionary, if it was baked from exactly these data and
//!   this code, else an empty file: the word list is then expanded at first use;
//! - the frequency classes and the elisions, each as an FST map;
//! - the Weir rules in `src/linting/weir_rules/`, once with English messages and once with the
//!   French ones (`messageFr`, `descriptionFr`), and one test per rule.

use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let data = Path::new("../data");

    let stamp = stamp(data);
    println!("cargo:rustc-env=FR_PACK_STAMP={stamp}");
    pack(&out, stamp);
    for name in [
        "dictionary.dict",
        "annotations.json",
        "keepcase.txt",
        "nosuggest.txt",
    ] {
        let path = fs::canonicalize(data.join(name)).unwrap();
        println!("cargo:rerun-if-changed={}", path.display());
        let key = name.split('.').next().unwrap().to_uppercase();
        println!("cargo:rustc-env=FR_{key}={}", path.display());
    }

    fst_map(
        &data.join("frequency/classes.tsv"),
        &out,
        "FREQUENCY_FST",
        |v| v.parse().unwrap(),
    );
    // One bit per letter, in the order of `ELIDED` in src/spell/elision.rs.
    fst_map(&data.join("elision.tsv"), &out, "ELISION_FST", |v| {
        v.chars()
            .map(|c| 1 << "ldqpusnjcmt".find(c).expect("a letter of elision.tsv"))
            .sum()
    });
    weir_rules(&out);
}

fn read(path: &Path) -> String {
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Identifies the data and the code a pack was baked from (64-bit FNV-1a).
fn stamp(data: &Path) -> u64 {
    [
        data.join("dictionary.dict"),
        data.join("annotations.json"),
        "src/spell/compact_dict.rs".into(),
        "src/spell/mod.rs".into(),
        "Cargo.lock".into(),
    ]
    .iter()
    .flat_map(|path| read(path).into_bytes())
    .fold(0xcbf2_9ce4_8422_2325, |hash: u64, b| {
        (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn pack(out: &Path, stamp: u64) {
    println!("cargo:rerun-if-changed=pack/french.pack");
    let bytes = fs::read("pack/french.pack").unwrap_or_default();
    // A pack starts with a magic, its format and its stamp (`CompactDictionary::to_pack`).
    let current = bytes.len() >= 16 && bytes[8..16] == stamp.to_le_bytes();
    if !bytes.is_empty() && !current {
        println!("cargo:warning=pack/french.pack is stale; run `just bake-pack`");
    }
    let dest = out.join("french.pack");
    fs::write(&dest, if current { &bytes[..] } else { &[] }).unwrap();
    println!("cargo:rustc-env=FR_PACK_FILE={}", dest.display());
}

/// `key<TAB>value` lines as an FST map whose path is given to the crate as `FR_<name>`.
fn fst_map(source: &Path, out: &Path, name: &str, value: impl Fn(&str) -> u64) {
    let text = read(source);
    let mut rows: Vec<(&str, u64)> = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split_once('\t').expect("key<TAB>value"))
        .map(|(k, v)| (k, value(v)))
        .collect();
    rows.sort_unstable();
    let mut builder = fst::MapBuilder::memory();
    for (key, value) in rows {
        builder.insert(key, value).unwrap();
    }
    let dest = out.join(name);
    fs::write(&dest, builder.into_inner().unwrap()).unwrap();
    println!("cargo:rustc-env=FR_{name}={}", dest.display());
}

fn weir_rules(out: &Path) {
    let dir = Path::new("src/linting/weir_rules");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "weir"))
        .collect();
    files.sort();

    let mut table = String::from("&[\n");
    let mut tests = String::new();
    for file in &files {
        let name = file.file_stem().unwrap().to_str().unwrap();
        let english = read(file);
        let french = in_french(name, &english);
        writeln!(table, "    ({name:?}, {french:?}, {english:?}),").unwrap();
        writeln!(
            tests,
            "#[test]\n#[allow(non_snake_case)]\nfn {name}() {{ super::run_tests({name:?}); }}"
        )
        .unwrap();
    }
    table.push(']');
    fs::write(out.join("weir_rules.rs"), table).unwrap();
    fs::write(out.join("weir_tests.rs"), tests).unwrap();
}

/// The rule with its French message and description in place of the English ones.
fn in_french(name: &str, source: &str) -> String {
    let line_of = |key: &str| {
        source
            .lines()
            .find(|l| l.starts_with(&format!("let {key} ")))
            .unwrap_or_else(|| panic!("{name}.weir has no `let {key} \"...\"`"))
    };
    ["message", "description"]
        .iter()
        .fold(source.to_owned(), |text, key| {
            let french = line_of(&format!("{key}Fr")).replacen(&format!("{key}Fr"), key, 1);
            text.replacen(line_of(key), &french, 1)
        })
}

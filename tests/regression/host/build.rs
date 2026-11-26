use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Engine options: a name, and a number or nothing.
fn options(path: &str) -> Vec<(String, Option<i64>)> {
    let text = fs::read_to_string(path).expect(path);
    let table: toml::Table = text.parse().expect(path);
    table
        .into_iter()
        .map(|(name, value)| match value {
            toml::Value::Boolean(true) => (name, None),
            toml::Value::Integer(number) => (name, Some(number)),
            other => panic!("{path}: {name} = {other}: want true or a number"),
        })
        .collect()
}

fn main() {
    let mut options = options("../../../femto-doom.toml");
    if env::var_os("CARGO_FEATURE_DEMOS").is_some() {
        options.retain(|(name, _)| name != "NO_DEMOS");
    }
    let engine = Path::new("../../../engine/femto-doom/src");
    let mut sources: Vec<PathBuf> = fs::read_dir(engine)
        .expect("engine/femto-doom/src missing: git submodule update --init")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "c"))
        .collect();
    sources.sort();

    let mut build = cc::Build::new();
    build
        .std("c11")
        .warnings(false)
        .flag_if_supported("-fno-short-enums")
        .flag_if_supported("-funsigned-char")
        .flag_if_supported("/J")
        .include(engine);
    for (name, value) in &options {
        build.define(name, value.map(|number| number.to_string()).as_deref());
    }
    build.files(&sources).compile("femtodoom");

    println!("cargo:rerun-if-changed=../../../engine/femto-doom/src");
    println!("cargo:rerun-if-changed=../../../femto-doom.toml");
}

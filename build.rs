use std::env;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

/// Platform functions the regression test wraps.
const WRAPPED: &[&str] = &[
    "R_DrawColumnWall",
    "R_DrawColumnSprite",
    "R_DrawFuzzColumn",
    "R_DrawColumnFlat",
    "V_ClearViewWindow",
    "V_DrawPatchScaled",
    "V_DrawPatchNotScaled",
    "V_DrawBackground",
    "V_DrawRaw",
    "V_DrawRawRect",
    "V_DrawLine",
    "I_SetPalette",
    "I_GetTime",
    "I_StartTic",
    "I_Quit",
];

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
    let options = options("engine/femto-doom.toml");
    let engine = Path::new("engine/femto-doom/src");
    let mut sources: Vec<PathBuf> = fs::read_dir(engine)
        .expect("engine/femto-doom/src missing: git submodule update --init")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "c"))
        .collect();
    sources.sort();

    let mut build = cc::Build::new();
    build
        .std("c11")
        .flag("--target=armv6m-none-eabi")
        .flag("-mcpu=cortex-m0")
        .flag("-mfloat-abi=soft")
        .flag("-Oz")
        .flag("-fno-short-enums")
        .warnings(true)
        .extra_warnings(true)
        .include(engine);
    for (name, value) in &options {
        build.define(name, value.map(|number| number.to_string()).as_deref());
    }
    build.files(&sources).compile("femtodoom");

    let mut config = String::new();
    for (name, value) in &options {
        if let Some(value) = value {
            writeln!(config, "pub const {name}: usize = {value};").unwrap();
        }
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("config.rs"), config).unwrap();

    for name in WRAPPED {
        println!("cargo:rustc-link-arg-tests=--wrap={name}");
    }
    println!("cargo:rustc-link-arg-benches=--wrap=I_Quit");

    println!("cargo:rerun-if-changed=engine/femto-doom/src");
    println!("cargo:rerun-if-changed=engine/femto-doom.toml");
}

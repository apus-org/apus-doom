use std::env;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

const ENGINE: &[(&str, Option<&str>)] = &[
    ("W_FETCH", None),
    ("SCREEN_WIDTH", Some("240")),
    ("SCREEN_HEIGHT", Some("160")),
    ("VIEW_WINDOW_WIDTH", Some("80")),
    ("VIEW_WINDOW_HEIGHT", Some("58")),
    ("MAP_WIDTH", Some("80")),
    ("TEXTURE_SHIFT", Some("0")),
    ("SPRITE_SHIFT", Some("2")),
    ("NUKAGE_COLOR", Some("104")),
    ("MAX_DRAWSEGS", Some("64")),
    ("MAX_OPENINGS", Some("512")),
    ("MAX_INTERCEPTS", Some("32")),
    ("SMALL_TRIG", None),
    ("ST_PARTIAL_REFRESH", None),
    ("NO_DEMOS", None),
];

fn main() {
    let engine = Path::new("femto-doom/src");
    let mut sources: Vec<PathBuf> = fs::read_dir(engine)
        .expect("femto-doom/src missing: git submodule update --init")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "c"))
        .collect();
    sources.sort();

    let mut build = cc::Build::new();
    build
        .std("c11")
        .flag("-mcpu=cortex-m0")
        .flag("-fno-short-enums")
        .warnings(true)
        .extra_warnings(true)
        .include(engine);
    for (name, value) in ENGINE {
        build.define(name, *value);
    }
    build.files(&sources).compile("femtodoom");

    let mut config = String::new();
    for (name, value) in ENGINE {
        if let Some(value) = value {
            writeln!(config, "pub const {name}: usize = {value};").unwrap();
        }
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("config.rs"), config).unwrap();

    let libgcc = build
        .get_compiler()
        .to_command()
        .arg("-print-libgcc-file-name")
        .output()
        .expect("C compiler");
    let libgcc = PathBuf::from(String::from_utf8(libgcc.stdout).unwrap().trim());
    println!(
        "cargo:rustc-link-search=native={}",
        libgcc.parent().unwrap().display()
    );
    println!("cargo:rustc-link-lib=static=gcc");

    println!("cargo:rerun-if-changed=femto-doom/src");
}

//! Flashes a firmware, starts it and samples its program counter through the debug unit's
//! DWT_PCSR, without halting the core, until the core halts or the time is up. Sums the samples by
//! function and by source file, each sample going to the function its address lies in after
//! inlining is undone.
//!
//! usage: profile [--chip CHIP] [--probe VID:PID] [--seconds N] ELF
//!
//! The probe also comes from `PROBE_RS_PROBE`.

use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::{Duration, Instant};

use probe_rs::flashing::{self, ElfLoader, ElfOptions};
use probe_rs::probe::DebugProbeSelector;
use probe_rs::probe::list::Lister;
use probe_rs::{MemoryInterface, Permissions};

/// Program counter sample register of the data watchpoint and trace unit.
const DWT_PCSR: u64 = 0xE000_101C;
/// How often the core's state is checked, in samples.
const STATUS_EVERY: u32 = 256;
const SHOWN: usize = 30;

struct Args {
    chip: String,
    probe: Option<String>,
    seconds: u64,
    elf: PathBuf,
}

fn usage() -> ! {
    eprintln!("usage: profile [--chip CHIP] [--probe VID:PID] [--seconds N] ELF");
    exit(2)
}

fn args() -> Args {
    let mut args = Args {
        chip: "STM32F072VBTx".into(),
        probe: env::var("PROBE_RS_PROBE").ok(),
        seconds: 600,
        elf: PathBuf::new(),
    };
    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--chip" => args.chip = it.next().unwrap_or_else(|| usage()),
            "--probe" => args.probe = Some(it.next().unwrap_or_else(|| usage())),
            "--seconds" => {
                args.seconds = it
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| usage())
            }
            _ if args.elf.as_os_str().is_empty() && !arg.starts_with("--") => args.elf = arg.into(),
            _ => usage(),
        }
    }
    if args.elf.as_os_str().is_empty() {
        usage()
    }
    args
}

/// Program counter samples by address, taken while the firmware runs.
fn sample(args: &Args) -> Result<HashMap<u32, u32>, Box<dyn std::error::Error>> {
    let lister = Lister::new();
    let probe = match &args.probe {
        Some(selector) => lister.open(selector.parse::<DebugProbeSelector>()?)?,
        None => lister
            .list_all()
            .first()
            .ok_or("no debug probe found")?
            .open()?,
    };
    let mut session = probe.attach(args.chip.as_str(), Permissions::default())?;
    flashing::download_file(&mut session, &args.elf, ElfLoader(ElfOptions::default()))?;
    let mut core = session.core(0)?;
    core.reset()?;

    let mut samples = HashMap::new();
    let end = Instant::now() + Duration::from_secs(args.seconds);
    let mut taken = 0u32;
    loop {
        let pc = core.read_word_32(DWT_PCSR)?;
        if pc != u32::MAX {
            *samples.entry(pc).or_insert(0) += 1;
        }
        taken += 1;
        if taken.is_multiple_of(STATUS_EVERY) && (core.core_halted()? || Instant::now() >= end) {
            return Ok(samples);
        }
    }
}

/// The source file relative to `root`, or the crate's directory name for a dependency.
fn short(file: &str, root: &Path) -> String {
    let path = Path::new(file);
    if let Ok(relative) = path.strip_prefix(root) {
        return relative.to_string_lossy().replace('\\', "/");
    }
    let parts: Vec<_> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    let Some(src) = parts
        .iter()
        .rposition(|p| p == "src")
        .filter(|&src| src > 0)
    else {
        return file.to_owned();
    };
    let commit = |p: &str| p.len() == 7 && p.chars().all(|c| c.is_ascii_hexdigit());
    let name = if commit(&parts[src - 1]) && src > 1 {
        &parts[src - 2]
    } else {
        &parts[src - 1]
    };
    format!("{name}/…")
}

/// The function and the source file that `address` lies in after inlining is undone.
fn place(loader: &addr2line::Loader, address: u32, root: &Path) -> (String, String) {
    let mut outer = None;
    if let Ok(mut frames) = loader.find_frames(address.into()) {
        while let Ok(Some(frame)) = frames.next() {
            outer = Some(frame);
        }
    }
    let function = outer
        .as_ref()
        .and_then(|frame| frame.function.as_ref())
        .and_then(|name| name.demangle().ok().map(|name| name.into_owned()))
        .or_else(|| loader.find_symbol(address.into()).map(str::to_owned))
        .unwrap_or_else(|| format!("{address:#010x}"));
    let file = outer
        .as_ref()
        .and_then(|frame| frame.location.as_ref())
        .and_then(|location| location.file)
        .map_or_else(|| "?".to_owned(), |file| short(file, root));
    (function, file)
}

fn print(title: &str, counts: HashMap<String, u32>, total: u32) {
    let mut rows: Vec<_> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    println!("\n| {title} | % |\n|---|---:|");
    for (name, n) in rows.into_iter().take(SHOWN) {
        println!(
            "| {name} | {:.1} |",
            100.0 * f64::from(n) / f64::from(total)
        );
    }
}

fn main() {
    let args = args();
    let started = Instant::now();
    let samples = sample(&args).unwrap_or_else(|error| {
        eprintln!("{error}");
        exit(1)
    });
    let total: u32 = samples.values().sum();
    if total == 0 {
        eprintln!("no samples");
        exit(1)
    }
    println!(
        "{total} samples in {:.0} s, {:.0} per second",
        started.elapsed().as_secs_f64(),
        f64::from(total) / started.elapsed().as_secs_f64()
    );

    let loader = addr2line::Loader::new(&args.elf).unwrap_or_else(|error| {
        eprintln!("{}: {error}", args.elf.display());
        exit(1)
    });
    let root = env::current_dir().unwrap_or_default();
    let mut functions = HashMap::new();
    let mut files = HashMap::new();
    for (&address, &n) in &samples {
        let (function, file) = place(&loader, address, &root);
        *functions.entry(function).or_insert(0) += n;
        *files.entry(file).or_insert(0) += n;
    }
    print("Function", functions, total);
    print("Source file", files, total);
}

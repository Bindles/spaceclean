//! spaceclean - look at what fills your disk, then remove the junk.
//!
//! No dependencies, one pass over the folder tree, charts in the terminal.

mod chart;
mod clean;
mod disk;
mod scan;

use std::env;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use chart::{human, Style};

struct Opts {
    root: PathBuf,
    clean: bool,
    clean_build: bool,
    yes: bool,
    color: bool,
}

const USAGE: &str = "\
spaceclean [PATH] [options]

  Measures a folder, draws a map of what uses the space,
  and finds temp files and caches that you can remove.

  options:
    --clean        remove the junk it finds (asks first), not build output
    --clean-build  remove build output (node_modules, target, …)
    -y, --yes      do not ask before removing
    --no-color     plain text output
    -h, --help     this text

  Without PATH it uses your home folder. Nothing is deleted
  unless you pass --clean or --clean-build.";

fn main() {
    let opts = match parse_args() {
        Some(opts) => opts,
        None => return,
    };

    let style = Style { color: opts.color };
    let width = term_width();

    if !opts.root.is_dir() {
        eprintln!("  {} is not a folder.", opts.root.display());
        std::process::exit(1);
    }

    println!();
    println!(
        "  {}  {}",
        style.bold("spaceclean"),
        style.paint(240, &opts.root.display().to_string())
    );

    if let Some((total, free)) = disk::space(&opts.root) {
        let used = total.saturating_sub(free);
        let fraction = used as f64 / total as f64;
        let drive = drive_name(&opts.root);
        println!(
            "  drive {}  {} used of {}   {} free",
            style.paint(250, &drive),
            style.paint(250, &human(used)),
            style.paint(240, &human(total)),
            style.paint(34, &human(free))
        );
        println!(
            "  {}  {}%",
            chart::meter(&style, fraction, 44, 202),
            (fraction * 100.0).round() as u64
        );
    }

    let result = scan::scan(&opts.root);

    println!(
        "\n  {}  {} in {} files, {} folders",
        style.bold("SPACE MAP"),
        style.paint(250, &human(result.total)),
        thousands(result.files),
        thousands(result.dirs)
    );
    println!();

    let rows = chart::icicle(&result.tree, width.saturating_sub(4), scan::DEPTH + 1);
    for row in &rows {
        println!("  {}", chart::render(&style, row));
    }
    println!(
        "  {}",
        style.paint(
            238,
            "each row is one folder level, width is share of the space"
        )
    );

    if !result.kinds.is_empty() {
        println!("\n  {}", style.bold("FILE TYPES"));
        println!();

        let mut named = result.kinds.clone();
        named.sort_by(|a, b| b.1.cmp(&a.1));
        if named.len() > 8 {
            let rest: u64 = named.drain(7..).map(|(_, size)| size).sum();
            named.push(("other", rest));
        }
        let pie = chart::pie(&named, 33, 15);
        let kind_total: u64 = named.iter().map(|(_, size)| size).sum();

        let legend: Vec<String> = named
            .iter()
            .enumerate()
            .map(|(index, (name, size))| {
                let percent = *size as f64 * 100.0 / kind_total as f64;
                format!(
                    "{} {:<9} {:>9} {:>4.0}%",
                    style.paint(chart::PALETTE[index % chart::PALETTE.len()], "██"),
                    name,
                    human(*size),
                    percent
                )
            })
            .collect();

        for index in 0..pie.len().max(legend.len()) {
            let left = match pie.get(index) {
                Some(row) => chart::render(&style, row),
                None => " ".repeat(33),
            };
            println!("  {}  {}", left, legend.get(index).cloned().unwrap_or_default());
        }
    }

    if !result.biggest.is_empty() {
        println!("\n  {}", style.bold("BIGGEST FILES"));
        println!();
        let largest = result.biggest.first().map(|(_, size)| *size).unwrap_or(1).max(1);
        let bar_width = 16;
        let path_width = width.saturating_sub(28).max(20);
        for (path, size) in &result.biggest {
            println!(
                "  {:>9}  {}  {}",
                style.paint(250, &human(*size)),
                chart::meter(&style, *size as f64 / largest as f64, bar_width, 45),
                style.paint(245, &fit(&path.display().to_string(), path_width))
            );
        }
    }

    if !result.junk.is_empty() {
        let total: u64 = result.junk.iter().map(|group| group.size).sum();
        let files: u64 = result.junk.iter().map(|group| group.files).sum();
        println!(
            "\n  {}  {} in {} items can go",
            style.bold("JUNK"),
            style.paint(202, &human(total)),
            thousands(files)
        );
        println!();
        for group in &result.junk {
            println!(
                "  {:>9}  {:>9}  {}",
                style.paint(202, &human(group.size)),
                style.paint(240, &format!("{} files", thousands(group.files))),
                group.name
            );
        }

        if opts.clean {
            clean::run(&result.junk, opts.yes, &style);
        } else {
            println!(
                "\n  {}",
                style.paint(240, "nothing was deleted. add --clean to remove it.")
            );
        }
    } else {
        println!("\n  {}", style.paint(34, "no junk found."));
    }

    if !result.build.is_empty() {
        let total: u64 = result.build.iter().map(|group| group.size).sum();
        println!(
            "\n  {}  {} in {} folders can be rebuilt",
            style.bold("REBUILDABLE"),
            style.paint(220, &human(total)),
            thousands(result.build.len() as u64)
        );
        println!();
        for group in result.build.iter().take(8) {
            println!(
                "  {:>9}  {:>9}  {}",
                style.paint(220, &human(group.size)),
                style.paint(240, &format!("{} files", thousands(group.files))),
                group.name
            );
        }
        if result.build.len() > 8 {
            println!(
                "  {}",
                style.paint(
                    240,
                    &format!("and {} more, mostly small ones", thousands(result.build.len() as u64 - 8))
                )
            );
        }

        if opts.clean_build {
            clean::run(&result.build, opts.yes, &style);
        } else {
            println!(
                "\n  {}",
                style.paint(
                    240,
                    "these folders come back on the next build. add --clean-build to remove them."
                )
            );
        }
    }

    if result.errors > 0 {
        println!(
            "  {}",
            style.paint(240, &format!("{} folders could not be read.", result.errors))
        );
    }
    println!();
}

fn parse_args() -> Option<Opts> {
    let mut root: Option<PathBuf> = None;
    let mut clean = false;
    let mut clean_build = false;
    let mut yes = false;
    let mut color = std::io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none();

    let args: Vec<String> = env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "-h" | "--help" => {
                println!("{}", USAGE);
                return None;
            }
            "--clean" => clean = true,
            "--clean-build" => clean_build = true,
            "-y" | "--yes" => yes = true,
            "--no-color" => color = false,
            other if other.starts_with('-') => {
                eprintln!("  unknown option: {}\n\n{}", other, USAGE);
                std::process::exit(2);
            }
            path => root = Some(PathBuf::from(path)),
        }
        index += 1;
    }

    let root = root
        .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from))
        .or_else(|| env::var_os("HOME").map(PathBuf::from))
        .or_else(|| env::current_dir().ok())?;

    Some(Opts { root, clean, clean_build, yes, color })
}

fn term_width() -> usize {
    env::var("COLUMNS")
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .filter(|width| *width >= 50)
        .unwrap_or(100)
}

fn drive_name(path: &Path) -> String {
    let text = path.display().to_string();
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return text[..2].to_string() + "\\";
    }
    match path.ancestors().last() {
        Some(root) => root.display().to_string(),
        None => text,
    }
}

fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn fit(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    let tail: String = text.chars().skip(count - max + 1).collect();
    format!("…{}", tail)
}

//! Ask, then remove the junk groups that the scanner found.

use std::fs;
use std::io::{self, Write};

use crate::chart::{human, Style};
use crate::scan::Group;

pub fn run(groups: &[Group], say_yes: bool, style: &Style) {
    let total: u64 = groups.iter().map(|group| group.size).sum();
    let files: u64 = groups.iter().map(|group| group.files).sum();

    if !say_yes {
        print!(
            "\n  Remove {} in {} items? This cannot be undone. [y/N] ",
            human(total),
            files
        );
        io::stdout().flush().ok();
        let mut answer = String::new();
        if io::stdin().read_line(&mut answer).is_err() {
            return;
        }
        let answer = answer.trim().to_ascii_lowercase();
        if answer != "y" && answer != "yes" {
            println!("  Cancelled. Nothing was removed.");
            return;
        }
    }

    let mut freed = 0u64;
    let mut removed = 0u64;
    let mut failed = 0u64;
    for group in groups {
        for (path, size) in &group.entries {
            let ok = if path.is_dir() {
                fs::remove_dir_all(path).is_ok()
            } else {
                fs::remove_file(path).is_ok()
            };
            if ok {
                freed += size;
                removed += 1;
            } else {
                failed += 1;
            }
        }
    }

    println!(
        "\n  Freed {}. {} removed, {} skipped.",
        style.paint(34, &human(freed)),
        removed,
        failed
    );
}

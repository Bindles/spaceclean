# spaceclean

A tiny disk space viewer and cleaner for the terminal. It measures a folder, draws a map of what uses the space, draws a pie of file types, lists the biggest files, and finds junk you can remove. No dependencies. One small binary.

Built in Rust. The release binary is about 400 KB.

Website: https://bindles.github.io/spaceclean/

## What it shows

- **Drive meter** — used and free space on the drive that holds the folder.
- **Space map** — a flame graph style chart. One row per folder level, and the width of a block is its share of the space.
- **File types** — a pie chart of space by file kind: images, video, audio, code, docs, archives, apps and other.
- **Biggest files** — the 8 largest files with a small bar each.
- **Junk** — temp files and caches: Windows Temp, browser caches, DirectX shader cache, npm, pip and Yarn caches, and temp files such as `*.tmp`, `*.bak` and `*~`.
- **Rebuildable** — build output that a rebuild makes again: `node_modules`, Rust `target` folders, `.next`, `.nuxt`, `.venv`, `venv`, `__pycache__` and more.

## Build and run

```sh
cargo build --release
./target/release/spaceclean            # scan your home folder, change nothing
./target/release/spaceclean C:\Users\me\Downloads
```

On Windows the binary is `target\release\spaceclean.exe`.

## Options

```
spaceclean [PATH] [options]

  --clean        remove the junk it finds (asks first), not build output
  --clean-build  remove build output (node_modules, target, …)
  -y, --yes      do not ask before removing
  --no-color     plain text output
  -h, --help     this text
```

Without `PATH` it uses your home folder.

## Safety

- Nothing is deleted unless you pass `--clean` or `--clean-build`.
- Both flags ask before they delete. Type `y` to go on. Any other answer cancels.
- `--clean` removes junk only. It never touches build output.
- `--clean-build` removes build output only. It never removes junk.
- Build folders are found only with a clear name and a marker file: `target` needs a `Cargo.toml` next to it, `.next` needs a `package.json`, and `venv` needs a `pyvenv.cfg`.
- The scanner skips symlinks and counts them as skipped if it cannot remove them.

## Example

```
  spaceclean  C:\Users\me\project

  SPACE MAP  342 KB in 3 files, 3 folders

  █project 342 KB████████████████████████████████████████████████
  █docs 293 KB█████████████████████████████████████████████████
  █big 293 KB███████████████████████████████████████████████   
  each row is one folder level, width is share of the space

  FILE TYPES

             ███████████             ██ apps         293 KB   86%
         ███████████████████         ██ images      48.8 KB   14%
       ███████████████████████       ██ other           3 B    0%

  JUNK  3 B in 1 items can go

        3 B    1 files  temp files (*.tmp, *.bak, *~, …)

  nothing was deleted. add --clean to remove it.

  REBUILDABLE  586 KB in 2 folders can be rebuilt

     391 KB    1 files  rs\target
     195 KB    1 files  app\node_modules

  these folders come back on the next build. add --clean-build to remove them.
```

## Source

| File | What it does |
|---|---|
| `src/main.rs` | Options, the report layout |
| `src/scan.rs` | Walks the folder tree, sizes, file kinds, junk and build output |
| `src/chart.rs` | Block charts: space map, pie, meters, colours |
| `src/clean.rs` | Asks, then removes what the user picked |
| `src/disk.rs` | Free and total drive space with plain OS calls |

No crates are used. `Cargo.toml` has an empty `[dependencies]` section.

## Website

The one page site is in `docs/index.html`. GitHub Pages serves it at https://bindles.github.io/spaceclean/

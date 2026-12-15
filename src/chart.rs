//! Charts drawn with block characters. No dependencies.

use crate::scan::Tree;

pub const PALETTE: [u8; 12] = [39, 202, 34, 199, 220, 45, 129, 208, 51, 196, 118, 226];

/// One row of cells: (colour, character).
pub type Row = Vec<(u8, char)>;

pub struct Style {
    pub color: bool,
}

impl Style {
    pub fn paint(&self, color: u8, text: &str) -> String {
        if self.color {
            format!("\x1b[38;5;{}m{}\x1b[0m", color, text)
        } else {
            text.to_string()
        }
    }

    pub fn bold(&self, text: &str) -> String {
        if self.color {
            format!("\x1b[1m{}\x1b[0m", text)
        } else {
            text.to_string()
        }
    }
}

/// Draw one row of cells with as few colour changes as possible.
pub fn render(style: &Style, row: &[(u8, char)]) -> String {
    let mut out = String::with_capacity(row.len() + 16);
    let mut current: Option<u8> = None;
    for &(color, ch) in row {
        if Some(color) != current {
            if style.color {
                if current.is_some() {
                    out.push_str("\x1b[0m");
                }
                out.push_str(&format!("\x1b[38;5;{}m", color));
            }
            current = Some(color);
        }
        out.push(ch);
    }
    if style.color {
        out.push_str("\x1b[0m");
    }
    out
}

pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", bytes)
    } else if value >= 100.0 {
        format!("{:.0} {}", value, UNITS[unit])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

fn short(name: &str, max: usize) -> String {
    let count = name.chars().count();
    if count <= max {
        name.to_string()
    } else {
        let head: String = name.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", head)
    }
}

/// One block on a row: a folder, or the unnamed rest of its parent.
struct Cell<'a> {
    node: Option<&'a Tree>,
    x: f32,
    width: f32,
    color: u8,
    label: String,
}

/// A flame graph style map: one row per folder level, width = share of the space.
pub fn icicle(root: &Tree, width: usize, rows: usize) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let mut level: Vec<Cell> = vec![Cell {
        node: Some(root),
        x: 0.0,
        width: width as f32,
        color: 67,
        label: format!("{} {}", short(&root.name, 24), human(root.size)),
    }];

    for row_index in 0..rows.max(1) {
        let mut cells: Row = vec![(0, ' '); width];
        for cell in &level {
            let x0 = cell.x.max(0.0).round() as usize;
            let x1 = ((cell.x + cell.width).round() as usize).min(width);
            for slot in cells.iter_mut().take(x1).skip(x0) {
                *slot = (cell.color, '█');
            }
            if cell.width >= (cell.label.chars().count() + 2) as f32 {
                for (i, ch) in cell.label.chars().enumerate() {
                    let at = x0 + 1 + i;
                    if at >= x1 {
                        break;
                    }
                    cells[at] = (cell.color, ch);
                }
            }
        }
        out.push(cells);

        if row_index + 1 >= rows {
            break;
        }

        let mut next: Vec<Cell> = Vec::new();
        for cell in &level {
            let node = match cell.node {
                Some(node) => node,
                None => continue,
            };
            if cell.width < 6.0 || node.children.is_empty() || node.size == 0 {
                continue;
            }
            let total = node.size as f32;
            let mut placed = 0u64;
            for (index, child) in node.children.iter().enumerate() {
                let child_width = cell.width * (child.size as f32 / total);
                let child_x = cell.x + cell.width * (placed as f32 / total);
                placed += child.size;
                if child_width < 1.6 {
                    continue;
                }
                next.push(Cell {
                    node: Some(child),
                    x: child_x,
                    width: child_width,
                    color: PALETTE[index % PALETTE.len()],
                    label: format!("{} {}", short(&child.name, 18), human(child.size)),
                });
            }
            let share = placed as f32 / total;
            let rest_width = cell.width - cell.width * share;
            if node.size > placed && rest_width >= 1.0 {
                next.push(Cell {
                    node: None,
                    x: cell.x + cell.width * share,
                    width: rest_width,
                    color: 238,
                    label: String::new(),
                });
            }
        }
        if next.is_empty() {
            break;
        }
        level = next;
    }

    out
}

/// A real pie: each cell becomes a block if it sits inside the circle.
pub fn pie(slices: &[(&str, u64)], cols: usize, rows: usize) -> Vec<Row> {
    let total: u64 = slices.iter().map(|s| s.1).sum();
    let mut out: Vec<Row> = Vec::new();
    if total == 0 {
        return out;
    }

    let mut edges = Vec::with_capacity(slices.len());
    let mut sum = 0.0f64;
    for (_, size) in slices {
        sum += *size as f64 / total as f64;
        edges.push(sum);
    }

    let center_x = cols as f32 / 2.0;
    let center_y = rows as f32 / 2.0;
    let radius = center_x - 0.75;

    for y in 0..rows {
        let mut row: Row = Vec::with_capacity(cols);
        for x in 0..cols {
            let dx = x as f32 + 0.5 - center_x;
            let dy = (y as f32 + 0.5 - center_y) * 2.1;
            if (dx * dx + dy * dy).sqrt() > radius {
                row.push((0, ' '));
                continue;
            }
            let mut angle = dx.atan2(-dy);
            if angle < 0.0 {
                angle += std::f32::consts::TAU;
            }
            let fraction = (angle / std::f32::consts::TAU) as f64;
            let index = edges
                .iter()
                .position(|edge| fraction <= *edge)
                .unwrap_or(edges.len() - 1);
            row.push((PALETTE[index % PALETTE.len()], '█'));
        }
        out.push(row);
    }

    out
}

/// A horizontal "how full" bar.
pub fn meter(style: &Style, fraction: f64, width: usize, color: u8) -> String {
    let filled = ((fraction.clamp(0.0, 1.0)) * width as f64).round() as usize;
    let filled = filled.min(width);
    format!(
        "{}{}",
        style.paint(color, &"█".repeat(filled)),
        style.paint(238, &"░".repeat(width - filled))
    )
}

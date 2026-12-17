//! Handwriting font geometry, Otsu thresholding, ink trimming, and glyph fallback rules
//! (pure Rust port of `src/lib/handwriting.ts`).

pub const HW_CHARS: &str = "abcdefghijklmnopqrstuvwxyz123456789";
pub const HW_COLS: usize = 7;
pub const HW_ROWS: usize = 5;
pub const HW_CELL_PX: usize = 200;
pub const HW_LABEL_PX: usize = 38;
pub const HW_INSET_PX: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub min_x: usize,
    pub min_y: usize,
    pub max_x: usize,
    pub max_y: usize,
}

impl Bounds {
    pub fn width(&self) -> usize {
        self.max_x.saturating_sub(self.min_x) + 1
    }

    pub fn height(&self) -> usize {
        self.max_y.saturating_sub(self.min_y) + 1
    }
}

/// Compute optimal binarization threshold maximizing between-class variance (Otsu's method).
pub fn otsu_threshold(gray: &[u8]) -> u8 {
    if gray.is_empty() {
        return 128;
    }
    let mut hist = [0u64; 256];
    for &px in gray {
        hist[px as usize] += 1;
    }
    let total = gray.len() as f64;
    let sum_all: f64 = hist
        .iter()
        .enumerate()
        .map(|(i, &c)| i as f64 * c as f64)
        .sum();

    let mut sum_bg = 0.0;
    let mut weight_bg = 0.0;
    let mut max_var = -1.0;
    let mut threshold = 128u8;

    for (t, &count) in hist.iter().enumerate() {
        weight_bg += count as f64;
        if weight_bg == 0.0 {
            continue;
        }
        let weight_fg = total - weight_bg;
        if weight_fg == 0.0 {
            break;
        }
        sum_bg += t as f64 * count as f64;
        let mean_bg = sum_bg / weight_bg;
        let mean_fg = (sum_all - sum_bg) / weight_fg;
        let var_between = weight_bg * weight_fg * (mean_bg - mean_fg).powi(2);
        if var_between > max_var {
            max_var = var_between;
            threshold = t as u8;
        }
    }
    threshold
}

/// Trim an ink mask (true = dark ink pixel) to its tight bounding box.
pub fn trim_ink_bounds(mask: &[bool], width: usize, height: usize) -> Option<Bounds> {
    if mask.len() != width * height || width == 0 || height == 0 {
        return None;
    }
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut found = false;

    for y in 0..height {
        let row = y * width;
        for x in 0..width {
            if mask[row + x] {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if found {
        Some(Bounds {
            min_x,
            min_y,
            max_x,
            max_y,
        })
    } else {
        None
    }
}

/// Resolve a character to its glyph lookup key and vertical scale factor
/// (uppercase uses enlarged lowercase glyph; `'0'` reuses `'o'`).
pub fn resolve_glyph_lookup(ch: char) -> (char, f32) {
    if ch == '0' {
        ('o', 1.15)
    } else if ch.is_ascii_uppercase() {
        (ch.to_ascii_lowercase(), 1.24)
    } else {
        (ch, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn otsu_separates_bimodal_ink_and_paper() {
        let mut pixels = vec![240u8; 80];
        pixels.extend(vec![30u8; 20]);
        let th = otsu_threshold(&pixels);
        assert!((30..240).contains(&th));
    }

    #[test]
    fn trims_bounds_and_maps_fallbacks() {
        let mask = vec![
            false, false, false, false, false, true, false, false, false, true, true, false, false,
            false, false, false,
        ];
        assert_eq!(
            trim_ink_bounds(&mask, 4, 4),
            Some(Bounds {
                min_x: 1,
                min_y: 1,
                max_x: 2,
                max_y: 2
            })
        );
        assert_eq!(resolve_glyph_lookup('0'), ('o', 1.15));
        assert_eq!(resolve_glyph_lookup('A'), ('a', 1.24));
    }
}

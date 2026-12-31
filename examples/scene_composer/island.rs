//! Demo-only domain generator for GSC P00.
//!
//! The composer only sees a `ProceduralInput { rect, seed }` and renders the
//! returned commands. This generator computes a deterministic island silhouette
//! from the seed and places atlas sprites strictly inside that silhouette.

use gotoo_pixel_engine::scene_composer::{
    ProceduralCommand, ProceduralGenerator, ProceduralInput, ProceduralOutput,
};
use gotoo_pixel_engine::{ImageFilter, ImageFit, ImageRegion, Pixel, Rect};

pub struct IslandGenerator;

#[derive(Clone, Copy)]
struct Mound {
    cx: f64,
    base_y: f64,
    rx: f64,
    ry: f64,
}

struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1_u64 << 53) as f64)
    }

    fn range_f64(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    fn range_i32(&mut self, low: i32, high: i32) -> i32 {
        if high <= low {
            return low;
        }
        let span = u64::from((i64::from(high) - i64::from(low) + 1) as u32);
        low + (self.next_u64() % span) as i32
    }

    fn range_usize(&mut self, low: usize, high_inclusive: usize) -> usize {
        if high_inclusive <= low {
            return low;
        }
        let span = (high_inclusive - low + 1) as u64;
        low + (self.next_u64() % span) as usize
    }
}

#[derive(Clone, Copy)]
struct Span {
    y: i32,
    x0: i32,
    x1: i32,
    color: Pixel,
}

impl IslandGenerator {
    fn mounds(input: &ProceduralInput, rng: &mut SplitMix64) -> Vec<Mound> {
        let rect = input.rect;
        let width = f64::from(rect.width);
        let height = f64::from(rect.height);
        let left = f64::from(rect.x);
        let top = f64::from(rect.y);
        let base = top + height * 0.82;
        let jitter = rng.range_f64(-0.04, 0.04) * width;
        vec![
            Mound {
                cx: left + width * 0.50 + jitter,
                base_y: base,
                rx: width * rng.range_f64(0.24, 0.30),
                ry: height * rng.range_f64(0.24, 0.32),
            },
            Mound {
                cx: left + width * rng.range_f64(0.32, 0.40),
                base_y: base - height * rng.range_f64(0.0, 0.05),
                rx: width * rng.range_f64(0.12, 0.17),
                ry: height * rng.range_f64(0.14, 0.21),
            },
            Mound {
                cx: left + width * rng.range_f64(0.60, 0.68),
                base_y: base - height * rng.range_f64(0.0, 0.05),
                rx: width * rng.range_f64(0.12, 0.17),
                ry: height * rng.range_f64(0.14, 0.21),
            },
        ]
    }

    fn silhouette(input: &ProceduralInput, rng: &mut SplitMix64) -> Vec<Span> {
        let mounds = Self::mounds(input, rng);
        let min_y = mounds
            .iter()
            .map(|mound| (mound.base_y - mound.ry).floor() as i32)
            .min()
            .unwrap_or(input.rect.y);
        let max_y = mounds
            .iter()
            .map(|mound| mound.base_y.floor() as i32)
            .max()
            .unwrap_or(input.rect.y);
        let mut raw: Vec<(i32, i32, i32)> = Vec::new();
        for y in min_y..=max_y {
            let yf = f64::from(y);
            let mut intervals: Vec<(f64, f64)> = Vec::new();
            for mound in &mounds {
                if yf > mound.base_y + 0.5 {
                    continue;
                }
                let t = (mound.base_y - yf) / mound.ry;
                if !(-0.05..=1.0).contains(&t) {
                    continue;
                }
                let clamped = t.clamp(0.0, 1.0);
                let half = mound.rx * (1.0 - clamped * clamped).sqrt();
                if half >= 0.5 {
                    intervals.push((mound.cx - half, mound.cx + half));
                }
            }
            if intervals.is_empty() {
                continue;
            }
            intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut merged: Vec<(f64, f64)> = Vec::new();
            for (start, end) in intervals {
                if let Some(last) = merged.last_mut()
                    && start <= last.1 + 0.5
                {
                    last.1 = last.1.max(end);
                    continue;
                }
                merged.push((start, end));
            }
            for (start, end) in merged {
                let x0 = start.round() as i32;
                let x1 = end.round() as i32;
                if x1 >= x0 {
                    raw.push((y, x0, x1));
                }
            }
        }
        let top = raw.first().map(|span| span.0).unwrap_or(min_y);
        let bottom = raw.last().map(|span| span.0).unwrap_or(max_y);
        let extent = (bottom - top).max(1);
        raw.into_iter()
            .map(|(y, x0, x1)| {
                let relative = f64::from(y - top) / f64::from(extent);
                let color = if relative < 0.08 {
                    Pixel::rgb(132, 220, 137)
                } else if relative < 0.35 {
                    Pixel::rgb(74, 170, 106)
                } else if relative < 0.72 {
                    Pixel::rgb(139, 106, 69)
                } else {
                    Pixel::rgb(93, 70, 48)
                };
                Span { y, x0, x1, color }
            })
            .collect()
    }
}

impl ProceduralGenerator for IslandGenerator {
    fn generate(&self, input: &ProceduralInput) -> ProceduralOutput {
        let mut rng = SplitMix64::new(input.seed ^ 0x4953_4c41_4e44_3030);
        let spans = Self::silhouette(input, &mut rng);
        let mut commands = Vec::with_capacity(spans.len() + 16);
        for span in &spans {
            commands.push(ProceduralCommand::FillRect {
                rect: Rect {
                    x: span.x0,
                    y: span.y,
                    width: (span.x1 - span.x0 + 1) as u32,
                    height: 1,
                },
                color: span.color,
            });
        }

        let Some(top) = spans.first().map(|span| span.y) else {
            return ProceduralOutput::new(commands);
        };
        let bottom = spans.last().map(|span| span.y).unwrap_or(top);
        let min_x = spans.iter().map(|span| span.x0).min().unwrap_or(0);
        let max_x = spans.iter().map(|span| span.x1).max().unwrap_or(0);
        let margin = 12_i32;
        let inside_with_margin = |x: i32, y: i32| -> bool {
            if y - margin < top || y + margin > bottom {
                return false;
            }
            for row in [y - margin, y, y + margin] {
                let Some(span) = spans.iter().find(|span| span.y == row) else {
                    return false;
                };
                if x - margin < span.x0 || x + margin > span.x1 {
                    return false;
                }
            }
            true
        };

        let spacing = ((input.rect.width.min(input.rect.height) as f64) * 0.05)
            .clamp(16.0, 26.0)
            .powi(2);
        let mut placed: Vec<(i32, i32)> = Vec::new();
        let decoration_count = 10 + rng.range_usize(0, 4);
        for _ in 0..600 {
            if placed.len() >= decoration_count {
                break;
            }
            let x = rng.range_i32(min_x + margin, max_x - margin);
            let y = rng.range_i32(top + margin, bottom - margin);
            if !inside_with_margin(x, y) {
                continue;
            }
            if placed.iter().any(|(px, py)| {
                let dx = f64::from(x - px);
                let dy = f64::from(y - py);
                dx * dx + dy * dy < spacing
            }) {
                continue;
            }
            placed.push((x, y));
            let sprite = rng.range_usize(0, 3);
            commands.push(ProceduralCommand::Image {
                asset: "island_sprites".to_string(),
                region: Some(ImageRegion::new((sprite * 16) as u32, 0, 16, 16)),
                rect: Rect {
                    x: x - 11,
                    y: y - 11,
                    width: 22,
                    height: 22,
                },
                fit: ImageFit::Contain,
                filter: ImageFilter::Nearest,
            });
        }
        ProceduralOutput::new(commands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(seed: u64) -> ProceduralInput {
        ProceduralInput {
            rect: Rect {
                x: 100,
                y: 96,
                width: 760,
                height: 360,
            },
            seed,
        }
    }

    fn inside(commands: &[ProceduralCommand], x: i32, y: i32) -> bool {
        commands.iter().any(|command| match command {
            ProceduralCommand::FillRect { rect, .. } => {
                y >= rect.y
                    && y < rect.y.saturating_add(rect.height as i32)
                    && x >= rect.x
                    && x < rect.x.saturating_add(rect.width as i32)
            }
            _ => false,
        })
    }

    #[test]
    fn same_seed_reproduces_identical_commands() {
        let generator = IslandGenerator;
        let first = generator.generate(&input(4242));
        let second = generator.generate(&input(4242));
        assert_eq!(first, second);
    }

    #[test]
    fn different_seeds_produce_different_compositions() {
        let generator = IslandGenerator;
        let first = generator.generate(&input(1));
        let second = generator.generate(&input(2));
        assert_ne!(first, second);
    }

    #[test]
    fn decorations_are_strictly_inside_the_computed_silhouette() {
        let generator = IslandGenerator;
        for seed in [0, 1, 2, 4242, 99_999] {
            let output = generator.generate(&input(seed));
            let mut image_count = 0;
            for command in &output.commands {
                if let ProceduralCommand::Image { rect, region, .. } = command {
                    image_count += 1;
                    assert!(region.is_some());
                    for y in rect.y..rect.y + rect.height as i32 {
                        for x in rect.x..rect.x + rect.width as i32 {
                            assert!(
                                inside(&output.commands, x, y),
                                "seed {seed}: sprite pixel ({x}, {y}) outside silhouette"
                            );
                        }
                    }
                }
            }
            assert!(
                image_count >= 4,
                "seed {seed}: expected several decorations"
            );
        }
    }
}

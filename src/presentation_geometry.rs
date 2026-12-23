//! Shared presentation geometry for the host viewport and pixel surfaces.
//!
//! Two historical Fit behaviours must be preserved while the mechanisms are
//! consolidated:
//!
//! - [`Viewport`](crate::Viewport) rounds the fitted dimensions from an `f64`
//!   scale (`FitRounding::Nearest`);
//! - `present_pixel_surface_fit` computes integer dimensions with truncating
//!   division and clamps them to at least one pixel (`FitRounding::Floor`).
//!
//! Integer presentation is strict by default. A Fit fallback exists only when a
//! caller explicitly asks for it; no existing mechanism does.

use crate::viewport::{Rect, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FitRounding {
    Nearest,
    Floor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScaleOutcome {
    Presented,
    PresentedViaFit,
    EmptySource,
    EmptyTarget,
    NoIntegerScale,
    Unrepresentable,
}

/// Resolved source-to-target geometry.
///
/// `dest` and the per-axis dimensions are authoritative. `scale` is only an
/// observation kept for the historical public `Viewport::scale` field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PresentationGeometry {
    source: Size,
    dest: Rect,
    outcome: ScaleOutcome,
    scale: f64,
    integer_scale: u32,
}

impl PresentationGeometry {
    pub(crate) fn fit_nearest(source: Size, target: Rect) -> Self {
        Self::fit(source, target, FitRounding::Nearest)
    }

    pub(crate) fn fit_floor(source: Size, target: Rect) -> Self {
        Self::fit(source, target, FitRounding::Floor)
    }

    pub(crate) fn integer(source: Size, target: Rect) -> Self {
        Self::integer_with_fallback(source, target, None)
    }

    fn fit(source: Size, target: Rect, rounding: FitRounding) -> Self {
        if source.width == 0 || source.height == 0 {
            return Self::empty(source, target, ScaleOutcome::EmptySource);
        }
        if target.width == 0 || target.height == 0 {
            return Self::empty(source, target, ScaleOutcome::EmptyTarget);
        }

        let scale = legacy_fit_scale(source, target);
        let (width, height) = fit_dimensions(source, target, rounding);
        let Some(dest) = place(target, width, height) else {
            return Self::empty(source, target, ScaleOutcome::Unrepresentable);
        };

        Self {
            source,
            dest,
            outcome: ScaleOutcome::Presented,
            scale,
            integer_scale: 0,
        }
    }

    /// Integer resolution. `fallback` is `None` for every production caller:
    /// the Fit fallback is a resolver capability exercised by tests, not a
    /// feature exposed by the host or by any public API.
    fn integer_with_fallback(source: Size, target: Rect, fallback: Option<FitRounding>) -> Self {
        if source.width == 0 || source.height == 0 {
            return Self::empty(source, target, ScaleOutcome::EmptySource);
        }
        if target.width == 0 || target.height == 0 {
            return Self::empty(source, target, ScaleOutcome::EmptyTarget);
        }

        let scale_x = target.width / source.width;
        let scale_y = target.height / source.height;
        let scale = scale_x.min(scale_y);

        if scale == 0 {
            if let Some(rounding) = fallback {
                let mut fit = Self::fit(source, target, rounding);
                if fit.outcome == ScaleOutcome::Presented {
                    fit.outcome = ScaleOutcome::PresentedViaFit;
                }
                return fit;
            }
            return Self::empty(source, target, ScaleOutcome::NoIntegerScale);
        }

        let Some(width) = source.width.checked_mul(scale) else {
            return Self::empty(source, target, ScaleOutcome::Unrepresentable);
        };
        let Some(height) = source.height.checked_mul(scale) else {
            return Self::empty(source, target, ScaleOutcome::Unrepresentable);
        };
        let Some(dest) = place(target, width, height) else {
            return Self::empty(source, target, ScaleOutcome::Unrepresentable);
        };

        Self {
            source,
            dest,
            outcome: ScaleOutcome::Presented,
            scale: f64::from(scale),
            integer_scale: scale,
        }
    }

    fn empty(source: Size, target: Rect, outcome: ScaleOutcome) -> Self {
        Self {
            source,
            dest: Rect {
                x: target.x,
                y: target.y,
                width: 0,
                height: 0,
            },
            outcome,
            scale: 0.0,
            integer_scale: 0,
        }
    }

    pub(crate) const fn dest(self) -> Rect {
        self.dest
    }

    pub(crate) const fn scale(self) -> f64 {
        self.scale
    }

    pub(crate) const fn integer_scale(self) -> Option<u32> {
        if self.integer_scale == 0 {
            None
        } else {
            Some(self.integer_scale)
        }
    }

    pub(crate) const fn is_presented(self) -> bool {
        matches!(
            self.outcome,
            ScaleOutcome::Presented | ScaleOutcome::PresentedViaFit
        )
    }

    #[cfg(test)]
    pub(crate) const fn outcome(self) -> ScaleOutcome {
        self.outcome
    }

    pub(crate) fn map_pixel_point(self, point: (i32, i32)) -> Option<(i32, i32)> {
        Self::map_pixel_point_in(self.source, self.dest, point)
    }

    /// Maps a point expressed in target space into the source framebuffer.
    ///
    /// The destination rectangle is supplied by the caller: mapping never
    /// recomputes the presentation independently from the geometry that was
    /// actually presented.
    pub(crate) fn map_surface_point(
        source: Size,
        dest: Rect,
        x: f64,
        y: f64,
    ) -> Option<(i32, i32)> {
        if dest.width == 0 || dest.height == 0 || !x.is_finite() || !y.is_finite() {
            return None;
        }

        let min_x = f64::from(dest.x);
        let min_y = f64::from(dest.y);
        let max_x = min_x + f64::from(dest.width);
        let max_y = min_y + f64::from(dest.height);

        if x < min_x || y < min_y || x >= max_x || y >= max_y {
            return None;
        }

        let source_x = ((x - min_x) * f64::from(source.width) / f64::from(dest.width)).floor();
        let source_y = ((y - min_y) * f64::from(source.height) / f64::from(dest.height)).floor();

        if source_x < 0.0
            || source_y < 0.0
            || source_x >= f64::from(source.width)
            || source_y >= f64::from(source.height)
        {
            return None;
        }

        Some((source_x as i32, source_y as i32))
    }

    pub(crate) fn map_pixel_point_in(
        source: Size,
        dest: Rect,
        point: (i32, i32),
    ) -> Option<(i32, i32)> {
        if dest.width == 0 || dest.height == 0 {
            return None;
        }

        let local_x = point.0.checked_sub(dest.x)?;
        let local_y = point.1.checked_sub(dest.y)?;
        if local_x < 0 || local_y < 0 {
            return None;
        }
        let local_x = u32::try_from(local_x).ok()?;
        let local_y = u32::try_from(local_y).ok()?;
        if local_x >= dest.width || local_y >= dest.height {
            return None;
        }

        let source_x =
            u64::from(local_x).checked_mul(u64::from(source.width))? / u64::from(dest.width);
        let source_y =
            u64::from(local_y).checked_mul(u64::from(source.height))? / u64::from(dest.height);

        Some((i32::try_from(source_x).ok()?, i32::try_from(source_y).ok()?))
    }
}

fn legacy_fit_scale(source: Size, target: Rect) -> f64 {
    (f64::from(target.width) / f64::from(source.width))
        .min(f64::from(target.height) / f64::from(source.height))
}

fn fit_dimensions(source: Size, target: Rect, rounding: FitRounding) -> (u32, u32) {
    match rounding {
        FitRounding::Nearest => {
            let scale = legacy_fit_scale(source, target);
            (
                (f64::from(source.width) * scale).round() as u32,
                (f64::from(source.height) * scale).round() as u32,
            )
        }
        FitRounding::Floor => {
            let target_width = u64::from(target.width);
            let target_height = u64::from(target.height);
            let source_width = u64::from(source.width);
            let source_height = u64::from(source.height);

            if target_width * source_height <= target_height * source_width {
                let height = source_height * target_width / source_width;
                (
                    target.width,
                    u32::try_from(height.max(1)).unwrap_or(u32::MAX),
                )
            } else {
                let width = source_width * target_height / source_height;
                (
                    u32::try_from(width.max(1)).unwrap_or(u32::MAX),
                    target.height,
                )
            }
        }
    }
}

fn place(target: Rect, width: u32, height: u32) -> Option<Rect> {
    let offset_x = (i64::from(target.width) - i64::from(width)) / 2;
    let offset_y = (i64::from(target.height) - i64::from(height)) / 2;
    let x = i32::try_from(i64::from(target.x) + offset_x).ok()?;
    let y = i32::try_from(i64::from(target.y) + offset_y).ok()?;
    Some(Rect {
        x,
        y,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::{FitRounding, PresentationGeometry, ScaleOutcome};
    use crate::viewport::{Rect, Size};

    fn size(width: u32, height: u32) -> Size {
        Size { width, height }
    }

    fn bounds(width: u32, height: u32) -> Rect {
        Rect {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    #[test]
    fn fit_nearest_matches_historical_viewport_cases() {
        let cases = [
            (
                size(960, 408),
                size(480, 204),
                Rect {
                    x: 0,
                    y: 0,
                    width: 960,
                    height: 408,
                },
            ),
            (
                size(1200, 408),
                size(480, 204),
                Rect {
                    x: 120,
                    y: 0,
                    width: 960,
                    height: 408,
                },
            ),
            (
                size(960, 600),
                size(480, 204),
                Rect {
                    x: 0,
                    y: 96,
                    width: 960,
                    height: 408,
                },
            ),
            (
                size(1440, 612),
                size(480, 204),
                Rect {
                    x: 0,
                    y: 0,
                    width: 1440,
                    height: 612,
                },
            ),
        ];

        for (surface, framebuffer, expected) in cases {
            let geometry = PresentationGeometry::fit_nearest(
                framebuffer,
                Rect {
                    x: 0,
                    y: 0,
                    width: surface.width,
                    height: surface.height,
                },
            );
            assert_eq!(geometry.dest(), expected);
        }
    }

    #[test]
    fn fit_floor_matches_historical_pixel_presentation() {
        let geometry = PresentationGeometry::fit_floor(size(480, 270), bounds(1280, 960));
        assert_eq!(
            geometry.dest(),
            Rect {
                x: 0,
                y: 120,
                width: 1280,
                height: 720
            }
        );

        let geometry = PresentationGeometry::fit_floor(size(540, 960), bounds(1280, 960));
        assert_eq!(
            geometry.dest(),
            Rect {
                x: 370,
                y: 0,
                width: 540,
                height: 960
            }
        );
    }

    #[test]
    fn nearest_and_floor_rounding_are_distinct_and_explicit() {
        let source = size(3, 4);
        let target = bounds(100, 2);

        let nearest = PresentationGeometry::fit_nearest(source, target);
        let floor = PresentationGeometry::fit_floor(source, target);

        assert_eq!(nearest.dest().height, 2);
        assert_eq!(nearest.dest().width, 2);
        assert_eq!(floor.dest().height, 2);
        assert_eq!(floor.dest().width, 1);
    }

    #[test]
    fn integer_uses_the_largest_fitting_scale() {
        let geometry = PresentationGeometry::integer(size(320, 180), bounds(1000, 700));
        assert_eq!(geometry.integer_scale(), Some(3));
        assert_eq!(
            geometry.dest(),
            Rect {
                x: 20,
                y: 80,
                width: 960,
                height: 540
            }
        );
        assert!(geometry.is_presented());
    }

    #[test]
    fn integer_reports_no_scale_instead_of_downscaling() {
        let geometry = PresentationGeometry::integer(size(320, 180), bounds(200, 100));
        assert_eq!(geometry.outcome(), ScaleOutcome::NoIntegerScale);
        assert!(!geometry.is_presented());
        assert_eq!(geometry.integer_scale(), None);
        assert_eq!(geometry.dest().width, 0);
        assert_eq!(geometry.dest().height, 0);
    }

    #[test]
    fn fit_fallback_requires_an_explicit_request() {
        let source = size(320, 180);
        let target = bounds(200, 100);

        assert!(!PresentationGeometry::integer(source, target).is_presented());

        let fallback =
            PresentationGeometry::integer_with_fallback(source, target, Some(FitRounding::Floor));
        assert_eq!(fallback.outcome(), ScaleOutcome::PresentedViaFit);
        assert!(fallback.is_presented());
        assert_eq!(
            fallback.dest(),
            PresentationGeometry::fit_floor(source, target).dest()
        );
    }

    #[test]
    fn mapping_is_half_open_and_rejects_non_finite_coordinates() {
        let geometry = PresentationGeometry::integer(size(10, 10), bounds(100, 100));
        let rect = geometry.dest();

        assert_eq!(
            PresentationGeometry::map_surface_point(
                size(10, 10),
                rect,
                f64::from(rect.x),
                f64::from(rect.y)
            ),
            Some((0, 0))
        );
        assert_eq!(
            PresentationGeometry::map_surface_point(
                size(10, 10),
                rect,
                f64::from(rect.x.saturating_add(rect.width as i32)),
                f64::from(rect.y)
            ),
            None
        );
        assert_eq!(
            PresentationGeometry::map_surface_point(size(10, 10), rect, f64::NAN, 0.0),
            None
        );
        assert_eq!(
            PresentationGeometry::map_surface_point(size(10, 10), rect, 0.0, f64::INFINITY),
            None
        );
    }

    #[test]
    fn integer_upscale_round_trips_every_source_cell() {
        let source = size(7, 5);
        let geometry = PresentationGeometry::integer(source, bounds(700, 500));
        assert_eq!(geometry.integer_scale(), Some(100));
        let rect = geometry.dest();

        for source_y in 0..source.height {
            for source_x in 0..source.width {
                for offset_y in 0..100 {
                    for offset_x in 0..100 {
                        let point = (
                            rect.x + (source_x * 100 + offset_x) as i32,
                            rect.y + (source_y * 100 + offset_y) as i32,
                        );
                        assert_eq!(
                            geometry.map_pixel_point(point),
                            Some((source_x as i32, source_y as i32))
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn fit_is_contained_and_deterministic_for_typical_sizes() {
        let sources = [(1, 1), (3, 5), (16, 9), (320, 180), (960, 540)];
        let targets = [
            (1, 1),
            (7, 11),
            (100, 100),
            (800, 408),
            (1000, 700),
            (1920, 1080),
        ];

        for (source_width, source_height) in sources {
            for (target_width, target_height) in targets {
                let source = size(source_width, source_height);
                let target = bounds(target_width, target_height);
                let first = PresentationGeometry::fit_nearest(source, target);
                let second = PresentationGeometry::fit_nearest(source, target);
                assert_eq!(first, second);
                if first.is_presented() {
                    assert!(first.dest().width <= target.width);
                    assert!(first.dest().height <= target.height);
                }
            }
        }
    }

    #[test]
    fn fit_downscale_is_deterministic_and_sparse() {
        let geometry = PresentationGeometry::fit_floor(size(100, 100), bounds(10, 10));
        assert_eq!(geometry.dest(), bounds(10, 10));
        assert_eq!(geometry.map_pixel_point((0, 0)), Some((0, 0)));
        assert_eq!(geometry.map_pixel_point((9, 9)), Some((90, 90)));
        assert_eq!(geometry.map_pixel_point((10, 10)), None);
        assert_eq!(geometry.map_pixel_point((10, 0)), None);
    }

    #[test]
    fn extreme_dimensions_do_not_panic() {
        for source in [
            size(1, 1),
            size(u32::MAX, 1),
            size(1, u32::MAX),
            size(u32::MAX, u32::MAX),
        ] {
            for target in [
                bounds(0, 0),
                bounds(1, 1),
                bounds(u32::MAX, 1),
                bounds(1, u32::MAX),
                bounds(u32::MAX, u32::MAX),
            ] {
                let fit = PresentationGeometry::fit_nearest(source, target);
                let floor = PresentationGeometry::fit_floor(source, target);
                let integer = PresentationGeometry::integer(source, target);
                let _ = (fit.dest(), floor.dest(), integer.dest());
            }
        }
    }
}

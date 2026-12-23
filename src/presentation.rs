use crate::presentation_geometry::PresentationGeometry;
use crate::{Framebuffer, Pixel, Rect, Size};

/// Result of presenting one low-resolution framebuffer into a high-resolution host.
///
/// The source is scaled by one integer factor with nearest-neighbour semantics and
/// centered inside the requested bounds. The returned mapping can translate host
/// pointer/touch coordinates back into source framebuffer coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelPresentation {
    pub rect: Rect,
    pub source_size: Size,
    pub scale: u32,
}

impl PixelPresentation {
    /// Maps a host-space point into the low-resolution source framebuffer.
    /// Returns `None` when the point is outside the presented pixel surface.
    pub fn map_point(self, point: (i32, i32)) -> Option<(i32, i32)> {
        if self.scale == 0 || self.rect.width == 0 || self.rect.height == 0 {
            return None;
        }
        let local_x = point.0.checked_sub(self.rect.x)?;
        let local_y = point.1.checked_sub(self.rect.y)?;
        if local_x < 0
            || local_y < 0
            || u32::try_from(local_x).ok()? >= self.rect.width
            || u32::try_from(local_y).ok()? >= self.rect.height
        {
            return None;
        }
        Some((
            local_x / i32::try_from(self.scale).ok()?,
            local_y / i32::try_from(self.scale).ok()?,
        ))
    }
}

/// Result of fitting one pixel framebuffer into arbitrary bounds while preserving
/// its aspect ratio and using nearest-neighbour sampling.
///
/// Unlike [`PixelPresentation`], this presentation is not restricted to an integer
/// scale factor. It is intended for hosts such as Arcade where maximising the useful
/// viewport is more important than preserving equal-size physical blocks for every
/// logical source pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelFitPresentation {
    pub rect: Rect,
    pub source_size: Size,
}

impl PixelFitPresentation {
    /// Maps a host-space point into source framebuffer coordinates using the same
    /// nearest-neighbour ratio used by [`present_pixel_surface_fit`].
    pub fn map_point(self, point: (i32, i32)) -> Option<(i32, i32)> {
        PresentationGeometry::map_pixel_point_in(self.source_size, self.rect, point)
    }
}

/// Presents `source` into `host` using the largest integer nearest-neighbour scale
/// that fits inside `bounds`.
///
/// This is deliberately small in scope: it is a pixel-surface composition primitive,
/// not a render graph or arbitrary layer system. Existing single-framebuffer games pay
/// no cost unless they call it.
pub fn present_pixel_surface(
    host: &mut Framebuffer,
    source: &Framebuffer,
    bounds: Rect,
) -> Option<PixelPresentation> {
    let geometry = PresentationGeometry::integer(
        Size {
            width: source.width(),
            height: source.height(),
        },
        bounds,
    );
    present_pixel_surface_with(host, source, geometry)
}

pub(crate) fn present_pixel_surface_with(
    host: &mut Framebuffer,
    source: &Framebuffer,
    geometry: PresentationGeometry,
) -> Option<PixelPresentation> {
    if !geometry.is_presented() {
        return None;
    }

    let rect = geometry.dest();
    let scale = geometry.integer_scale()?;
    let source_size = Size {
        width: source.width(),
        height: source.height(),
    };

    let bytes = source.as_rgba8();
    for source_y in 0..source.height() {
        for source_x in 0..source.width() {
            let index = (usize::try_from(source_y).ok()? * usize::try_from(source.width()).ok()?
                + usize::try_from(source_x).ok()?)
                * 4;
            let rgba = bytes.get(index..index + 4)?;
            let pixel = Pixel::rgba(rgba[0], rgba[1], rgba[2], rgba[3]);
            let destination_x = rect
                .x
                .checked_add(i32::try_from(source_x.checked_mul(scale)?).ok()?)?;
            let destination_y = rect
                .y
                .checked_add(i32::try_from(source_y.checked_mul(scale)?).ok()?)?;
            host.fill_rect(destination_x, destination_y, scale, scale, pixel);
        }
    }

    Some(PixelPresentation {
        rect,
        source_size,
        scale,
    })
}

/// Presents `source` into `host` using aspect-ratio preserving contain semantics
/// and nearest-neighbour sampling at any scale.
///
/// The destination rectangle is the largest rectangle that fits inside `bounds`.
/// Sampling is performed explicitly in framebuffer space, so no linear filtering is
/// introduced. This keeps hard pixel edges while avoiding the large unused margins
/// caused by falling back to the next-lowest integer scale.
pub fn present_pixel_surface_fit(
    host: &mut Framebuffer,
    source: &Framebuffer,
    bounds: Rect,
) -> Option<PixelFitPresentation> {
    let geometry = PresentationGeometry::fit_floor(
        Size {
            width: source.width(),
            height: source.height(),
        },
        bounds,
    );
    present_pixel_surface_fit_with(host, source, geometry)
}

pub(crate) fn present_pixel_surface_fit_with(
    host: &mut Framebuffer,
    source: &Framebuffer,
    geometry: PresentationGeometry,
) -> Option<PixelFitPresentation> {
    if !geometry.is_presented() {
        return None;
    }

    let rect = geometry.dest();
    if rect.width == 0 || rect.height == 0 {
        return None;
    }

    let source_width = u64::from(source.width());
    let source_height = u64::from(source.height());

    let bytes = source.as_rgba8();
    for destination_y in 0..rect.height {
        let source_y =
            u64::from(destination_y).checked_mul(source_height)? / u64::from(rect.height);
        for destination_x in 0..rect.width {
            let source_x =
                u64::from(destination_x).checked_mul(source_width)? / u64::from(rect.width);
            let index = (usize::try_from(source_y).ok()? * usize::try_from(source.width()).ok()?
                + usize::try_from(source_x).ok()?)
                * 4;
            let rgba = bytes.get(index..index + 4)?;
            let pixel = Pixel::rgba(rgba[0], rgba[1], rgba[2], rgba[3]);
            host.draw(
                rect.x.checked_add(i32::try_from(destination_x).ok()?)?,
                rect.y.checked_add(i32::try_from(destination_y).ok()?)?,
                pixel,
            );
        }
    }

    Some(PixelFitPresentation {
        rect,
        source_size: Size {
            width: source.width(),
            height: source.height(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_scale_is_centered_and_maps_points_back_to_source() {
        let mut host = Framebuffer::new(1280, 720);
        let source = Framebuffer::new(320, 180);
        let presentation = present_pixel_surface(
            &mut host,
            &source,
            Rect {
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
            },
        )
        .expect("4x presentation should fit");

        assert_eq!(presentation.scale, 4);
        assert_eq!(presentation.rect.x, 0);
        assert_eq!(presentation.rect.y, 0);
        assert_eq!(presentation.rect.width, 1280);
        assert_eq!(presentation.rect.height, 720);
        assert_eq!(presentation.map_point((0, 0)), Some((0, 0)));
        assert_eq!(presentation.map_point((1279, 719)), Some((319, 179)));
        assert_eq!(presentation.map_point((1280, 719)), None);
    }

    #[test]
    fn contain_centers_integer_scaled_surface_inside_non_matching_bounds() {
        let mut host = Framebuffer::new(1000, 700);
        let source = Framebuffer::new(320, 180);
        let presentation = present_pixel_surface(
            &mut host,
            &source,
            Rect {
                x: 0,
                y: 0,
                width: 1000,
                height: 700,
            },
        )
        .expect("3x presentation should fit");

        assert_eq!(presentation.scale, 3);
        assert_eq!(presentation.rect.width, 960);
        assert_eq!(presentation.rect.height, 540);
        assert_eq!(presentation.rect.x, 20);
        assert_eq!(presentation.rect.y, 80);
        assert_eq!(presentation.map_point((20, 80)), Some((0, 0)));
        assert_eq!(presentation.map_point((979, 619)), Some((319, 179)));
        assert_eq!(presentation.map_point((19, 80)), None);
    }

    #[test]
    fn adaptive_fit_uses_full_available_width_for_landscape_game() {
        let mut host = Framebuffer::new(1280, 960);
        let source = Framebuffer::new(480, 270);
        let presentation = present_pixel_surface_fit(
            &mut host,
            &source,
            Rect {
                x: 0,
                y: 0,
                width: 1280,
                height: 960,
            },
        )
        .expect("16:9 surface should fit");

        assert_eq!(presentation.rect.width, 1280);
        assert_eq!(presentation.rect.height, 720);
        assert_eq!(presentation.rect.x, 0);
        assert_eq!(presentation.rect.y, 120);
        assert_eq!(presentation.map_point((0, 120)), Some((0, 0)));
        assert_eq!(presentation.map_point((1279, 839)), Some((479, 269)));
    }

    #[test]
    fn adaptive_fit_keeps_portrait_surface_one_to_one_when_height_matches() {
        let mut host = Framebuffer::new(1280, 960);
        let source = Framebuffer::new(540, 960);
        let presentation = present_pixel_surface_fit(
            &mut host,
            &source,
            Rect {
                x: 0,
                y: 0,
                width: 1280,
                height: 960,
            },
        )
        .expect("portrait surface should fit");

        assert_eq!(presentation.rect.width, 540);
        assert_eq!(presentation.rect.height, 960);
        assert_eq!(presentation.rect.x, 370);
        assert_eq!(presentation.rect.y, 0);
    }

    fn probe_points(rect: Rect) -> Vec<(i32, i32)> {
        let right = rect.x.saturating_add(rect.width as i32);
        let bottom = rect.y.saturating_add(rect.height as i32);
        vec![
            (rect.x, rect.y),
            (rect.x.saturating_sub(1), rect.y),
            (rect.x, rect.y.saturating_sub(1)),
            (right.saturating_sub(1), bottom.saturating_sub(1)),
            (right, rect.y),
            (rect.x, bottom),
            (right, bottom),
            (i32::MIN, i32::MIN),
            (i32::MAX, i32::MAX),
        ]
    }

    #[test]
    fn resolved_pixel_presentation_mapping_matches_shared_geometry() {
        let sources = [(1, 1), (3, 5), (16, 9), (320, 180)];
        let bounds = [
            Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
            Rect {
                x: 7,
                y: 11,
                width: 320,
                height: 200,
            },
            Rect {
                x: 5,
                y: 5,
                width: 1000,
                height: 700,
            },
            Rect {
                x: 0,
                y: 0,
                width: 50,
                height: 100,
            },
        ];

        for (source_width, source_height) in sources {
            let source = Framebuffer::new(source_width, source_height);
            for bounds in bounds {
                let mut host = Framebuffer::new(bounds.width.max(1), bounds.height.max(1));
                if let Some(presentation) = present_pixel_surface(&mut host, &source, bounds) {
                    for point in probe_points(presentation.rect) {
                        assert_eq!(
                            presentation.map_point(point),
                            crate::presentation_geometry::PresentationGeometry::map_pixel_point_in(
                                presentation.source_size,
                                presentation.rect,
                                point
                            )
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn resolved_pixel_fit_mapping_matches_shared_geometry() {
        let sources = [(1, 1), (3, 5), (16, 9), (320, 180)];
        let bounds = [
            Rect {
                x: 0,
                y: 0,
                width: 95,
                height: 95,
            },
            Rect {
                x: 7,
                y: 11,
                width: 320,
                height: 200,
            },
            Rect {
                x: 5,
                y: 5,
                width: 1000,
                height: 700,
            },
            Rect {
                x: 0,
                y: 0,
                width: 50,
                height: 100,
            },
        ];

        for (source_width, source_height) in sources {
            let source = Framebuffer::new(source_width, source_height);
            for bounds in bounds {
                let mut host = Framebuffer::new(bounds.width.max(1), bounds.height.max(1));
                if let Some(presentation) = present_pixel_surface_fit(&mut host, &source, bounds) {
                    for point in probe_points(presentation.rect) {
                        assert_eq!(
                            presentation.map_point(point),
                            crate::presentation_geometry::PresentationGeometry::map_pixel_point_in(
                                presentation.source_size,
                                presentation.rect,
                                point
                            )
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn pixel_presentation_keeps_legacy_scale_mapping_for_inconsistent_values() {
        let presentation = PixelPresentation {
            rect: Rect {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            },
            source_size: Size {
                width: 3,
                height: 3,
            },
            scale: 2,
        };

        assert_eq!(presentation.map_point((9, 9)), Some((4, 4)));
        assert_eq!(
            crate::presentation_geometry::PresentationGeometry::map_pixel_point_in(
                presentation.source_size,
                presentation.rect,
                (9, 9)
            ),
            Some((2, 2))
        );
    }
}

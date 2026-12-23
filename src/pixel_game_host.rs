use crate::presentation::{present_pixel_surface_fit_with, present_pixel_surface_with};
use crate::presentation_geometry::PresentationGeometry;
use crate::{
    Frame, Framebuffer, Game, GameResult, Input, PixelFitPresentation, PixelPresentation, Rect,
    Size, ToolFrame, ToolWindowConfig, Viewport, present_pixel_surface, present_pixel_surface_fit,
};

/// Provisional P6 helper for hosting one low-resolution `Game` inside a
/// high-resolution parent frame.
///
/// This intentionally solves only the Native keyboard/gamepad case proven by
/// Arcade. The child currently receives the parent's `Input` snapshot unchanged,
/// so pointer/touch coordinates remain host-space and are therefore outside this
/// helper's validated contract. A mapped pointer/touch contract remains a
/// separate P6/P7 concern.
pub struct PixelGameHost {
    game: Box<dyn Game>,
    framebuffer: Framebuffer,
    size: Size,
}

impl PixelGameHost {
    pub fn from_boxed(game: Box<dyn Game>, size: Size) -> Self {
        Self {
            game,
            framebuffer: Framebuffer::new(size.width, size.height),
            size,
        }
    }

    pub fn new<G: Game + 'static>(game: G, size: Size) -> Self {
        Self::from_boxed(Box::new(game), size)
    }

    pub const fn size(&self) -> Size {
        self.size
    }

    pub fn framebuffer(&self) -> &Framebuffer {
        &self.framebuffer
    }

    pub fn tool_window_config(&self) -> Option<ToolWindowConfig> {
        self.game.tool_window_config()
    }

    pub fn update_tool_window(&mut self, frame: &mut ToolFrame<'_>) {
        self.game.update_tool_window(frame);
    }

    pub fn tool_window_closed(&mut self) {
        self.game.tool_window_closed();
    }

    /// Presentation must follow the framebuffer that actually exists after the
    /// child update, as it did before input mapping was introduced. A child
    /// that reassigns its own framebuffer is a legacy escape hatch, not a
    /// supported dynamic-resolution feature: input stays in the declared
    /// `self.size` space so it remains coherent with the child `Frame`, while
    /// presentation follows the effective size. The two spaces may therefore
    /// diverge for a child that keeps a different framebuffer size.
    fn effective_geometry(
        &self,
        declared: PresentationGeometry,
        bounds: Rect,
        fit: bool,
    ) -> PresentationGeometry {
        let effective = Size {
            width: self.framebuffer.width(),
            height: self.framebuffer.height(),
        };
        if effective == self.size {
            declared
        } else if fit {
            PresentationGeometry::fit_floor(effective, bounds)
        } else {
            PresentationGeometry::integer(effective, bounds)
        }
    }

    fn update_child(&mut self, host: &mut Frame<'_>, input: &Input) -> GameResult {
        let mut child = Frame {
            framebuffer: &mut self.framebuffer,
            input,
            delta_time: host.delta_time,
            storage: &mut *host.storage,
            audio: &mut *host.audio,
            surface_size: self.size,
            viewport: Viewport::new(self.size, self.size),
        };
        self.game.update(&mut child)
    }

    /// Updates a keyboard/gamepad-oriented child and presents its low-resolution
    /// framebuffer into `bounds` using integer-nearest composition.
    ///
    /// Pointer/touch consumers must not use this provisional method until the
    /// mapped-input contract is implemented.
    pub fn update_and_present(
        &mut self,
        host: &mut Frame<'_>,
        bounds: Rect,
    ) -> (GameResult, Option<PixelPresentation>) {
        let input_geometry = PresentationGeometry::integer(self.size, bounds);
        let input = host
            .input
            .map_positions(|point| input_geometry.map_pixel_point(point));
        let result = self.update_child(host, &input);
        let presentation_geometry = self.effective_geometry(input_geometry, bounds, false);
        let presentation =
            present_pixel_surface_with(host.framebuffer, &self.framebuffer, presentation_geometry);
        (result, presentation)
    }

    /// Updates a keyboard/gamepad-oriented child and fits its framebuffer into
    /// `bounds` using aspect-ratio preserving nearest-neighbour sampling at any scale.
    ///
    /// This is opt-in because it trades uniform physical pixel block sizes for better
    /// viewport utilisation. It remains nearest-neighbour and never introduces linear
    /// filtering.
    pub fn update_and_present_fit(
        &mut self,
        host: &mut Frame<'_>,
        bounds: Rect,
    ) -> (GameResult, Option<PixelFitPresentation>) {
        let input_geometry = PresentationGeometry::fit_floor(self.size, bounds);
        let input = host
            .input
            .map_positions(|point| input_geometry.map_pixel_point(point));
        let result = self.update_child(host, &input);
        let presentation_geometry = self.effective_geometry(input_geometry, bounds, true);
        let presentation = present_pixel_surface_fit_with(
            host.framebuffer,
            &self.framebuffer,
            presentation_geometry,
        );
        (result, presentation)
    }

    /// Compatibility alias kept during the P6 API-shape audit.
    pub fn update_and_present_shared_input(
        &mut self,
        host: &mut Frame<'_>,
        bounds: Rect,
    ) -> (GameResult, Option<PixelPresentation>) {
        self.update_and_present(host, bounds)
    }

    pub fn present(&self, host: &mut Framebuffer, bounds: Rect) -> Option<PixelPresentation> {
        present_pixel_surface(host, &self.framebuffer, bounds)
    }

    pub fn present_fit(
        &self,
        host: &mut Framebuffer,
        bounds: Rect,
    ) -> Option<PixelFitPresentation> {
        present_pixel_surface_fit(host, &self.framebuffer, bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::PixelGameHost;
    use crate::{
        Frame, Framebuffer, Game, GameResult, Input, Key, MouseButton, NoopAudio, NoopStorage,
        PixelFitPresentation, PixelPresentation, Rect, Size, Touch, TouchPhase, Viewport,
    };
    use std::{cell::RefCell, rc::Rc, time::Duration};

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct Recorded {
        mouse: Option<(i32, i32)>,
        touches: Vec<Touch>,
        key_a: bool,
        left_button: bool,
        wheel: i32,
    }

    struct RecordingGame(Rc<RefCell<Recorded>>);

    impl Game for RecordingGame {
        fn update(&mut self, frame: &mut Frame<'_>) -> GameResult {
            *self.0.borrow_mut() = Recorded {
                mouse: frame.input.mouse_position(),
                touches: frame.input.touches().to_vec(),
                key_a: frame.input.key(Key::A).pressed(),
                left_button: frame.input.mouse_button(MouseButton::Left).pressed(),
                wheel: frame.input.mouse_wheel_steps(),
            };
            GameResult::Continue
        }
    }

    fn run_host_game<G: Game + 'static>(
        game: G,
        input: &Input,
        bounds: Rect,
        fit: bool,
    ) -> (
        GameResult,
        Option<PixelPresentation>,
        Option<PixelFitPresentation>,
    ) {
        let mut host_game = PixelGameHost::new(
            game,
            Size {
                width: 10,
                height: 10,
            },
        );
        let mut framebuffer = Framebuffer::new(100, 100);
        let mut storage = NoopStorage;
        let mut audio = NoopAudio::default();
        let mut frame = Frame {
            framebuffer: &mut framebuffer,
            input,
            delta_time: Duration::ZERO,
            storage: &mut storage,
            audio: &mut audio,
            surface_size: Size {
                width: 100,
                height: 100,
            },
            viewport: Viewport::new(
                Size {
                    width: 100,
                    height: 100,
                },
                Size {
                    width: 100,
                    height: 100,
                },
            ),
        };

        if fit {
            let (result, presentation) = host_game.update_and_present_fit(&mut frame, bounds);
            (result, None, presentation)
        } else {
            let (result, presentation) = host_game.update_and_present(&mut frame, bounds);
            (result, presentation, None)
        }
    }

    fn run_host(input: &Input, bounds: Rect, fit: bool) -> Recorded {
        let recorded = Rc::new(RefCell::new(Recorded::default()));
        let (result, _, _) = run_host_game(RecordingGame(Rc::clone(&recorded)), input, bounds, fit);
        assert_eq!(result, GameResult::Continue);
        recorded.borrow().clone()
    }

    struct ReassigningGame {
        size: Size,
    }

    impl Game for ReassigningGame {
        fn update(&mut self, frame: &mut Frame<'_>) -> GameResult {
            *frame.framebuffer = Framebuffer::new(self.size.width, self.size.height);
            GameResult::Continue
        }
    }

    #[test]
    fn presentation_follows_effective_child_framebuffer_after_reassignment() {
        let input = Input::default();
        let (result, presentation, _) = run_host_game(
            ReassigningGame {
                size: Size {
                    width: 20,
                    height: 10,
                },
            },
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 95,
                height: 95,
            },
            false,
        );

        assert_eq!(result, GameResult::Continue);
        let presentation = presentation.expect("20x10 must fit at integer scale");
        assert_eq!(
            presentation.source_size,
            Size {
                width: 20,
                height: 10
            }
        );
        assert_eq!(presentation.scale, 4);
        assert_eq!(
            presentation.rect,
            Rect {
                x: 7,
                y: 27,
                width: 80,
                height: 40
            }
        );
    }

    #[test]
    fn integer_host_maps_pointer_and_touch_into_child_space() {
        let mut input = Input::default();
        input.set_mouse_position(Some((10, 10)));
        input.push_touch(Touch {
            id: 1,
            phase: TouchPhase::Started,
            position: Some((10, 10)),
        });
        input.push_touch(Touch {
            id: 2,
            phase: TouchPhase::Moved,
            position: Some((90, 90)),
        });

        let recorded = run_host(
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
            false,
        );

        assert_eq!(recorded.mouse, Some((1, 1)));
        assert_eq!(recorded.touches.len(), 2);
        assert_eq!(recorded.touches[0].id, 1);
        assert_eq!(recorded.touches[0].phase, TouchPhase::Started);
        assert_eq!(recorded.touches[0].position, Some((1, 1)));
        assert_eq!(recorded.touches[1].id, 2);
        assert_eq!(recorded.touches[1].phase, TouchPhase::Moved);
        assert_eq!(recorded.touches[1].position, Some((9, 9)));
    }

    #[test]
    fn child_letterbox_yields_no_coordinates_without_dropping_contacts() {
        let mut input = Input::default();
        input.set_mouse_position(Some((10, 10)));
        input.push_touch(Touch {
            id: 7,
            phase: TouchPhase::Ended,
            position: Some((10, 10)),
        });

        let recorded = run_host(
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 50,
                height: 100,
            },
            true,
        );

        assert_eq!(recorded.mouse, None);
        assert_eq!(recorded.touches.len(), 1);
        assert_eq!(recorded.touches[0].id, 7);
        assert_eq!(recorded.touches[0].phase, TouchPhase::Ended);
        assert_eq!(recorded.touches[0].position, None);
    }

    #[test]
    fn fit_mapping_is_half_open_at_fractional_edges() {
        let mut input = Input::default();
        input.set_mouse_position(Some((94, 94)));
        let inside = run_host(
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 95,
                height: 95,
            },
            true,
        );
        assert_eq!(inside.mouse, Some((9, 9)));

        input.set_mouse_position(Some((95, 95)));
        let outside = run_host(
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 95,
                height: 95,
            },
            true,
        );
        assert_eq!(outside.mouse, None);
    }

    #[test]
    fn touch_order_and_every_phase_survive_mapping() {
        let mut input = Input::default();
        let phases = [
            TouchPhase::Started,
            TouchPhase::Moved,
            TouchPhase::Ended,
            TouchPhase::Cancelled,
        ];
        for (index, phase) in phases.iter().copied().enumerate() {
            input.push_touch(Touch {
                id: index as u64,
                phase,
                position: Some((20, 20)),
            });
        }

        let recorded = run_host(
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
            false,
        );

        assert_eq!(recorded.touches.len(), phases.len());
        for (index, phase) in phases.iter().copied().enumerate() {
            assert_eq!(recorded.touches[index].id, index as u64);
            assert_eq!(recorded.touches[index].phase, phase);
            assert_eq!(recorded.touches[index].position, Some((2, 2)));
        }
    }

    #[test]
    fn child_geometry_change_remaps_without_host_resize() {
        let mut input = Input::default();
        input.set_mouse_position(Some((40, 40)));

        let first = run_host(
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
            false,
        );
        let second = run_host(
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 50,
                height: 50,
            },
            false,
        );

        assert_eq!(first.mouse, Some((4, 4)));
        assert_eq!(second.mouse, Some((8, 8)));
    }

    #[test]
    fn keyboard_buttons_and_wheel_are_shared_unchanged() {
        let mut input = Input::default();
        input.press_key(Key::A);
        input.press_mouse_button(MouseButton::Left);
        input.add_mouse_wheel_steps(3);

        let recorded = run_host(
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
            false,
        );

        assert!(recorded.key_a);
        assert!(recorded.left_button);
        assert_eq!(recorded.wheel, 3);
    }

    #[test]
    fn absent_integer_scale_keeps_identity_without_position() {
        let mut input = Input::default();
        input.push_touch(Touch {
            id: 5,
            phase: TouchPhase::Cancelled,
            position: Some((2, 2)),
        });

        let recorded = run_host(
            &input,
            Rect {
                x: 0,
                y: 0,
                width: 5,
                height: 5,
            },
            false,
        );

        assert_eq!(recorded.touches.len(), 1);
        assert_eq!(recorded.touches[0].id, 5);
        assert_eq!(recorded.touches[0].phase, TouchPhase::Cancelled);
        assert_eq!(recorded.touches[0].position, None);
    }
}

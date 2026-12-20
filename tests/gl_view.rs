//! Content drawn by the application's own OpenGL code. The tests that draw need a driver with EGL
//! device support and are skipped without one.

#![cfg(not(target_os = "macos"))] // It has no EGL.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use glow::HasContext;
use pleach::{prelude::*, render::Headless, testing::Harness};

const RED: Color = Color::hex(0xff0000);
const GREEN: Color = Color::hex(0x00ff00);
const BLUE: Color = Color::hex(0x0000ff);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Call {
    Setup,
    Draw(u32, u32),
    Presented,
    Cleanup,
}

/// Red above and green below, with an alpha of zero everywhere.
#[derive(Default)]
struct Probe {
    calls: Rc<RefCell<Vec<Call>>>,
    gl: Option<glow::Context>,
    fails: bool,
    messy: bool,
}

impl Probe {
    fn gl(&self) -> &glow::Context {
        let gl = self.gl.as_ref().expect("setup comes first");
        unsafe {
            assert_eq!(gl.get_error(), glow::NO_ERROR);
            assert!(!gl.get_parameter_string(glow::VERSION).is_empty(), "the context must be current");
            for state in [glow::BLEND, glow::SCISSOR_TEST, glow::DEPTH_TEST, glow::STENCIL_TEST, glow::CULL_FACE] {
                assert!(!gl.is_enabled(state), "every call starts from the defaults");
            }
            assert_eq!(gl.get_parameter_i32(glow::CURRENT_PROGRAM), 0);
            assert_eq!(gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING), 0);
            assert_eq!(gl.get_parameter_i32(glow::ACTIVE_TEXTURE), glow::TEXTURE0 as i32);
            assert_eq!(gl.get_parameter_i32(glow::TEXTURE_BINDING_2D), 0);
            assert_eq!(gl.get_parameter_i32(glow::UNPACK_ALIGNMENT), 4);
        }
        gl
    }

    /// Leaves nearly everything that could disturb somebody else's drawing in a bad state.
    fn make_a_mess(&self) {
        let gl = self.gl();
        unsafe {
            for state in [
                glow::BLEND,
                glow::SCISSOR_TEST,
                glow::DEPTH_TEST,
                glow::STENCIL_TEST,
                glow::CULL_FACE,
                glow::RASTERIZER_DISCARD,
                glow::COLOR_LOGIC_OP,
                glow::FRAMEBUFFER_SRGB,
                glow::PRIMITIVE_RESTART,
                glow::SAMPLE_COVERAGE,
                glow::CLIP_DISTANCE0,
            ] {
                gl.enable(state);
            }
            gl.sample_coverage(0.0, false);
            gl.scissor(0, 0, 1, 1);
            gl.viewport(3, 3, 5, 5);
            gl.depth_func(glow::NEVER);
            gl.stencil_func(glow::NEVER, 1, 1);
            gl.cull_face(glow::FRONT_AND_BACK);
            gl.color_mask(false, true, false, false);
            gl.blend_equation(glow::FUNC_REVERSE_SUBTRACT);
            gl.blend_func_separate(glow::ZERO, glow::ONE, glow::ZERO, glow::ZERO);
            gl.polygon_mode(glow::FRONT_AND_BACK, glow::LINE);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 3);
            gl.pixel_store_i32(glow::UNPACK_SKIP_PIXELS, 2);
            let buffer = gl.create_buffer().unwrap();
            for target in [glow::ARRAY_BUFFER, glow::PIXEL_UNPACK_BUFFER, glow::PIXEL_PACK_BUFFER] {
                gl.bind_buffer(target, Some(buffer));
            }
            let sampler = gl.create_sampler().unwrap();
            gl.sampler_parameter_i32(sampler, glow::TEXTURE_MIN_FILTER, glow::NEAREST_MIPMAP_NEAREST as i32);
            for unit in 0..4 {
                gl.bind_sampler(unit, Some(sampler));
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, Some(gl.create_texture().unwrap()));
            }
            let vao = gl.create_vertex_array().unwrap();
            gl.bind_vertex_array(Some(vao));
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }
}

impl GlContent for Probe {
    fn setup(&mut self, gl: &GlLoader) -> pleach::Result {
        self.calls.borrow_mut().push(Call::Setup);
        if self.fails {
            return Err("no decoder".into());
        }
        assert!(!gl.get_proc_address(c"glClear").is_null());
        self.gl = Some(unsafe { glow::Context::from_loader_function_cstr(|name| gl.get_proc_address(name)) });
        self.gl();
        Ok(())
    }

    fn draw(&mut self, target: &GlTarget) {
        let gl = self.gl();
        let (w, h) = (target.width as i32, target.height as i32);
        unsafe {
            assert_eq!(gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING), target.framebuffer as i32);
            gl.clear_color(1.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(0, 0, w, h / 2);
            gl.clear_color(0.0, 1.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.disable(glow::SCISSOR_TEST);
        }
        if self.messy {
            self.make_a_mess();
        }
        self.calls.borrow_mut().push(Call::Draw(target.width, target.height));
    }

    fn presented(&mut self) {
        self.gl();
        self.calls.borrow_mut().push(Call::Presented);
    }

    fn cleanup(&mut self) {
        self.gl();
        self.calls.borrow_mut().push(Call::Cleanup);
    }
}

fn probe() -> (Probe, Rc<RefCell<Vec<Call>>>) {
    let p = Probe::default();
    let calls = p.calls.clone();
    (p, calls)
}

fn take(calls: &RefCell<Vec<Call>>) -> Vec<Call> {
    std::mem::take(&mut calls.borrow_mut())
}

fn pixel(img: &image::RgbaImage, x: u32, y: u32) -> Color {
    let p = img.get_pixel(x, y).0;
    Color::rgba(p[0], p[1], p[2], p[3])
}

/// One test, because every context needs its own thread and they are slow to make.
#[test]
fn drawing() {
    let mut gpu = match Headless::new() {
        Ok(g) => g,
        Err(e) => return eprintln!("skipped, no offscreen OpenGL: {e}"),
    };
    it_fills_its_rectangle_and_hides_what_is_behind(&mut gpu);
    it_is_clipped_and_other_nodes_go_on_top(&mut gpu);
    it_gets_physical_pixels(&mut gpu);
    it_only_draws_when_asked_or_resized(&mut gpu);
    moving_and_hiding_keep_it_alive(&mut gpu);
    a_look_stretches_the_finished_picture(&mut gpu);
    a_mess_changes_nothing_else(&mut gpu);
    failing_to_set_up_is_reported_once(&mut gpu);
    two_views_keep_apart(&mut gpu);
    removing_it_cleans_up(&mut gpu);
    the_end_of_the_renderer_cleans_up(gpu);
}

fn it_fills_its_rectangle_and_hides_what_is_behind(gpu: &mut Headless) {
    let mut t = Harness::new(40.0, 40.0);
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    t.ui.add(area, ColorRect::new(BLUE).anchor(Anchor::FullRect, 0.0));
    let (p, calls) = probe();
    t.ui.add(area, GlView::new(p).anchor(Anchor::FullRect, 10.0));
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), [Call::Setup, Call::Draw(20, 20), Call::Presented]);
    for (x, y, c) in [(9, 15, BLUE), (10, 10, RED), (29, 19, RED), (10, 20, GREEN), (29, 29, GREEN), (30, 25, BLUE)] {
        assert_eq!(pixel(&img, x, y), c, "at {x}, {y}");
    }
}

fn it_is_clipped_and_other_nodes_go_on_top(gpu: &mut Headless) {
    let mut t = Harness::new(60.0, 60.0);
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    let scroll = t.ui.add(area, ScrollContainer::new().min_size((40.0, 50.0)));
    let (p, calls) = probe();
    t.ui.add(scroll, GlView::new(p).min_size((20.0, 200.0)));
    t.ui.add(area, ColorRect::new(BLUE).min_size((10.0, 10.0)));
    let img = gpu.capture(&mut t.ui).unwrap();
    assert!(matches!(take(&calls)[1], Call::Draw(_, 200)), "it is as large as the node, not as the visible part");
    assert_eq!((pixel(&img, 5, 5), pixel(&img, 15, 5), pixel(&img, 15, 49)), (BLUE, RED, RED));
    let below = pixel(&img, 15, 50);
    assert!(below != RED && below != GREEN);
}

fn it_gets_physical_pixels(gpu: &mut Headless) {
    let mut t = Harness::new(100.0, 60.0);
    let root = t.ui.root();
    let (p, calls) = probe();
    t.ui.add(root, GlView::new(p));
    gpu.capture(&mut t.ui).unwrap();
    t.ui.set_zoom(2.0);
    gpu.capture(&mut t.ui).unwrap();
    t.ui.resize(vec2(100.0, 60.0), 1.5);
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!((pixel(&img, 149, 44), pixel(&img, 149, 45)), (RED, GREEN));
    t.ui.resize(vec2(33.0, 21.0), 1.0);
    gpu.capture(&mut t.ui).unwrap();
    let draws: Vec<_> = take(&calls).into_iter().filter(|c| matches!(c, Call::Draw(..))).collect();
    // Zooming alone does not change how many pixels there are to fill.
    assert_eq!(draws, [Call::Draw(100, 60), Call::Draw(150, 90), Call::Draw(33, 21)]);
}

fn it_only_draws_when_asked_or_resized(gpu: &mut Headless) {
    let mut t = Harness::new(100.0, 60.0);
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    let (p, calls) = probe();
    let view = t.ui.add(area, GlView::new(p).anchor(Anchor::FullRect, 0.0));
    let button = t.ui.add(area, Button::new("Play"));
    gpu.capture(&mut t.ui).unwrap();
    take(&calls);

    t.hover(button);
    assert!(t.ui.needs_redraw());
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), [], "the last picture is used again");
    assert_eq!(pixel(&img, 99, 59), GREEN);

    t.ui.redraw_view(view);
    t.ui.redraw_view(view);
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), [Call::Draw(100, 60), Call::Presented]);
}

fn moving_and_hiding_keep_it_alive(gpu: &mut Headless) {
    let mut t = Harness::new(100.0, 60.0);
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    let left = t.ui.add(area, Control.min_size((30.0, 30.0)));
    let right = t.ui.add(area, Control.min_size((50.0, 50.0)).anchor(Anchor::BottomRight, 0.0));
    let (p, calls) = probe();
    let view = t.ui.add(left, GlView::new(p).min_size((20.0, 20.0)));
    gpu.capture(&mut t.ui).unwrap();
    take(&calls);

    t.ui.reparent(view, right);
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), [], "the same size needs no new picture");
    assert_eq!(pixel(&img, 50, 10), RED);

    t.ui.hide(view);
    t.ui.redraw_view(view);
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), []);
    t.ui.show(view);
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), [Call::Draw(20, 20), Call::Presented], "it catches up once it is visible");

    t.ui.props_mut(view).anchor = Anchor::FullRect;
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), [Call::Draw(50, 50), Call::Presented]);
}

fn a_look_stretches_the_finished_picture(gpu: &mut Headless) {
    let mut t = Harness::new(100.0, 100.0);
    let root = t.ui.root();
    let (p, calls) = probe();
    let view = t.ui.add(root, GlView::new(p));
    gpu.capture(&mut t.ui).unwrap();
    take(&calls);
    t.ui.set_look(view, Look { scale: 0.5, offset: vec2(25.0, 0.0), ..Look::default() });
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), [], "it keeps its size");
    assert_eq!((pixel(&img, 50, 25), pixel(&img, 99, 74)), (RED, GREEN));
    assert!(![RED, GREEN].contains(&pixel(&img, 49, 50)));
    t.ui.redraw_view(view);
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls)[0], Call::Draw(100, 100));
}

fn a_mess_changes_nothing_else(gpu: &mut Headless) {
    let mut scene = |messy: bool| {
        let mut t = Harness::new(200.0, 120.0);
        let root = t.ui.root();
        let col = t.ui.add(root, VBoxContainer::new());
        let view = t.ui.add(col, GlView::new(Probe { messy, ..Probe::default() }).min_size((50.0, 30.0)));
        let pixels = (0..64 * 4).map(|i| if i % 4 == 3 { 255 } else { i as u8 }).collect();
        t.ui.add(col, TextureRect::new(Texture::from_rgba(8, 8, pixels)).min_size((30.0, 30.0)));
        // New text in each round, so that glyphs are uploaded after the mess as well.
        let label = t.ui.add(col, Label::new(""));
        let mut shots = Vec::new();
        for size in [17.3, 18.4] {
            let style = StyleOverride { font_size: Some(size), ..StyleOverride::default() };
            t.ui.props_mut(label).style = style;
            t.ui[label].set_text(format!("Round {size}"));
            t.ui.redraw_view(view);
            shots.push(gpu.capture(&mut t.ui).unwrap());
        }
        shots
    };
    let messy = scene(true);
    let clean = scene(false);
    assert!(messy == clean, "the interface looks different after a view has drawn");
}

fn failing_to_set_up_is_reported_once(gpu: &mut Headless) {
    let mut t = Harness::new(40.0, 40.0);
    t.ui.insert_state(Vec::<String>::new());
    let root = t.ui.root();
    let calls = Rc::default();
    let view = t.ui.add(root, GlView::new(Probe { fails: true, calls: Rc::clone(&calls), ..Probe::default() }));
    t.ui.connect(view, GlView::FAILED, |ui, message| ui.state_mut::<Vec<String>>().push(message));
    for _ in 0..2 {
        t.ui.redraw_view(view);
        let img = gpu.capture(&mut t.ui).unwrap();
        assert_ne!(pixel(&img, 5, 5), RED);
        t.advance(Duration::from_millis(10));
    }
    t.ui.remove(view);
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!(t.ui.state::<Vec<String>>(), &["no decoder"]);
    assert_eq!(take(&calls), [Call::Setup]);
}

fn two_views_keep_apart(gpu: &mut Headless) {
    let mut t = Harness::new(60.0, 20.0);
    let root = t.ui.root();
    let row = t.ui.add(root, HBoxContainer::new().gap(0.0));
    let ((a, a_calls), (b, b_calls)) = (probe(), probe());
    let first = t.ui.add(row, GlView::new(a).min_size((20.0, 20.0)));
    let second = t.ui.add(row, GlView::new(b).min_size((40.0, 20.0)));
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!((pixel(&img, 10, 5), pixel(&img, 50, 15)), (RED, GREEN));
    assert_eq!(take(&a_calls)[1], Call::Draw(20, 20));
    assert_eq!(take(&b_calls)[1], Call::Draw(40, 20));
    t.ui.redraw_view(second);
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&a_calls), []);
    assert_eq!(take(&b_calls).len(), 2);
    t.ui.remove(first);
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!((take(&a_calls), take(&b_calls)), (vec![Call::Cleanup], vec![]));
}

fn removing_it_cleans_up(gpu: &mut Headless) {
    let mut t = Harness::new(40.0, 40.0);
    let root = t.ui.root();
    let (p, calls) = probe();
    let view = t.ui.add(root, GlView::new(p));
    gpu.capture(&mut t.ui).unwrap();
    take(&calls);
    t.ui.remove(view);
    gpu.capture(&mut t.ui).unwrap();
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), [Call::Cleanup]);

    // One that was never drawn has nothing to clean up.
    let (p, calls) = probe();
    let unseen = t.ui.add(root, GlView::new(p).visible(false));
    gpu.capture(&mut t.ui).unwrap();
    t.ui.remove(unseen);
    gpu.capture(&mut t.ui).unwrap();
    assert_eq!(take(&calls), []);
}

fn the_end_of_the_renderer_cleans_up(mut gpu: Headless) {
    let mut t = Harness::new(40.0, 40.0);
    let root = t.ui.root();
    let (p, calls) = probe();
    t.ui.add(root, GlView::new(p));
    gpu.capture(&mut t.ui).unwrap();
    take(&calls);
    drop(gpu);
    assert_eq!(take(&calls), [Call::Cleanup]);
    drop(t);
    assert_eq!(take(&calls), []);
}

/// Counts how often it is measured.
struct Measured(Rc<Cell<usize>>);

impl Widget for Measured {
    fn min_size(&mut self, _: &mut Cx) -> Vec2 {
        self.0.set(self.0.get() + 1);
        Vec2::ZERO
    }
}

#[test]
fn a_new_frame_redraws_without_a_new_layout() {
    let mut t = Harness::new(100.0, 60.0);
    let root = t.ui.root();
    let count = Rc::new(Cell::new(0));
    let area = t.ui.add(root, Measured(count.clone()));
    let view = t.ui.add(area, GlView::new(probe().0));
    t.ui.paint();
    let before = count.get();
    assert!(!t.ui.needs_redraw());
    let remote = t.ui.remote();
    std::thread::spawn(move || remote.run(move |ui| ui.redraw_view(view))).join().unwrap();
    t.advance(Duration::from_millis(10));
    assert!(t.ui.needs_redraw());
    t.ui.paint();
    assert_eq!(count.get(), before);
}

#[test]
fn a_frame_for_a_hidden_or_removed_view_is_ignored() {
    let mut t = Harness::new(100.0, 60.0);
    let root = t.ui.root();
    let view = t.ui.add(root, GlView::new(probe().0));
    t.ui.hide(view);
    t.ui.paint();
    t.ui.redraw_view(view);
    assert!(!t.ui.needs_redraw());
    t.ui.remove(view);
    t.ui.paint();
    t.ui.redraw_view(view);
    assert!(!t.ui.needs_redraw());
}

#[test]
fn the_pointer_goes_through_it() {
    let mut t = Harness::new(100.0, 60.0);
    t.ui.insert_state(0);
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    let button = t.ui.add(area, Button::new("Behind").anchor(Anchor::FullRect, 0.0));
    t.ui.connect(button, Button::PRESSED, |ui, _| *ui.state_mut::<i32>() += 1);
    t.ui.add(area, GlView::new(probe().0).anchor(Anchor::FullRect, 0.0));
    t.click(button);
    assert_eq!(*t.ui.state::<i32>(), 1);
}

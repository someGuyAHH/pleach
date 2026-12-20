//! Exact rectangles for every container.

use pleach::{prelude::*, testing::Harness};

/// A node that only asks for room.
#[derive(Default)]
struct Block;

impl Widget for Block {}

fn block(w: f32, h: f32) -> Node<Block> {
    Block.min_size(vec2(w, h))
}

fn window(w: f32, h: f32) -> (Harness, NodeId) {
    let t = Harness::new(w, h);
    let root = t.ui.root();
    (t, root)
}

#[test]
fn row_gives_spare_room_to_expanding_children_by_ratio() {
    let (mut t, root) = window(400.0, 100.0);
    let row = t.ui.add(root, HBoxContainer::new().gap(10.0));
    let a = t.ui.add(row, block(40.0, 20.0));
    let b = t.ui.add(row, block(10.0, 20.0).h_expand(true));
    let c = t.ui.add(row, block(10.0, 20.0).h_expand(true).stretch_ratio(3.0).v(Align::Center));
    assert_eq!(t.rect(a), Rect::new(0.0, 0.0, 40.0, 100.0));
    assert_eq!(t.rect(b), Rect::new(50.0, 0.0, 85.0, 100.0));
    assert_eq!(t.rect(c), Rect::new(145.0, 40.0, 255.0, 20.0));
}

#[test]
fn column_alignment_moves_children_that_do_not_expand() {
    for (align, y) in [(Align::Start, 0.0), (Align::Center, 35.0), (Align::End, 70.0)] {
        let (mut t, root) = window(100.0, 100.0);
        let col = t.ui.add(root, VBoxContainer::new().gap(10.0).align(align));
        let a = t.ui.add(col, block(20.0, 10.0).h(Align::End));
        let b = t.ui.add(col, block(20.0, 10.0));
        assert_eq!(t.rect(a), Rect::new(80.0, y, 20.0, 10.0));
        assert_eq!(t.rect(b), Rect::new(0.0, y + 20.0, 100.0, 10.0));
    }
}

#[test]
fn hidden_children_leave_no_gap() {
    let (mut t, root) = window(100.0, 100.0);
    let col = t.ui.add(root, VBoxContainer::new().gap(10.0));
    let a = t.ui.add(col, block(10.0, 10.0));
    let b = t.ui.add(col, block(10.0, 10.0));
    assert_eq!(t.rect(b).y, 20.0);
    t.ui.hide(a);
    assert_eq!(t.rect(b).y, 0.0);
    assert!(!t.ui.is_shown(a));
    t.ui.show(a);
    assert_eq!(t.rect(b).y, 20.0);
}

#[test]
fn grid_lines_up_columns_and_rows() {
    let (mut t, root) = window(200.0, 100.0);
    let grid = t.ui.add(root, GridContainer::new(2).gap(5.0));
    let ids: Vec<_> = [(30.0, 10.0, false), (20.0, 12.0, true), (45.0, 8.0, false)]
        .map(|(w, h, e)| t.ui.add(grid, block(w, h).h_expand(e)))
        .into();
    assert_eq!(t.rect(ids[0]), Rect::new(0.0, 0.0, 45.0, 12.0));
    assert_eq!(t.rect(ids[1]), Rect::new(50.0, 0.0, 150.0, 12.0));
    assert_eq!(t.rect(ids[2]), Rect::new(0.0, 17.0, 45.0, 8.0));
}

#[test]
fn margin_panel_and_center_wrap_their_child() {
    let (mut t, root) = window(200.0, 100.0);
    let m = t.ui.add(root, MarginContainer::new(10.0));
    let p = t.ui.add(m, PanelContainer::new().padding(5.0));
    let c = t.ui.add(p, CenterContainer);
    let b = t.ui.add(c, block(50.0, 20.0));
    assert_eq!(t.rect(p), Rect::new(10.0, 10.0, 180.0, 80.0));
    assert_eq!(t.rect(c), Rect::new(15.0, 15.0, 170.0, 70.0));
    assert_eq!(t.rect(b), Rect::new(75.0, 40.0, 50.0, 20.0));
    assert_eq!(t.ui.min_size(), vec2(80.0, 50.0));
}

#[test]
fn anchored_children_stick_to_their_edges_on_resize() {
    let (mut t, root) = window(300.0, 200.0);
    let hud = t.ui.add(root, Control);
    let pause = t.ui.add(hud, block(40.0, 20.0).anchor(Anchor::TopRight, 8.0));
    let bar = t.ui.add(hud, block(40.0, 20.0).anchor(Anchor::BottomWide, 8.0));
    assert_eq!(t.rect(pause), Rect::new(252.0, 8.0, 40.0, 20.0));
    assert_eq!(t.rect(bar), Rect::new(8.0, 172.0, 284.0, 20.0));
    t.ui.resize(vec2(500.0, 400.0), 1.0);
    assert_eq!(t.rect(pause), Rect::new(452.0, 8.0, 40.0, 20.0));
    assert_eq!(t.rect(bar), Rect::new(8.0, 372.0, 484.0, 20.0));
}

#[test]
fn split_respects_both_minimums_and_can_be_dragged() {
    let (mut t, root) = window(300.0, 100.0);
    let s = t.ui.add(root, HSplitContainer::new(100.0));
    let a = t.ui.add(s, block(50.0, 10.0));
    let b = t.ui.add(s, block(80.0, 10.0));
    assert_eq!(t.rect(a), Rect::new(0.0, 0.0, 100.0, 100.0));
    assert_eq!(t.rect(b), Rect::new(110.0, 0.0, 190.0, 100.0));
    t.drag(vec2(105.0, 50.0), vec2(155.0, 50.0));
    assert_eq!(t.rect(a).w, 150.0);
    t.drag(vec2(155.0, 50.0), vec2(299.0, 50.0));
    assert_eq!((t.rect(a).w, t.rect(b).w), (210.0, 80.0));
    // The split remembers where it stopped, so dragging back responds at once.
    t.drag(vec2(215.0, 50.0), vec2(205.0, 50.0));
    assert_eq!(t.rect(a).w, 200.0);
    t.drag(vec2(205.0, 50.0), vec2(0.0, 50.0));
    assert_eq!(t.rect(a).w, 50.0);
}

#[test]
fn wrapping_label_pushes_the_next_child_down() {
    let (mut t, root) = window(600.0, 400.0);
    let col = t.ui.add(root, VBoxContainer::new().gap(0.0));
    let label =
        t.ui.add(col, Label::new("A long sentence that fits on one line in a wide window only.").autowrap(true));
    let below = t.ui.add(col, block(10.0, 10.0));
    let line = t.rect(label).h;
    assert_eq!(t.rect(below).y, line);
    t.ui.resize(vec2(150.0, 400.0), 1.0);
    assert!(t.rect(label).h >= line * 3.0);
    assert_eq!(t.rect(below).y, t.rect(label).h);
    t.ui.resize(vec2(600.0, 400.0), 1.0);
    assert_eq!(t.rect(label).h, line);
}

#[test]
fn tabs_show_one_child_and_need_room_for_only_that_one() {
    let (mut t, root) = window(400.0, 300.0);
    let tabs = t.ui.add(root, TabContainer::new());
    let a = t.ui.add(tabs, block(50.0, 40.0).name("A"));
    let b = t.ui.add(tabs, block(50.0, 90.0).name("B"));
    let head = t.ui.theme().control_height + t.ui.theme().gap;
    assert_eq!(t.rect(a), Rect::new(0.0, head, 400.0, 300.0 - head));
    assert!(!t.ui.is_shown(b));
    assert_eq!(t.ui.min_size().y, head + 40.0);
    t.ui[tabs].set_current(1);
    assert_eq!(t.ui.min_size().y, head + 90.0);
    assert!(t.ui.is_shown(b) && !t.ui.is_shown(a));
}

#[test]
fn scrolled_content_keeps_its_full_height() {
    let (mut t, root) = window(100.0, 100.0);
    let s = t.ui.add(root, ScrollContainer::new());
    let b = t.ui.add(s, block(20.0, 250.0));
    assert_eq!(t.rect(b), Rect::new(0.0, 0.0, 86.0, 250.0));
    t.scroll(s, 60.0);
    assert_eq!(t.rect(b).y, -60.0);
    t.scroll(s, 500.0);
    assert_eq!(t.rect(b).y, -150.0);
    t.ui[s].scroll_to(0.0);
    assert_eq!(t.rect(b).y, 0.0);
}

#[test]
fn rectangles_land_on_whole_pixels_at_any_scale() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (mut t, root) = window(333.0, 100.0);
        t.ui.resize(vec2(333.0, 100.0), scale);
        let row = t.ui.add(root, HBoxContainer::new().gap(3.0));
        let ids: Vec<_> = (0..7).map(|_| t.ui.add(row, block(1.0, 1.0).h_expand(true))).collect();
        for id in ids {
            let r = t.rect(id);
            for v in [r.x, r.right()] {
                assert!((v * scale - (v * scale).round()).abs() < 0.01, "{v} at {scale}");
            }
        }
    }
}

#[test]
fn a_label_with_an_ellipsis_gives_way() {
    let mut t = Harness::new(200.0, 100.0);
    let root = t.ui.root();
    let row = t.ui.add(root, HBoxContainer::new());
    let title = "A title that is much longer than the room there is for it";
    let label = t.ui.add(row, Label::new(title).ellipsis(true).h_expand(true));
    let button = t.ui.add(row, Button::new("Play"));
    assert!(t.rect(button).right() <= 200.0 && t.rect(label).w > 50.0);
    assert!(t.ui.min_size().x < 150.0);
    t.ui[label].set_text("Hi");
    let short = t.ui.min_size().x;
    t.ui[label].set_ellipsis(false);
    assert_eq!(t.ui.min_size().x, short, "short text needs only its own width");
    t.ui[label].set_text(title);
    assert!(t.ui.min_size().x > 200.0);
}

#[test]
fn buttons_make_room_for_an_icon() {
    const PLAY: Icon = Icon::path("M8 5v14l11-7z", 24.0);
    let mut t = Harness::new(300.0, 100.0);
    let root = t.ui.root();
    let row = t.ui.add(root, HBoxContainer::new().v(Align::Start));
    let (plain, both) = (t.ui.add(row, Button::new("Play")), t.ui.add(row, Button::new("Play").icon(PLAY)));
    let alone = t.ui.add(row, Button::new("").icon(PLAY));
    assert!(t.rect(both).w > t.rect(plain).w + 12.0);
    let r = t.rect(alone);
    assert_eq!((r.w, r.h), (t.rect(plain).h, t.rect(plain).h), "an icon alone makes a square");
    t.ui[alone].set_icon(None);
    t.ui[both].set_icon(None);
    assert_eq!(t.rect(both).w, t.rect(plain).w);
}

fn cards(width: f32, flow: FlowContainer) -> (Harness, Handle<FlowContainer>, Vec<NodeId>) {
    let mut t = Harness::new(width, 400.0);
    let root = t.ui.root();
    let col = t.ui.add(root, VBoxContainer::new());
    let flow = t.ui.add(col, flow.gap(10.0));
    let sizes = [(100.0, 50.0), (60.0, 80.0), (100.0, 50.0), (100.0, 20.0), (100.0, 50.0)];
    let cards = sizes.map(|s| t.ui.add(flow, ColorRect::new(Color::BLACK).min_size(s)).id()).to_vec();
    t.ui.layout();
    (t, flow, cards)
}

#[test]
fn a_flow_wraps_its_children_like_words() {
    let (mut t, flow, cards) = cards(300.0, FlowContainer::new());
    let at = |t: &Harness| cards.iter().map(|c| (t.ui.rect(*c).x, t.ui.rect(*c).y)).collect::<Vec<_>>();
    assert_eq!(at(&t), [(0.0, 0.0), (110.0, 0.0), (180.0, 0.0), (0.0, 90.0), (110.0, 90.0)]);
    assert_eq!(t.ui.rect(flow).h, 140.0);
    assert_eq!(t.ui.rect(cards[1]).w, 60.0, "children keep their own width");
    t.ui.resize(vec2(120.0, 400.0), 1.0);
    t.ui.layout();
    assert!(at(&t).iter().all(|p| p.0 == 0.0), "one in each row");
    assert_eq!(t.ui.rect(flow).h, 50.0 + 80.0 + 50.0 + 20.0 + 50.0 + 40.0);
    assert_eq!(t.ui.min_size().x, 100.0, "it can get as narrow as its widest child");
    t.ui.hide(cards[0]);
    t.ui.layout();
    assert_eq!(t.ui.rect(cards[1]).y, 0.0, "hidden children take no room");
}

#[test]
fn an_even_flow_fills_the_width_with_equal_cards() {
    let (mut t, flow, cards) = cards(350.0, FlowContainer::new().even(true));
    let widths = |t: &Harness| cards.iter().map(|c| t.ui.rect(*c).w).collect::<Vec<_>>();
    assert_eq!(widths(&t), [110.0; 5]);
    assert_eq!(t.ui.rect(cards[2]).right(), 350.0);
    assert_eq!(t.ui.rect(cards[3]).pos(), vec2(0.0, 90.0));
    t.ui.resize(vec2(210.0, 400.0), 1.0);
    t.ui.layout();
    assert_eq!(widths(&t), [100.0; 5]);
    // A row that is not full keeps the width of the others.
    t.ui.resize(vec2(2000.0, 400.0), 1.0);
    t.ui.layout();
    assert!(t.ui.rect(cards[4]).right() < 1000.0);
    t.ui.clear(flow);
    t.ui.layout();
    assert_eq!(t.ui.rect(flow).h, 0.0);
}

use super::*;
use image::RgbaImage;

fn editor() -> Editor {
    let frames = (0..30)
        .map(|_| FrameItem::new(RgbaImage::new(320, 180), 100))
        .collect();
    Editor::new(Project {
        path: "示例.gif".into(),
        bytes: 2000,
        edit: EditState::new(frames),
    })
}
fn draw(ctx: &Context, e: &mut Editor, events: Vec<Event>) {
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1190., 800.))),
            events,
            ..Default::default()
        },
        |ctx| {
            TopBottomPanel::top("工具栏")
                .exact_height(54.)
                .show(ctx, |_| {});
            e.show(ctx, true);
        },
    );
}
#[test]
fn timeline_shortcuts_history_and_playback() {
    let ctx = Context::default();
    style(&ctx);
    let mut e = editor();
    e.project.edit.trim = [2, 9];
    draw(&ctx, &mut e, vec![]);
    let mut press = |key, modifiers| {
        let input = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        draw(&ctx, &mut e, vec![input(true), input(false)]);
        (e.current, e.project.edit.frames.len(), e.playing)
    };
    assert_eq!(press(Key::ArrowRight, Modifiers::NONE).0, 2);
    assert_eq!(press(Key::ArrowLeft, Modifiers::NONE).0, 9);
    assert_eq!(press(Key::Delete, Modifiers::NONE).1, 29);
    assert_eq!(press(Key::Z, Modifiers::CTRL).1, 30);
    assert_eq!(press(Key::Y, Modifiers::CTRL).1, 29);
    assert!(press(Key::Space, Modifiers::NONE).2);
    assert!(!press(Key::Space, Modifiers::NONE).2);
    e.project.edit.repeat = LoopMode::Count(2);
    e.select(2);
    e.toggle();
    e.next = Instant::now() - Duration::from_millis(1350);
    e.tick(&ctx);
    assert_eq!(e.current, 8);
    assert!(!e.playing);
}
#[test]
fn crop_drag_is_one_undo_step() {
    let ctx = Context::default();
    style(&ctx);
    let mut e = editor();
    e.overlay = true;
    e.project.edit.aspect = AspectPreset::Square;
    let original = CropRect::center([320, 180], AspectPreset::Square);
    e.project.edit.set_crop(original);
    draw(&ctx, &mut e, vec![]);
    let start = pos2(422., 330.);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(
        &ctx,
        &mut e,
        vec![Event::PointerMoved(start), button(start, true)],
    );
    for dx in [22., 42., 61.] {
        draw(
            &ctx,
            &mut e,
            vec![Event::PointerMoved(start + vec2(dx, 0.))],
        );
    }
    draw(&ctx, &mut e, vec![button(start + vec2(61., 0.), false)]);
    assert!(e.project.edit.crop.x > original.x);
    e.undo(false);
    assert_eq!(e.project.edit.crop, original);
    assert!(!e.history.can_undo());
}

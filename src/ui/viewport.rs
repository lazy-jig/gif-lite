use super::*;

pub(super) fn art(p: &Painter, c: Pos2) {
    let back = Rect::from_center_size(c - vec2(24., 9.), vec2(139., 99.));
    let mid = back.translate(vec2(13., 8.));
    for (r, fill, line) in [
        (back, FIELD, LINE),
        (
            mid,
            Color32::from_rgb(33, 68, 69),
            Color32::from_rgb(59, 125, 116),
        ),
    ] {
        p.rect_filled(r, 10, fill);
        p.rect_stroke(r, 10, Stroke::new(1.5_f32, line), StrokeKind::Inside);
    }
    let front = mid.translate(vec2(14., 9.));
    p.rect_filled(front, 10, MINT);
    let q = front.center();
    let landscape = Rect::from_center_size(q, vec2(121., 81.));
    p.rect_filled(landscape, 5, Color32::from_rgb(24, 63, 67));
    p.circle_filled(q + vec2(27., -17.), 10., Color32::from_rgb(255, 193, 125));
    for (points, color) in [
        (
            [(-58., 35.), (-20., -21.), (23., 35.)],
            Color32::from_rgb(51, 120, 113),
        ),
        (
            [(-19., 35.), (18., -7.), (58., 35.)],
            Color32::from_rgb(59, 157, 136),
        ),
    ] {
        p.add(Shape::convex_polygon(
            points.map(|(x, y)| q + vec2(x, y)).to_vec(),
            color,
            Stroke::NONE,
        ));
    }
    let play = front.right_bottom() - vec2(5., 7.);
    p.circle_filled(play, 27., PANEL);
    p.circle_filled(play, 23., MINT);
    triangle(p, play, 10., INK);
    for (x, y, r) in [
        (-126., 5., 4.),
        (104., -29., 5.),
        (-102., 52., 3.),
        (132., 15., 2.5),
    ] {
        let center = c + vec2(x, y);
        for d in [Vec2::X, Vec2::Y] {
            p.line_segment([center - r * d, center + r * d], Stroke::new(1.6_f32, MINT));
        }
    }
}
pub(super) fn upload(ctx: &Context, img: &image::RgbaImage) -> TextureHandle {
    ctx.load_texture(
        "画面",
        ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        ),
        TextureOptions::LINEAR,
    )
}
pub(super) fn paint_texture(p: &Painter, t: &TextureHandle, r: Rect) {
    p.image(
        t.id(),
        r,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}
#[derive(Default)]
pub(super) struct Viewport {
    zoom: Option<f32>,
    pan: Vec2,
    checker: Option<TextureHandle>,
    texture: Option<(Arc<image::RgbaImage>, TextureHandle)>,
    drag: Option<Drag>,
}
struct Drag {
    start: Pos2,
    rect: CropRect,
    handle: Option<[i8; 2]>,
    pan: Vec2,
}

impl Editor {
    pub(super) fn preview(&mut self, ctx: &Context) {
        let s = &mut self.project.edit;
        let view = &mut self.view;
        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ctx, |ui| {
                surface(12, 7).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().button_padding.x = 7.;
                        ui.label("预览");
                        ui.separator();
                        for (option, name) in [
                            (None, "适应窗口"),
                            (Some(0.5), "50%"),
                            (Some(1.), "100%"),
                            (Some(2.), "200%"),
                        ] {
                            if ui.selectable_label(view.zoom == option, name).clicked() {
                                view.zoom = option;
                                view.pan = Vec2::ZERO;
                            }
                        }
                        if let Some(v) = view.zoom
                            && ![0.5, 1., 2.].contains(&v)
                        {
                            muted(ui, format!("{:.0}%", v * 100.));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            muted(ui, "滚轮缩放");
                            if ui.available_width() > 95. {
                                muted(ui, bytes(self.project.bytes));
                            }
                        });
                    })
                });
                let (bounds, response) = ui.allocate_exact_size(
                    ui.available_size() - vec2(0., 32.),
                    Sense::click_and_drag(),
                );
                let painter = ui.painter().with_clip_rect(bounds);
                let [w, h] = s.size();
                let size = vec2(w as f32, h as f32);
                let fit = ((bounds.width() - 50.) / size.x)
                    .min((bounds.height() - 50.) / size.y)
                    .max(0.001);
                let mut scale = view.zoom.unwrap_or(fit);
                if response.hovered() {
                    let delta = ui.input(|i| i.raw_scroll_delta.y);
                    if delta != 0. {
                        let next =
                            (scale * (delta * 0.0035).exp()).clamp(fit.min(0.05), fit.max(16.));
                        let anchor =
                            response.hover_pos().unwrap_or(bounds.center()) - bounds.center();
                        view.pan = anchor - (anchor - view.pan) * (next / scale);
                        view.zoom = Some(next);
                        scale = next;
                    }
                }
                let limit = ((size * scale - bounds.size()) * 0.5 + vec2(24., 24.)).max(Vec2::ZERO);
                view.pan = view.pan.clamp(-limit, limit);
                let canvas = Rect::from_center_size(bounds.center() + view.pan, size * scale);
                let to_screen = |r: CropRect| {
                    Rect::from_min_size(
                        canvas.min + vec2(r.x as f32, r.y as f32) * scale,
                        vec2(r.w as f32, r.h as f32) * scale,
                    )
                };
                let crop = to_screen(s.crop);
                let hit = |pt: Pos2| {
                    if !self.overlay {
                        return None;
                    }
                    handles(crop)
                        .into_iter()
                        .filter(|(p, _)| p.distance(pt) < 10.)
                        .min_by(|(a, _), (b, _)| a.distance(pt).total_cmp(&b.distance(pt)))
                        .map(|(_, h)| h)
                        .or_else(|| crop.contains(pt).then_some([0, 0]))
                };
                if let Some(pt) = response.hover_pos() {
                    let cursor = match hit(pt) {
                        Some([0, 0]) => CursorIcon::Move,
                        Some([0, _]) => CursorIcon::ResizeVertical,
                        Some([_, 0]) => CursorIcon::ResizeHorizontal,
                        Some([x, y]) if x == y => CursorIcon::ResizeNwSe,
                        Some(_) => CursorIcon::ResizeNeSw,
                        None if limit != Vec2::ZERO => CursorIcon::Grab,
                        _ => CursorIcon::Default,
                    };
                    ctx.set_cursor_icon(cursor);
                }
                if response.drag_started()
                    && let Some(start) = ui.input(|i| i.pointer.press_origin())
                {
                    let handle = if response.dragged_by(PointerButton::Middle)
                        || response.dragged_by(PointerButton::Secondary)
                    {
                        None
                    } else {
                        hit(start)
                    };
                    view.drag = Some(Drag {
                        start,
                        rect: s.crop,
                        handle,
                        pan: view.pan,
                    });
                }
                if let (Some(d), Some(pos)) = (&view.drag, response.interact_pointer_pos()) {
                    let delta = pos - d.start;
                    if let Some(h) = d.handle {
                        s.set_crop(d.rect.drag(
                            h,
                            [delta.x / scale, delta.y / scale],
                            s.size(),
                            s.aspect,
                        ));
                    } else {
                        view.pan = (d.pan + delta).clamp(-limit, limit);
                    }
                }
                if !response.dragged() {
                    view.drag = None;
                }
                let checker = view.checker.get_or_insert_with(|| {
                    let a = Color32::from_gray(72);
                    let b = Color32::from_gray(58);
                    let img = ColorImage {
                        size: [2, 2],
                        pixels: vec![a, b, b, a],
                    };
                    ctx.load_texture(
                        "透明网格",
                        img,
                        TextureOptions {
                            wrap_mode: TextureWrapMode::Repeat,
                            ..TextureOptions::NEAREST
                        },
                    )
                });
                painter.image(
                    checker.id(),
                    canvas,
                    Rect::from_min_size(Pos2::ZERO, canvas.size() / 24.),
                    Color32::WHITE,
                );
                let img = &s.frames[self.current].image;
                if view
                    .texture
                    .as_ref()
                    .is_none_or(|(old, _)| !Arc::ptr_eq(img, old))
                {
                    let max = ctx.input(|i| i.max_texture_side) as u32;
                    let texture = if w.max(h) > max {
                        let f = max as f32 / w.max(h) as f32;
                        upload(
                            ctx,
                            &image::imageops::thumbnail(
                                &**img,
                                ((w as f32 * f) as u32).max(1),
                                ((h as f32 * f) as u32).max(1),
                            ),
                        )
                    } else {
                        upload(ctx, img)
                    };
                    view.texture = Some((img.clone(), texture));
                }
                paint_texture(&painter, &view.texture.as_ref().unwrap().1, canvas);
                if self.overlay {
                    overlay(&painter, canvas, to_screen(s.crop));
                }
                ui.horizontal_centered(|ui| {
                    ui.add_space(10.);
                    muted(
                        ui,
                        format!(
                            "原尺寸 {}   →   裁切后 {}   →",
                            dims(s.size()),
                            dims(s.crop.size())
                        ),
                    );
                    ui.colored_label(MINT, format!("导出尺寸 {}", dims(s.output)));
                });
            });
    }
}
fn handles(r: Rect) -> [(Pos2, [i8; 2]); 8] {
    [
        (r.left_top(), [-1, -1]),
        (r.center_top(), [0, -1]),
        (r.right_top(), [1, -1]),
        (r.right_center(), [1, 0]),
        (r.right_bottom(), [1, 1]),
        (r.center_bottom(), [0, 1]),
        (r.left_bottom(), [-1, 1]),
        (r.left_center(), [-1, 0]),
    ]
}
fn overlay(p: &Painter, outer: Rect, r: Rect) {
    for rect in [
        Rect::from_min_max(outer.min, pos2(outer.right(), r.top())),
        Rect::from_min_max(pos2(outer.left(), r.bottom()), outer.max),
        Rect::from_min_max(pos2(outer.left(), r.top()), r.left_bottom()),
        Rect::from_min_max(r.right_top(), pos2(outer.right(), r.bottom())),
    ] {
        p.rect_filled(rect, 0, Color32::from_black_alpha(158));
    }
    for t in [1. / 3., 2. / 3.] {
        let guide = Stroke::new(1_f32, Color32::from_white_alpha(150));
        p.vline(r.left() + t * r.width(), r.y_range(), guide);
        p.hline(r.x_range(), r.top() + t * r.height(), guide);
    }
    p.rect_stroke(r, 0, Stroke::new(1.5_f32, MINT), StrokeKind::Middle);
    for (pos, _) in handles(r) {
        p.rect(
            Rect::from_center_size(pos, Vec2::splat(10.)),
            2,
            Color32::WHITE,
            Stroke::new(1_f32, INK),
            StrokeKind::Inside,
        );
    }
}

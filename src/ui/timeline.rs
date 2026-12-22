use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Strip {
    thumbs: HashMap<usize, (Arc<image::RgbaImage>, TextureHandle)>,
    edge: Option<usize>,
}
impl Editor {
    pub(super) fn timeline(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("时间轴")
            .resizable(false)
            .frame(surface(16, 10))
            .show(ctx, |ui| {
                ui.spacing_mut().button_padding = vec2(8., 4.);
                ui.horizontal(|ui| {
                    if ui.button("上一帧").on_hover_text("左方向键").clicked() {
                        self.step(false);
                    }
                    if ui
                        .add(
                            primary(if self.playing { "暂停" } else { "播放" })
                                .min_size(vec2(70., 30.)),
                        )
                        .on_hover_text("空格键")
                        .clicked()
                    {
                        self.toggle();
                    }
                    if ui.button("下一帧").on_hover_text("右方向键").clicked() {
                        self.step(true);
                    }
                    let s = &self.project.edit;
                    let ms: u64 = s.range().map(|i| s.ms(i) as u64).sum();
                    ui.label(format!("第 {} / {} 帧", self.current + 1, s.frames.len()));
                    muted(ui, format!("区间 {:.2} 秒", ms as f64 / 1000.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.project.edit.frames.len() > 1,
                                Button::new("删除当前帧"),
                            )
                            .on_hover_text("Delete")
                            .clicked()
                        {
                            self.delete();
                        }
                        if ui.button("倒放").clicked() {
                            self.project.edit.reverse();
                            self.select(self.project.edit.frames.len() - 1 - self.current);
                        }
                        if ui
                            .button("抽帧")
                            .on_hover_text("将跳过帧的时长合入保留帧，并按原速播放")
                            .clicked()
                        {
                            self.project.edit.decimate(self.decimation);
                            self.select(self.project.edit.trim[0]);
                        }
                        ui.label("帧留 1 帧");
                        ui.add(DragValue::new(&mut self.decimation).range(2..=1000));
                        ui.label("每");
                    });
                });
                self.filmstrip(ui);
                ui.horizontal(|ui| {
                    let s = &mut self.project.edit;
                    let len = s.frames.len();
                    if ui.button("设为起点").clicked() {
                        s.set_start(self.current);
                    }
                    let mut start = s.trim[0] + 1;
                    if ui
                        .add(DragValue::new(&mut start).range(1..=len).prefix("#"))
                        .changed()
                    {
                        s.set_start(start - 1);
                    }
                    let width = (ui.available_width() - 396.).max(130.);
                    self.strip.slider(ui, s, width);
                    let mut end = s.trim[1] + 1;
                    if ui
                        .add(DragValue::new(&mut end).range(1..=len).prefix("#"))
                        .changed()
                    {
                        s.set_end(end - 1);
                    }
                    if ui.button("设为终点").clicked() {
                        s.set_end(self.current);
                    }
                    ui.separator();
                    if ui.button("重置区间").clicked() {
                        s.reset_trim();
                    }
                    if ui
                        .button("应用区间裁切")
                        .on_hover_text("删除区间外的帧，可撤销")
                        .clicked()
                    {
                        let index = self.current.saturating_sub(s.trim[0]);
                        s.apply_trim();
                        self.select(index);
                    }
                });
            });
    }
    fn filmstrip(&mut self, ui: &mut Ui) {
        const STEP: f32 = 106.;
        let s = &self.project.edit;
        let length = s.frames.len();
        let visible = ui.available_width();
        let mut area = ScrollArea::horizontal()
            .id_salt("缩略图")
            .auto_shrink([false, false])
            .max_height(99.);
        if std::mem::take(&mut self.follow) {
            let target = (self.current as f32 + 0.5) * STEP;
            let offset = area_offset(ui);
            if target - STEP / 2. < offset || target + STEP / 2. > offset + visible {
                area = area.horizontal_scroll_offset((target - visible * 0.5).max(0.));
            }
        }
        let mut picked = None;
        let result = area.show_viewport(ui, |ui, v| {
            let (track, _) =
                ui.allocate_exact_size(vec2(STEP * length as f32, 99.), Sense::hover());
            let first = (v.min.x / STEP).floor() as usize;
            let last = ((v.max.x / STEP).ceil() as usize).min(length);
            self.strip.thumbs.retain(|i, _| (first..last).contains(i));
            for i in first..last {
                let rect = Rect::from_min_size(
                    track.min + vec2(STEP * i as f32, 1.),
                    vec2(STEP - 6., 89.),
                );
                let response = ui.interact(rect, ui.id().with(i), Sense::click());
                if response.clicked() {
                    picked = Some(i);
                }
                let img = &s.frames[i].image;
                let thumbs = &mut self.strip.thumbs;
                if thumbs
                    .get(&i)
                    .is_some_and(|(old, _)| !Arc::ptr_eq(img, old))
                {
                    thumbs.remove(&i);
                }
                let (_, texture) = thumbs.entry(i).or_insert_with(|| {
                    let scale = (90. / img.width() as f32).min(56. / img.height() as f32);
                    let small = image::imageops::thumbnail(
                        &**img,
                        ((img.width() as f32 * scale) as u32).max(1),
                        ((img.height() as f32 * scale) as u32).max(1),
                    );
                    (img.clone(), viewport::upload(ui.ctx(), &small))
                });
                let painter = ui.painter();
                painter.rect_filled(
                    rect,
                    6,
                    if i == self.current {
                        Color32::from_rgb(32, 69, 65)
                    } else if response.hovered() {
                        LINE
                    } else {
                        FIELD
                    },
                );
                let frame =
                    Rect::from_center_size(rect.center_top() + vec2(0., 33.), texture.size_vec2());
                painter.rect_filled(frame, 2, BG);
                viewport::paint_texture(painter, texture, frame);
                painter.text(
                    rect.left_bottom() + vec2(6., -14.),
                    Align2::LEFT_CENTER,
                    format!("#{}", i + 1),
                    FontId::proportional(12.),
                    TEXT,
                );
                painter.text(
                    rect.right_bottom() - vec2(6., 14.),
                    Align2::RIGHT_CENTER,
                    format!("{} ms", s.ms(i)),
                    FontId::proportional(12.),
                    MUTED,
                );
                if !s.range().contains(&i) {
                    painter.rect_filled(rect, 6, Color32::from_black_alpha(145));
                }
                if i == self.current {
                    painter.rect_stroke(rect, 6, Stroke::new(2_f32, MINT), StrokeKind::Inside);
                }
            }
        });
        ui.data_mut(|d| d.insert_temp("胶片偏移".into(), result.state.offset.x));
        if let Some(i) = picked {
            self.select(i);
        }
    }
}
fn area_offset(ui: &Ui) -> f32 {
    ui.data(|d| d.get_temp("胶片偏移".into()).unwrap_or(0.))
}
impl Strip {
    fn slider(&mut self, ui: &mut Ui, s: &mut EditState, width: f32) {
        let (r, response) = ui.allocate_exact_size(vec2(width, 26.), Sense::click_and_drag());
        let track = r.shrink2(vec2(8., 11.));
        let last = s.frames.len() - 1;
        let pos = |i: usize| track.left() + track.width() * i as f32 / last.max(1) as f32;
        if response.is_pointer_button_down_on()
            && let Some(pt) = response.interact_pointer_pos()
        {
            let v = ((pt.x - track.left()) / track.width()).clamp(0., 1.) * last as f32;
            let [a, b] = s.trim;
            let edge = *self.edge.get_or_insert_with(|| {
                if v < (a + b) as f32 / 2. || (a == b && b == last) {
                    0
                } else {
                    1
                }
            });
            if edge == 0 {
                s.set_start((v.round() as usize).min(b));
            } else {
                s.set_end((v.round() as usize).max(a));
            }
        } else {
            self.edge = None;
        }
        let p = ui.painter();
        let [x, y] = s.trim.map(pos);
        p.rect_filled(track, 2, LINE);
        p.rect_filled(Rect::from_x_y_ranges(x..=y, track.y_range()), 2, MINT);
        for cx in [x, y] {
            p.circle_filled(pos2(cx, r.center().y), 6., MINT);
        }
    }
}

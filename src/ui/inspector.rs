use super::*;

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(16.).strong());
}
fn section(ui: &mut Ui) {
    ui.add_space(2.);
    ui.separator();
    ui.add_space(2.);
}
fn compact(ui: &mut Ui) {
    ui.spacing_mut().button_padding = vec2(7., 4.);
    ui.spacing_mut().item_spacing.x = 5.;
}

impl Editor {
    pub(super) fn inspector(&mut self, ctx: &Context) {
        SidePanel::right("调整")
            .exact_width(346.)
            .resizable(false)
            .frame(surface(16, 12))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(310.);
                        ui.spacing_mut().item_spacing.y = 5.;
                        self.timing(ui);
                        section(ui);
                        self.cropping(ui);
                        section(ui);
                        self.resizing(ui);
                        ui.add_space(10.);
                    });
            });
    }
    fn timing(&mut self, ui: &mut Ui) {
        let s = &mut self.project.edit;
        heading(ui, "播放速度");
        ui.horizontal(|ui| {
            compact(ui);
            for (name, mode, selected) in [
                (
                    "按倍速",
                    SpeedMode::Multiplier(1.),
                    matches!(s.speed, SpeedMode::Multiplier(_)),
                ),
                (
                    "统一帧率",
                    SpeedMode::Fps(15.),
                    matches!(s.speed, SpeedMode::Fps(_)),
                ),
                (
                    "统一时长",
                    SpeedMode::Uniform(100),
                    matches!(s.speed, SpeedMode::Uniform(_)),
                ),
            ] {
                if ui.selectable_label(selected, name).clicked() && !selected {
                    s.speed = mode;
                }
            }
        });
        ui.spacing_mut().slider_width = 205.;
        match &mut s.speed {
            SpeedMode::Multiplier(rate) => {
                ui.add(
                    Slider::new(rate, 0.25..=4.)
                        .step_by(0.01)
                        .fixed_decimals(2)
                        .suffix(" 倍"),
                );
                ui.horizontal(|ui| {
                    compact(ui);
                    for (v, label) in [
                        (0.5, "0.5×"),
                        (0.75, "0.75×"),
                        (1., "1.0×"),
                        (1.5, "1.5×"),
                        (2., "2.0×"),
                    ] {
                        if ui.selectable_label(*rate == v, label).clicked() {
                            *rate = v;
                        }
                    }
                });
            }
            SpeedMode::Fps(fps) => {
                ui.add(Slider::new(fps, 1.0..=50.).step_by(0.1).suffix(" 帧/秒"));
            }
            SpeedMode::Uniform(ms) => {
                ui.add(Slider::new(ms, 20..=2000).suffix(" ms"));
            }
        }
        let i = self.current;
        ui.horizontal(|ui| {
            ui.label(format!("第 {} 帧", i + 1));
            let mut ms = s.ms(i);
            if ui
                .add(DragValue::new(&mut ms).range(10..=u32::MAX).suffix(" ms"))
                .on_hover_text("单独设置此帧，优先于全局速度")
                .changed()
            {
                s.frames[i].override_ms = Some(ms);
                self.playing = false;
            }
            if s.frames[i].override_ms.is_some() {
                if ui.button("跟随全局").clicked() {
                    s.frames[i].override_ms = None;
                }
            } else {
                muted(ui, "跟随全局");
            }
        });
        ui.horizontal(|ui| {
            compact(ui);
            ui.selectable_value(&mut s.repeat, LoopMode::Infinite, "无限循环");
            ui.selectable_value(&mut s.repeat, LoopMode::Once, "播放一次");
            if ui
                .selectable_label(matches!(s.repeat, LoopMode::Count(_)), "自定义次数")
                .clicked()
                && !matches!(s.repeat, LoopMode::Count(_))
            {
                s.repeat = LoopMode::Count(3);
            }
        });
        if let LoopMode::Count(n) = &mut s.repeat {
            ui.horizontal(|ui| {
                ui.label("播放次数");
                ui.add(DragValue::new(n).range(2..=65536).suffix(" 次"));
            });
        }
    }
    fn cropping(&mut self, ui: &mut Ui) {
        let s = &mut self.project.edit;
        let size = s.size();
        ui.horizontal(|ui| {
            heading(ui, "画面裁剪");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.checkbox(&mut self.overlay, "显示裁剪框");
            });
        });
        ui.horizontal(|ui| {
            compact(ui);
            ui.spacing_mut().button_padding.x = 5.;
            for (preset, name) in AspectPreset::ALL {
                let r = CropRect::center(size, preset);
                let feasible = preset == AspectPreset::Free || (r.w >= 8 && r.h >= 8);
                if ui
                    .add_enabled(feasible, SelectableLabel::new(s.aspect == preset, name))
                    .on_disabled_hover_text("画布太小，无法满足最小裁剪尺寸")
                    .clicked()
                {
                    s.aspect = preset;
                    if preset != AspectPreset::Free {
                        s.set_crop(r);
                    }
                    self.overlay = true;
                }
            }
        });
        let mut r = s.crop;
        Grid::new("裁剪参数")
            .num_columns(4)
            .spacing([12., 6.])
            .min_col_width(20.)
            .show(ui, |ui| {
                for (label, value, max) in [
                    ("X", &mut r.x, size[0] - r.w),
                    ("Y", &mut r.y, size[1] - r.h),
                ] {
                    ui.label(label);
                    ui.add_sized([102., 27.], DragValue::new(value).range(0..=max));
                }
                ui.end_row();
                for (label, axis) in [("宽", 0), ("高", 1)] {
                    let mut v = r.size()[axis];
                    ui.label(label);
                    if ui
                        .add_sized(
                            [102., 27.],
                            DragValue::new(&mut v).range(8.min(size[axis])..=size[axis]),
                        )
                        .changed()
                    {
                        let mut delta = [0.; 2];
                        delta[axis] = v as f32 - r.size()[axis] as f32;
                        let handle = if s.aspect == AspectPreset::Free {
                            if axis == 0 { [1, 0] } else { [0, 1] }
                        } else {
                            [1, 1]
                        };
                        if let Some(ratio) = s.aspect.ratio() {
                            if axis == 0 {
                                delta[1] = v as f32 / ratio - r.h as f32;
                            } else {
                                delta[0] = v as f32 * ratio - r.w as f32;
                            }
                        }
                        r = r.drag(handle, delta, size, s.aspect);
                    }
                }
                ui.end_row();
            });
        if r != s.crop {
            self.overlay = true;
            s.set_crop(r);
        }
        if ui.button("重置裁剪").clicked() {
            s.aspect = AspectPreset::Free;
            s.set_crop(CropRect::center(size, s.aspect));
        }
    }
    fn resizing(&mut self, ui: &mut Ui) {
        let s = &mut self.project.edit;
        ui.horizontal(|ui| {
            heading(ui, "导出尺寸");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.checkbox(&mut s.lock, "锁定长宽比").changed() && s.lock {
                    s.resize(0, s.output[0]);
                }
            });
        });
        ui.horizontal(|ui| {
            for (i, label) in ["宽", "高"].into_iter().enumerate() {
                ui.label(label);
                let mut v = s.output[i];
                if ui
                    .add_sized(
                        [110., 28.],
                        DragValue::new(&mut v).range(1..=65535).suffix(" px"),
                    )
                    .changed()
                {
                    s.resize(i, v);
                }
            }
        });
        ui.horizontal(|ui| {
            compact(ui);
            for pct in [100, 75, 50, 25] {
                if ui.button(format!("{pct}%")).clicked() {
                    s.set_scale(pct as f64 / 100.);
                }
            }
        });
        ui.horizontal(|ui| {
            muted(ui, "预设宽度");
            for w in [480, 720] {
                if ui.button(format!("{w} px")).clicked() {
                    s.resize(0, w);
                }
            }
        });
    }
}

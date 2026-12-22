mod inspector;
mod modals;
mod timeline;
mod viewport;

use crate::{
    codec::{
        Progress,
        gif_io::{self, Quality},
        image_io,
        video_io::{self, VideoOptions},
    },
    model::*,
};
use egui::*;
use modals::{Dialog, Outcome};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
    thread::JoinHandle,
    time::{Duration, Instant},
};

const BG: Color32 = Color32::from_rgb(17, 20, 26);
const PANEL: Color32 = Color32::from_rgb(26, 30, 38);
const FIELD: Color32 = Color32::from_rgb(41, 47, 58);
const LINE: Color32 = Color32::from_rgb(55, 62, 74);
const TEXT: Color32 = Color32::from_rgb(237, 242, 248);
const MUTED: Color32 = Color32::from_rgb(158, 171, 189);
const MINT: Color32 = Color32::from_rgb(100, 229, 191);
const INK: Color32 = Color32::from_rgb(13, 37, 34);

pub fn icon() -> IconData {
    let mut rgba = Vec::new();
    for y in 0_i32..64 {
        for x in 0_i32..64 {
            let color = if (18..54).contains(&x) && (16..48).contains(&y) {
                if x >= 31 && (y - 32).abs() * 3 <= 2 * (47 - x) {
                    INK
                } else {
                    MINT
                }
            } else if (9..14).contains(&x) && (21..43).contains(&y) {
                MINT
            } else {
                PANEL
            };
            rgba.extend(color.to_array());
        }
    }
    IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
pub fn style(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    ctx.style_mut(|s| {
        s.explanation_tooltips = false;
        s.spacing.item_spacing = vec2(7., 7.);
        s.spacing.button_padding = vec2(10., 5.);
        s.spacing.interact_size = vec2(46., 28.);
        s.spacing.slider_width = 165.;
        for t in [TextStyle::Body, TextStyle::Button, TextStyle::Monospace] {
            s.text_styles.get_mut(&t).unwrap().size = 14.;
        }
        let v = &mut s.visuals;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.extreme_bg_color = BG;
        v.selection.bg_fill = Color32::from_rgb(39, 85, 78);
        v.selection.stroke = Stroke::new(1_f32, MINT);
        v.hyperlink_color = MINT;
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
        for (w, color) in [
            (&mut v.widgets.inactive, FIELD),
            (&mut v.widgets.hovered, LINE),
            (&mut v.widgets.active, Color32::from_rgb(55, 92, 88)),
            (&mut v.widgets.open, FIELD),
        ] {
            w.fg_stroke.color = TEXT;
            w.bg_fill = color;
            w.weak_bg_fill = color;
            w.corner_radius = 5.into();
            w.bg_stroke = Stroke::NONE;
        }
    });
}
fn primary(label: &str) -> Button<'static> {
    Button::new(RichText::new(label.to_owned()).color(INK).strong())
        .fill(MINT)
        .min_size(vec2(96., 32.))
}
fn muted(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).color(MUTED));
}
fn dims([w, h]: [u32; 2]) -> String {
    format!("{w} × {h}")
}
fn bytes(n: u64) -> String {
    if n >= 1048576 {
        format!("{:.2} MB", n as f64 / 1048576.)
    } else if n >= 1024 {
        format!("{:.1} KB", n as f64 / 1024.)
    } else {
        format!("{n} 字节")
    }
}
fn filename(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn surface(x: i8, y: i8) -> Frame {
    Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::symmetric(x, y))
}
fn triangle(p: &Painter, c: Pos2, r: f32, color: Color32) {
    p.add(Shape::convex_polygon(
        vec![
            c + vec2(-0.65, -1.) * r,
            c + vec2(1., 0.) * r,
            c + vec2(-0.65, 1.) * r,
        ],
        color,
        Stroke::NONE,
    ));
}
fn brand(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(30., 30.), Sense::hover());
    let c = rect.center();
    let p = ui.painter();
    p.rect_filled(
        Rect::from_center_size(c + vec2(2., 0.), vec2(22., 20.)),
        4,
        MINT,
    );
    p.rect_filled(
        Rect::from_center_size(c - vec2(13., 0.), vec2(3., 14.)),
        2,
        MINT,
    );
    triangle(p, c + vec2(2., 0.), 5.5, INK);
    ui.label(RichText::new("gif-lite").size(21.).strong());
    ui.add_space(10.);
}
#[derive(Clone, Copy)]
enum Action {
    Gif,
    Images,
    Video,
    Export,
    Undo,
    Redo,
}

struct Editor {
    project: Project,
    history: History,
    current: usize,
    playing: bool,
    next: Instant,
    cycles: u32,
    follow: bool,
    decimation: usize,
    overlay: bool,
    view: viewport::Viewport,
    strip: timeline::Strip,
    grouping: bool,
}
impl Editor {
    fn new(project: Project) -> Self {
        Self {
            project,
            current: 0,
            history: History::default(),
            playing: false,
            next: Instant::now(),
            cycles: 0,
            follow: true,
            decimation: 2,
            overlay: false,
            view: Default::default(),
            strip: Default::default(),
            grouping: false,
        }
    }
    fn select(&mut self, i: usize) {
        self.current = i.min(self.project.edit.frames.len() - 1);
        self.playing = false;
        self.follow = true;
    }
    fn step(&mut self, right: bool) {
        let [a, b] = self.project.edit.trim;
        let i = self.current;
        self.select(if right {
            if i < a || i >= b { a } else { i + 1 }
        } else if i <= a || i > b {
            b
        } else {
            i - 1
        });
    }
    fn toggle(&mut self) {
        self.playing = !self.playing;
        if self.playing {
            let s = &self.project.edit;
            if !s.range().contains(&self.current)
                || (self.current == s.trim[1] && s.repeat != LoopMode::Infinite)
            {
                self.current = s.trim[0];
            }
            self.cycles = 0;
            self.follow = true;
            self.next = Instant::now() + Duration::from_millis(s.ms(self.current).into());
        }
    }
    fn tick(&mut self, ctx: &Context) {
        if !self.playing {
            return;
        }
        let s = &self.project.edit;
        let now = Instant::now();
        if !s.range().contains(&self.current) {
            self.current = s.trim[0];
            self.follow = true;
        }
        while self.next <= now {
            if self.current == s.trim[1] {
                self.cycles += 1;
                if s.repeat == LoopMode::Once
                    || matches!(s.repeat,LoopMode::Count(n) if self.cycles>=n)
                {
                    self.playing = false;
                    return;
                }
                self.current = s.trim[0];
            } else {
                self.current += 1;
            }
            self.follow = true;
            self.next += Duration::from_millis(s.ms(self.current).into());
        }
        ctx.request_repaint_after(self.next.saturating_duration_since(now));
    }
    fn undo(&mut self, redo: bool) {
        if redo {
            self.history.redo(&mut self.project.edit)
        } else {
            self.history.undo(&mut self.project.edit)
        }
        self.select(self.current);
    }
    fn delete(&mut self) {
        self.project.edit.delete(self.current);
        self.select(self.current);
    }
    fn show(&mut self, ctx: &Context, enabled: bool) {
        let keyboard = enabled && !ctx.wants_keyboard_input();
        if keyboard {
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Z)) {
                self.undo(false);
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Y)) {
                self.undo(true);
            }
        }
        let before = (enabled
            && ctx.input(|i| {
                !i.events.is_empty()
                    || i.pointer.any_down()
                    || i.focused && !i.raw.dropped_files.is_empty()
            }))
        .then(|| self.project.edit.clone());
        if keyboard {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space)) {
                self.toggle();
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
                self.step(false);
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
                self.step(true);
            }
            if ctx.input(|i| i.key_pressed(Key::Delete)) {
                self.delete();
            }
        }
        self.tick(ctx);
        self.timeline(ctx);
        self.inspector(ctx);
        self.preview(ctx);
        let down = ctx.input(|i| i.pointer.primary_down());
        if let Some(old) = before
            && old != self.project.edit
        {
            if !self.grouping {
                self.history.record(old);
            }
            self.grouping = down;
            ctx.request_repaint();
        }
        if !down {
            self.grouping = false;
        }
    }
}
struct Job {
    progress: Arc<Progress>,
    handle: JoinHandle<anyhow::Result<Outcome>>,
}
#[derive(Default)]
pub struct App {
    editor: Option<Editor>,
    dialog: Option<Dialog>,
    job: Option<Job>,
    quality: Quality,
}
impl Drop for App {
    fn drop(&mut self) {
        if let Some(job) = self.job.take() {
            job.progress.cancel.store(true, Ordering::Relaxed);
            let _ = job.handle.join();
        }
    }
}
impl App {
    fn action(&mut self, action: Action) {
        if let Some(e) = &mut self.editor {
            e.playing = false;
        }
        let picker = rfd::FileDialog::new();
        match action {
            Action::Gif => {
                if let Some(path) = picker
                    .set_title("打开 GIF")
                    .add_filter("GIF 动画", &["gif"])
                    .pick_file()
                {
                    self.open(vec![path])
                }
            }
            Action::Images => {
                if let Some(paths) = picker
                    .set_title("选择一张或多张图片")
                    .add_filter("图片", modals::IMAGES)
                    .pick_files()
                {
                    self.open(paths)
                }
            }
            Action::Video => self.video(None),
            Action::Export => self.dialog = Some(Dialog::Export),
            Action::Undo | Action::Redo => {
                if let Some(e) = &mut self.editor {
                    e.undo(matches!(action, Action::Redo))
                }
            }
        }
    }
    fn bar(&self, ctx: &Context) -> Option<Action> {
        let mut action = None;
        TopBottomPanel::top("工具栏")
            .frame(surface(18, 10))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.set_height(34.);
                    brand(ui);
                    if let Some(e) = &self.editor {
                        for (text, op) in [
                            ("打开 GIF", Action::Gif),
                            ("导入图片", Action::Images),
                            ("导入视频", Action::Video),
                        ] {
                            if ui.button(text).clicked() {
                                action = Some(op);
                            }
                        }
                        ui.separator();
                        for (text, op, enabled, tip) in [
                            ("撤销", Action::Undo, e.history.can_undo(), "Ctrl+Z"),
                            ("重做", Action::Redo, e.history.can_redo(), "Ctrl+Y"),
                        ] {
                            if ui
                                .add_enabled(enabled, Button::new(text))
                                .on_hover_text(tip)
                                .clicked()
                            {
                                action = Some(op);
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(primary("导出 GIF")).clicked() {
                                action = Some(Action::Export);
                            }
                            ui.add_space(6.);
                            ui.add(
                                Label::new(RichText::new(filename(&e.project.path)).color(MUTED))
                                    .truncate(),
                            )
                            .on_hover_text(e.project.path.display().to_string());
                        });
                    } else {
                        ui.separator();
                        muted(ui, "动图编辑器");
                    }
                })
            });
        action
    }
    fn home(&self, ctx: &Context) -> Option<Action> {
        let mut action = None;
        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ctx, |ui| {
                let c = ui.max_rect().center() - vec2(0., 15.);
                let box_rect = Rect::from_center_size(c, vec2(660., 408.));
                let painter = ui.painter();
                painter.rect_filled(box_rect, 18, Color32::from_rgb(23, 27, 35));
                painter.rect_stroke(box_rect, 18, Stroke::new(1_f32, LINE), StrokeKind::Inside);
                viewport::art(painter, c - vec2(0., 91.));
                painter.text(
                    c + vec2(0., 10.),
                    Align2::CENTER_CENTER,
                    "拖入文件，开始编辑",
                    FontId::proportional(26.),
                    TEXT,
                );
                painter.text(
                    c + vec2(0., 50.),
                    Align2::CENTER_CENTER,
                    "打开 GIF，或将多张图片、视频片段转为动图",
                    FontId::proportional(15.),
                    MUTED,
                );
                for (i, (name, op)) in [
                    ("打开 GIF", Action::Gif),
                    ("导入图片", Action::Images),
                    ("导入视频", Action::Video),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = Rect::from_center_size(
                        c + vec2((i as f32 - 1.) * 145., 119.),
                        vec2(132., 42.),
                    );
                    let b = if i == 0 {
                        primary(name)
                    } else {
                        Button::new(name)
                    };
                    if ui.put(r, b.corner_radius(7)).clicked() {
                        action = Some(op);
                    }
                }
            });
        action
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        let enabled = self.job.is_none() && self.dialog.is_none();
        let mut action = self.bar(ctx);
        if let Some(e) = &mut self.editor {
            e.show(ctx, enabled);
        } else {
            action = self.home(ctx);
        }
        if enabled {
            if let Some(op) = action {
                self.action(op);
            }
            let dropped = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            if !dropped.is_empty() {
                self.open(dropped);
            }
            if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
                let p = ctx.layer_painter(LayerId::new(Order::Foreground, "拖放".into()));
                p.rect_filled(ctx.screen_rect(), 0, Color32::from_black_alpha(185));
                p.text(
                    ctx.screen_rect().center(),
                    Align2::CENTER_CENTER,
                    "松开鼠标导入文件",
                    FontId::proportional(25.),
                    MINT,
                );
            }
        }
        self.modals(ctx);
    }
}

#[cfg(test)]
mod tests;

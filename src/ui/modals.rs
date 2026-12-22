use super::*;
use anyhow::Result;

pub(super) const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp"];
const VIDEOS: &[&str] = &[
    "mp4", "m4v", "mov", "mkv", "avi", "webm", "wmv", "flv", "mpg", "mpeg", "ts", "m2ts", "3gp",
    "ogv",
];

pub(super) enum Dialog {
    Images {
        paths: Vec<PathBuf>,
        delay: u32,
        cover: bool,
        append: bool,
    },
    Video {
        path: Option<PathBuf>,
        binary: Option<PathBuf>,
        options: VideoOptions,
        error: String,
    },
    Export,
    Complete(PathBuf, u64, usize),
    Error(String),
}
pub(super) enum Outcome {
    New(Project),
    Append(Project),
    Saved(PathBuf, u64, usize),
}
fn modal(ctx: &Context, id: &str, title: &str, content: impl FnOnce(&mut Ui)) -> bool {
    Modal::new(Id::new(id))
        .frame(
            surface(25, 22)
                .corner_radius(12)
                .stroke(Stroke::new(1_f32, LINE)),
        )
        .show(ctx, |ui| {
            ui.set_width(418.);
            ui.spacing_mut().item_spacing.y = 10.;
            ui.label(RichText::new(title).size(20.).strong());
            ui.add_space(4.);
            content(ui);
        })
        .should_close()
}
fn footer(ui: &mut Ui, text: &str, enabled: bool, close: &mut bool) -> bool {
    ui.add_space(5.);
    ui.separator();
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let submit = ui.add_enabled(enabled, primary(text)).clicked();
        if ui.button("取消").clicked() {
            *close = true;
        }
        submit
    })
    .inner
}
impl App {
    pub(super) fn video(&mut self, path: Option<PathBuf>) {
        self.dialog = Some(Dialog::Video {
            path,
            binary: video_io::discover().ok(),
            options: Default::default(),
            error: String::new(),
        });
    }
    pub fn open(&mut self, mut paths: Vec<PathBuf>) {
        if let Some(e) = &mut self.editor {
            e.playing = false;
        }
        let ext = |p: &Path| {
            p.extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase()
        };
        if paths.iter().all(|f| IMAGES.contains(&ext(f).as_str())) {
            image_io::sort(&mut paths);
            self.dialog = Some(Dialog::Images {
                paths,
                delay: 100,
                cover: false,
                append: false,
            });
        } else if paths.len() == 1 && ext(&paths[0]) == "gif" {
            let path = paths.remove(0);
            self.start(move |p| gif_io::load(&path, p).map(Outcome::New));
        } else if paths.len() == 1 && VIDEOS.contains(&ext(&paths[0]).as_str()) {
            self.video(paths.pop());
        } else {
            self.dialog = Some(Dialog::Error(
                "请拖入单个 GIF、单个视频，或一组 PNG、JPEG、WebP、BMP 图片。".into(),
            ));
        }
    }
    fn start(&mut self, work: impl FnOnce(&Progress) -> Result<Outcome> + Send + 'static) {
        let progress = Arc::new(Progress::default());
        let worker = progress.clone();
        self.job = Some(Job {
            progress,
            handle: std::thread::spawn(move || work(&worker)),
        });
    }
    pub(super) fn poll(&mut self, ctx: &Context) {
        let Some(job) = &self.job else { return };
        if !job.handle.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(45));
            return;
        }
        let job = self.job.take().unwrap();
        let cancelled = job.progress.cancel.load(Ordering::Relaxed);
        match job.handle.join() {
            Ok(Ok(Outcome::Saved(path, n, count))) => {
                self.dialog = Some(Dialog::Complete(path, n, count))
            }
            _ if cancelled => {}
            Ok(Ok(Outcome::New(project))) => self.editor = Some(Editor::new(project)),
            Ok(Ok(Outcome::Append(project))) => {
                let e = self.editor.as_mut().unwrap();
                let s = &mut e.project.edit;
                let first = s.frames.len();
                e.history.record(s.clone());
                s.frames.extend(project.edit.frames);
                s.trim[1] = s.frames.len() - 1;
                e.select(first);
            }
            Ok(Err(err)) => self.dialog = Some(Dialog::Error(format!("处理文件时出错\n{err:#}"))),
            Err(_) => {
                self.dialog = Some(Dialog::Error(
                    "处理意外中断，请检查文件或尝试缩小画面。".into(),
                ))
            }
        }
    }
    pub(super) fn modals(&mut self, ctx: &Context) {
        if let Some(job) = &self.job {
            let p = &job.progress;
            let (stage, i, n) = *p.status.lock().unwrap();
            modal(ctx, "进度", "处理进度", |ui| {
                let cancelling = p.cancel.load(Ordering::Relaxed);
                if cancelling {
                    ui.label("正在取消…");
                } else if stage.is_empty() {
                    ui.label("正在准备…");
                } else if n == 0 {
                    ui.label(format!("{stage}第 {i} 帧"));
                } else {
                    ui.label(format!("{stage}第 {i} / {n} 帧"));
                }
                ui.add(
                    ProgressBar::new(i as f32 / n.max(1) as f32)
                        .fill(MINT)
                        .animate(true),
                );
                if ui.add_enabled(!cancelling, Button::new("取消")).clicked() {
                    p.cancel.store(true, Ordering::Relaxed);
                }
            });
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut close = false;
        let dismiss = match &mut dialog {
            Dialog::Error(message) => modal(ctx, "错误", "操作未完成", |ui| {
                ui.label(message.as_str());
                if ui.add(primary("知道了")).clicked() {
                    close = true;
                }
            }),
            Dialog::Images {
                paths,
                delay,
                cover,
                append,
            } => modal(ctx, "图片", "导入图片", |ui| {
                ui.label(format!("共 {} 张，按文件名自然排序", paths.len()));
                muted(ui, format!("首张图片  {}", filename(&paths[0])));
                ui.horizontal(|ui| {
                    ui.label("每帧时长");
                    ui.add(DragValue::new(delay).range(10..=655350).suffix(" ms"));
                });
                if self.editor.is_some() {
                    ui.horizontal(|ui| {
                        ui.radio_value(append, false, "新建项目");
                        ui.radio_value(append, true, "追加到当前时间轴");
                    });
                }
                muted(
                    ui,
                    if *append {
                        "使用当前项目画布"
                    } else {
                        "使用首张图片尺寸作为画布"
                    },
                );
                ui.radio_value(cover, false, "居中适应画布（透明留白）");
                ui.radio_value(cover, true, "居中裁切铺满");
                if footer(ui, "导入", true, &mut close) {
                    let target = self
                        .editor
                        .as_ref()
                        .filter(|_| *append)
                        .map(|e| (e.project.edit.size(), e.project.edit.frames.len()));
                    let (files, cover, delay) = (std::mem::take(paths), *cover, *delay);
                    self.start(move |p| {
                        let project = image_io::load(&files, target, cover, delay, p)?;
                        Ok(if target.is_some() {
                            Outcome::Append(project)
                        } else {
                            Outcome::New(project)
                        })
                    });
                    close = true;
                }
            }),
            Dialog::Video {
                path,
                binary,
                options: o,
                error,
            } => modal(ctx, "视频", "导入视频", |ui| {
                ui.horizontal(|ui| {
                    if ui.button("选择视频…").clicked()
                        && let Some(file) = rfd::FileDialog::new()
                            .set_title("选择视频")
                            .add_filter("视频", VIDEOS)
                            .pick_file()
                    {
                        *path = Some(file);
                    }
                    ui.add(
                        Label::new(
                            path.as_deref()
                                .map(filename)
                                .unwrap_or_else(|| "尚未选择视频".into()),
                        )
                        .truncate(),
                    );
                });
                if let Some(exe) = &binary {
                    ui.add(
                        Label::new(RichText::new(format!("已找到 {}", exe.display())).color(MINT))
                            .truncate(),
                    )
                    .on_hover_text(exe.display().to_string());
                } else {
                    ui.colored_label(Color32::from_rgb(255, 190, 118), "未找到 ffmpeg.exe");
                    ui.label("运行 winget install Gyan.FFmpeg 后重新启动，或将 ffmpeg.exe 放在本程序同目录。");
                }
                if ui.button("选择 ffmpeg.exe...").clicked()
                    && let Some(file) = rfd::FileDialog::new()
                        .set_title("选择 ffmpeg.exe")
                        .add_filter("可执行文件", &["exe"])
                        .pick_file()
                {
                    match video_io::remember(&file) {
                        Ok(()) => {
                            *binary = Some(file);
                            error.clear();
                        }
                        Err(e) => *error = format!("{e:#}"),
                    }
                }
                if !error.is_empty() {
                    ui.colored_label(Color32::LIGHT_RED, error.as_str());
                }
                ui.separator();
                Grid::new("视频参数")
                    .num_columns(2)
                    .spacing([18., 8.])
                    .show(ui, |ui| {
                        ui.label("开始时间");
                        ui.add(
                            DragValue::new(&mut o.start)
                                .speed(0.1)
                                .range(0.0..=864000.)
                                .suffix(" 秒"),
                        );
                        ui.end_row();
                        ui.label("截取时长");
                        ui.add(
                            DragValue::new(&mut o.duration)
                                .speed(0.1)
                                .range(0.1..=3600.)
                                .suffix(" 秒"),
                        );
                        ui.end_row();
                        ui.label("目标帧率");
                        ui.add(
                            Slider::new(&mut o.fps, 1.0..=30.)
                                .step_by(0.1)
                                .suffix(" 帧/秒"),
                        );
                        ui.end_row();
                        ui.label("最大宽度");
                        ui.horizontal(|ui| {
                            ui.add_enabled(
                                !o.original,
                                DragValue::new(&mut o.width).range(8..=16384).suffix(" px"),
                            );
                            ui.checkbox(&mut o.original, "保持原尺寸");
                        });
                        ui.end_row();
                        ui.label("帧数上限");
                        ui.add(DragValue::new(&mut o.cap).range(1..=10000));
                        ui.end_row();
                    });
                muted(ui, format!("预计提取 {} 帧", o.estimate()));
                if footer(
                    ui,
                    "开始提取",
                    path.is_some() && binary.is_some(),
                    &mut close,
                ) {
                    let (file, exe, options) =
                        (path.take().unwrap(), binary.take().unwrap(), o.clone());
                    self.start(move |p| {
                        video_io::extract(&exe, &file, &options, p).map(Outcome::New)
                    });
                    close = true;
                }
            }),
            Dialog::Export => modal(ctx, "导出", "导出 GIF", |ui| {
                let e = self.editor.as_ref().unwrap();
                let s = &e.project.edit;
                muted(
                    ui,
                    format!("{} 帧    ·    {} 像素", s.range().count(), dims(s.output)),
                );
                let q = &mut self.quality;
                ui.spacing_mut().slider_width = 225.;
                Grid::new("导出参数").spacing([20., 12.]).show(ui, |ui| {
                    ui.label("画质");
                    ui.add(Slider::new(&mut q.quality, 1..=100));
                    ui.end_row();
                    ui.label("最大颜色数");
                    ui.add(Slider::new(&mut q.colors, 16..=256));
                    ui.end_row();
                    ui.label("抖动强度");
                    ui.add(
                        Slider::new(&mut q.dither, 0.0..=1.)
                            .step_by(0.01)
                            .fixed_decimals(2),
                    );
                    ui.end_row();
                });
                if footer(ui, "选择保存位置", true, &mut close) {
                    let src = &e.project.path;
                    let name = format!(
                        "{}_edited.gif",
                        src.file_stem().unwrap_or_default().to_string_lossy()
                    );
                    let picker = rfd::FileDialog::new()
                        .set_title("保存 GIF")
                        .set_directory(src.parent().unwrap_or(Path::new(".")))
                        .set_file_name(name)
                        .add_filter("GIF 动画", &["gif"]);
                    if let Some(mut path) = picker.save_file() {
                        if path.extension().is_none() {
                            path.set_extension("gif");
                        }
                        let project = e.project.clone();
                        let quality = *q;
                        self.start(move |p| {
                            let (n, count) = gif_io::save(&path, &project, quality, p)?;
                            Ok(Outcome::Saved(path, n, count))
                        });
                        close = true;
                    }
                }
            }),
            Dialog::Complete(path, n, count) => modal(ctx, "完成", "导出完成", |ui| {
                let e = self.editor.as_ref().unwrap();
                let s = &e.project.edit;
                ui.label(path.display().to_string());
                ui.label(format!("{} 帧    ·    {} 像素", count, dims(s.output)));
                let old = e.project.bytes;
                ui.colored_label(
                    MINT,
                    format!(
                        "{} → {}  ({:+.1}%)",
                        bytes(old),
                        bytes(*n),
                        (*n as f64 / old.max(1) as f64 - 1.) * 100.
                    ),
                );
                ui.horizontal(|ui| {
                    if ui.add(primary("完成")).clicked() {
                        close = true;
                    }
                    if ui.button("打开所在文件夹").clicked()
                        && let Err(err) = std::process::Command::new("explorer.exe")
                            .arg(path.parent().unwrap())
                            .spawn()
                    {
                        self.dialog = Some(Dialog::Error(format!("无法打开文件夹：{err}")));
                        close = true;
                    }
                });
            }),
        };
        if !dismiss && !close {
            self.dialog = Some(dialog);
        } else {
            ctx.request_repaint();
        }
    }
}

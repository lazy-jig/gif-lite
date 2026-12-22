use image::RgbaImage;
use std::{path::PathBuf, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AspectPreset {
    Free,
    Square,
    Landscape,
    Portrait,
    Wide,
    Tall,
}
impl AspectPreset {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Free, "自由"),
        (Self::Square, "1:1"),
        (Self::Landscape, "4:3"),
        (Self::Portrait, "3:4"),
        (Self::Wide, "16:9"),
        (Self::Tall, "9:16"),
    ];
    pub fn ratio(self) -> Option<f32> {
        Some(match self {
            Self::Free => return None,
            Self::Square => 1.,
            Self::Landscape => 4. / 3.,
            Self::Portrait => 3. / 4.,
            Self::Wide => 16. / 9.,
            Self::Tall => 9. / 16.,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
impl CropRect {
    pub fn size(self) -> [u32; 2] {
        [self.w, self.h]
    }
    pub fn center([w, h]: [u32; 2], preset: AspectPreset) -> Self {
        let (cw, ch) = match preset.ratio() {
            None => (w, h),
            Some(r) => (
                (h as f32 * r).round().clamp(1., w as f32) as u32,
                (w as f32 / r).round().clamp(1., h as f32) as u32,
            ),
        };
        Self {
            x: (w - cw) / 2,
            y: (h - ch) / 2,
            w: cw,
            h: ch,
        }
    }
    // A zero axis keeps its midpoint fixed. Two zeroes move the whole selection.
    pub fn drag(
        self,
        [hx, hy]: [i8; 2],
        [dx, dy]: [f32; 2],
        [cw, ch]: [u32; 2],
        preset: AspectPreset,
    ) -> Self {
        if [hx, hy] == [0, 0] {
            return Self {
                x: (self.x as f32 + dx).round().clamp(0., (cw - self.w) as f32) as u32,
                y: (self.y as f32 + dy).round().clamp(0., (ch - self.h) as f32) as u32,
                ..self
            };
        }
        let axis = |p: u32, len: u32, bound: u32, sign: i8| {
            let anchor = p as f32 + len as f32 * (1. - sign as f32) * 0.5;
            let available = match sign {
                -1 => anchor,
                1 => bound as f32 - anchor,
                _ => 2. * anchor.min(bound as f32 - anchor),
            };
            (anchor, available)
        };
        let (ax, mw) = axis(self.x, self.w, cw, hx);
        let (ay, mh) = axis(self.y, self.h, ch, hy);
        let mut w = self.w as f32 + dx * hx as f32;
        let mut h = self.h as f32 + dy * hy as f32;
        if let Some(r) = preset.ratio() {
            // Project the corner onto the aspect line, not onto either screen axis.
            let wanted = if hx == 0 {
                h
            } else if hy == 0 {
                w / r
            } else {
                (w * r + h) / (r * r + 1.)
            };
            let max = mh.min(mw / r);
            h = wanted.clamp((8.0_f32.max(8. / r)).min(max), max);
            w = h * r;
        } else {
            w = w.clamp(8_f32.min(mw), mw);
            h = h.clamp(8_f32.min(mh), mh);
        }
        let w = (w.round() as u32).clamp(1, cw);
        let h = (h.round() as u32).clamp(1, ch);
        let pos = |a: f32, len: u32, sign: i8, max: u32| {
            ((a - len as f32 * (1. - sign as f32) * 0.5).round() as u32).min(max - len)
        };
        Self {
            x: pos(ax, w, hx, cw),
            y: pos(ay, h, hy, ch),
            w,
            h,
        }
    }
}

#[derive(Clone)]
pub struct FrameItem {
    pub image: Arc<RgbaImage>,
    pub delay: u32,
    pub override_ms: Option<u32>,
}
impl PartialEq for FrameItem {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.image, &other.image)
            && self.delay == other.delay
            && self.override_ms == other.override_ms
    }
}
impl FrameItem {
    pub fn new(image: RgbaImage, delay: u32) -> Self {
        Self {
            image: Arc::new(image),
            delay,
            override_ms: None,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum SpeedMode {
    Multiplier(f32),
    Fps(f32),
    Uniform(u32),
}
#[derive(Clone, Copy, PartialEq)]
pub enum LoopMode {
    Infinite,
    Once,
    Count(u32),
}

#[derive(Clone)]
pub struct Project {
    pub path: PathBuf,
    pub bytes: u64,
    pub edit: EditState,
}

#[derive(Clone, PartialEq)]
pub struct EditState {
    pub frames: Vec<FrameItem>,
    pub trim: [usize; 2],
    pub crop: CropRect,
    pub aspect: AspectPreset,
    pub output: [u32; 2],
    scale: f64,
    pub lock: bool,
    pub speed: SpeedMode,
    pub repeat: LoopMode,
}
impl EditState {
    pub fn new(frames: Vec<FrameItem>) -> Self {
        let output = [frames[0].image.width(), frames[0].image.height()];
        Self {
            trim: [0, frames.len() - 1],
            frames,
            output,
            scale: 1.,
            lock: true,
            crop: CropRect::center(output, AspectPreset::Free),
            aspect: AspectPreset::Free,
            speed: SpeedMode::Multiplier(1.),
            repeat: LoopMode::Infinite,
        }
    }
    pub fn size(&self) -> [u32; 2] {
        [self.frames[0].image.width(), self.frames[0].image.height()]
    }
    pub fn set_crop(&mut self, r: CropRect) {
        let resized = self.crop.size() != r.size();
        self.crop = r;
        if resized && self.lock {
            self.set_scale(self.scale);
        }
    }
    pub fn set_scale(&mut self, scale: f64) {
        // Keep the requested scale, not one inferred from rounded pixel widths.
        self.scale = scale;
        let actual = scale.min(65535. / self.crop.w.max(self.crop.h) as f64);
        self.output = self
            .crop
            .size()
            .map(|n| (n as f64 * actual).round().max(1.) as u32);
    }
    pub fn resize(&mut self, axis: usize, value: u32) {
        if self.lock {
            self.set_scale(value as f64 / self.crop.size()[axis] as f64);
        } else {
            self.output[axis] = value.clamp(1, 65535);
        }
    }
    pub fn ms(&self, i: usize) -> u32 {
        let f = &self.frames[i];
        f.override_ms
            .unwrap_or_else(|| match self.speed {
                SpeedMode::Multiplier(v) => (f.delay as f32 / v).round() as u32,
                SpeedMode::Fps(v) => (1000. / v).round() as u32,
                SpeedMode::Uniform(ms) => ms,
            })
            .max(10)
    }
    pub fn range(&self) -> std::ops::RangeInclusive<usize> {
        self.trim[0]..=self.trim[1]
    }
    pub fn set_start(&mut self, i: usize) {
        self.trim[0] = i.min(self.frames.len() - 1);
        self.trim[1] = self.trim[1].max(self.trim[0]);
    }
    pub fn set_end(&mut self, i: usize) {
        self.trim[1] = i.min(self.frames.len() - 1);
        self.trim[0] = self.trim[0].min(self.trim[1]);
    }
    pub fn reset_trim(&mut self) {
        self.trim = [0, self.frames.len() - 1];
    }
    pub fn apply_trim(&mut self) {
        self.frames.truncate(self.trim[1] + 1);
        self.frames.drain(..self.trim[0]);
        self.reset_trim();
    }
    pub fn delete(&mut self, i: usize) {
        if self.frames.len() == 1 {
            return;
        }
        self.frames.remove(i);
        let [a, b] = self.trim;
        let start = (a - usize::from(i < a)).min(self.frames.len() - 1);
        self.trim = [start, b.saturating_sub(usize::from(i <= b)).max(start)];
    }
    pub fn reverse(&mut self) {
        self.frames.reverse();
        let last = self.frames.len() - 1;
        self.trim = [last - self.trim[1], last - self.trim[0]];
    }
    pub fn decimate(&mut self, n: usize) {
        // Restart groups at each trim boundary so no time leaks across the cut.
        let [a, b] = self.trim;
        let mut frames = Vec::new();
        for range in [0..a, a..b + 1, b + 1..self.frames.len()] {
            for i in range.clone().step_by(n) {
                let delay = (i..(i + n).min(range.end))
                    .map(|j| self.ms(j))
                    .fold(0, u32::saturating_add);
                frames.push(FrameItem {
                    image: self.frames[i].image.clone(),
                    delay,
                    override_ms: None,
                });
            }
        }
        let start = a.div_ceil(n);
        self.trim = [start, start + (b - a) / n];
        self.frames = frames;
        self.speed = SpeedMode::Multiplier(1.);
    }
}

#[derive(Default)]
pub struct History {
    undo: Vec<EditState>,
    redo: Vec<EditState>,
}
impl History {
    pub fn record(&mut self, s: EditState) {
        self.redo.clear();
        if self.undo.len() >= 60 {
            self.undo.remove(0);
        }
        self.undo.push(s);
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self, s: &mut EditState) {
        if let Some(old) = self.undo.pop() {
            self.redo.push(std::mem::replace(s, old));
        }
    }
    pub fn redo(&mut self, s: &mut EditState) {
        if let Some(new) = self.redo.pop() {
            self.undo.push(std::mem::replace(s, new));
        }
    }
}

use super::{Progress, check_size};
use crate::model::*;
use anyhow::{Context, Result, ensure};
use gif::{DisposalMethod, Encoder, Frame, Repeat};
use image::{Rgba, RgbaImage, imageops};
use imagequant::RGBA;
use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Write},
    path::Path,
    sync::atomic::Ordering,
};

pub fn load(path: &Path, p: &Progress) -> Result<Project> {
    let f = File::open(path)?;
    let bytes = f.metadata()?.len();
    let (frames, repeat) = decode(BufReader::new(f), p).context("无法读取 GIF 动画")?;
    let mut edit = EditState::new(frames);
    edit.repeat = match repeat {
        Repeat::Infinite => LoopMode::Infinite,
        Repeat::Finite(0) => LoopMode::Once,
        Repeat::Finite(n) => LoopMode::Count(u32::from(n) + 1),
    };
    Ok(Project {
        path: path.to_owned(),
        bytes,
        edit,
    })
}

pub fn decode(reader: impl Read, p: &Progress) -> Result<(Vec<FrameItem>, Repeat)> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(reader)?;
    let (w, h) = (u32::from(decoder.width()), u32::from(decoder.height()));
    check_size([w, h], 1)?;
    let clear = Rgba([0; 4]);
    let background = decoder
        .bg_color()
        .and_then(|i| decoder.global_palette()?.get(i * 3..i * 3 + 3))
        .map(|rgb| Rgba([rgb[0], rgb[1], rgb[2], 255]))
        .unwrap_or(clear);
    let mut canvas = RgbaImage::new(w, h);
    let mut frames = Vec::new();
    let mut transparent_canvas = false;
    while let Some(f) = decoder.read_next_frame()? {
        check_size([w, h], frames.len() + 1)?;
        p.report("正在读取", frames.len() + 1, 0)?;
        transparent_canvas |= f.transparent.is_some();
        let bg = if transparent_canvas {
            clear
        } else {
            background
        };
        if frames.is_empty() && bg != clear {
            canvas.pixels_mut().for_each(|v| *v = bg);
        }
        let (x, y, fw, fh) = (f.left as u32, f.top as u32, f.width as u32, f.height as u32);
        let rw = fw.min(w.saturating_sub(x));
        let rh = fh.min(h.saturating_sub(y));
        let previous = (f.dispose == DisposalMethod::Previous && rw > 0 && rh > 0)
            .then(|| imageops::crop_imm(&canvas, x, y, rw, rh).to_image());
        for j in 0..rh {
            for i in 0..rw {
                let k = ((j * fw + i) * 4) as usize;
                let pixel = &f.buffer[k..k + 4];
                if pixel[3] != 0 {
                    canvas.put_pixel(x + i, y + j, Rgba([pixel[0], pixel[1], pixel[2], 255]));
                }
            }
        }
        let delay = if f.delay == 0 {
            100
        } else {
            u32::from(f.delay) * 10
        };
        frames.push(FrameItem::new(canvas.clone(), delay));
        match f.dispose {
            DisposalMethod::Previous => {
                if let Some(old) = previous {
                    imageops::replace(&mut canvas, &old, x.into(), y.into());
                }
            }
            DisposalMethod::Background => {
                for j in y..y + rh {
                    for i in x..x + rw {
                        canvas.put_pixel(i, j, bg);
                    }
                }
            }
            DisposalMethod::Keep | DisposalMethod::Any => {}
        }
    }
    ensure!(!frames.is_empty(), "GIF 中没有可用的帧");
    Ok((frames, decoder.repeat()))
}

#[derive(Clone, Copy)]
pub struct Quality {
    pub quality: u8,
    pub colors: u32,
    pub dither: f32,
}
impl Default for Quality {
    fn default() -> Self {
        Self {
            quality: 85,
            colors: 256,
            dither: 0.7,
        }
    }
}

fn quantize(img: &RgbaImage, q: Quality, p: &Progress) -> Result<Frame<'static>> {
    let mut attr = imagequant::new();
    attr.set_max_colors(q.colors)?;
    attr.set_quality(0, q.quality)?;
    let cancel = p.cancel.clone();
    attr.set_progress_callback(move |_| {
        if cancel.load(Ordering::Relaxed) {
            imagequant::ControlFlow::Break
        } else {
            imagequant::ControlFlow::Continue
        }
    });
    let clear = RGBA::new(0, 0, 0, 0);
    let pixels: Vec<_> = img
        .pixels()
        .map(|v| {
            if v[3] < 128 {
                clear
            } else {
                RGBA::new(v[0], v[1], v[2], 255)
            }
        })
        .collect();
    let (w, h) = img.dimensions();
    // A fully clear frame has no weighted colors for the quantizer.
    if pixels.iter().all(|v| v.a == 0) {
        return Ok(Frame {
            width: w as u16,
            height: h as u16,
            buffer: vec![0; pixels.len()].into(),
            palette: Some(vec![0; 6]),
            transparent: Some(0),
            dispose: DisposalMethod::Background,
            ..Default::default()
        });
    }
    let mut image = attr.new_image(pixels, w as usize, h as usize, 0.)?;
    // Reserve a clear entry even on opaque frames: Background must clear before
    // the next frame, which can expose formerly opaque pixels.
    image.add_fixed_color(clear)?;
    let mut result = attr.quantize(&mut image)?;
    result.set_dithering_level(q.dither)?;
    let (palette, mut indices) = result.remapped(&mut image)?;
    let transparent = palette
        .iter()
        .position(|v| v.a == 0)
        .context("无法保留透明色")? as u8;
    for (idx, pixel) in indices.iter_mut().zip(img.pixels()) {
        if pixel[3] < 128 {
            *idx = transparent;
        }
    }
    let table = palette.iter().flat_map(|v| [v.r, v.g, v.b]).collect();
    Ok(Frame {
        width: w as u16,
        height: h as u16,
        buffer: indices.into(),
        palette: Some(table),
        transparent: Some(transparent),
        dispose: DisposalMethod::Background,
        ..Default::default()
    })
}

pub fn encode(writer: impl Write, s: &EditState, q: Quality, p: &Progress) -> Result<usize> {
    check_size(s.output, 1)?;
    let [w, h] = s.output;
    let mut encoder = Encoder::new(writer, w as u16, h as u16, &[])?;
    match s.repeat {
        LoopMode::Infinite => encoder.set_repeat(Repeat::Infinite)?,
        LoopMode::Once => {}
        LoopMode::Count(n) => encoder.set_repeat(Repeat::Finite((n - 1) as u16))?,
    }
    let r = s.crop;
    let mut remainder = 5_i64;
    let mut written = 0;
    for (offset, i) in s.range().enumerate() {
        p.report("正在导出", offset + 1, s.range().count())?;
        let cut = imageops::crop_imm(&*s.frames[i].image, r.x, r.y, r.w, r.h);
        let img = super::image_io::resize(cut.to_image(), w, h);
        p.check()?;
        let mut frame = quantize(&img, q, p)?;
        // Carry fractional centiseconds forward instead of accumulating timing drift.
        remainder += i64::from(s.ms(i));
        let mut cs = remainder / 10;
        remainder %= 10;
        while cs > 0 {
            p.check()?;
            frame.delay = cs.min(65535) as u16;
            encoder.write_frame(&frame)?;
            written += 1;
            cs -= i64::from(frame.delay);
        }
    }
    encoder.into_inner()?.flush()?;
    Ok(written)
}

pub fn save(path: &Path, project: &Project, q: Quality, p: &Progress) -> Result<(u64, usize)> {
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gif")),
        "保存文件名需要以 .gif 结尾"
    );
    if let Ok(dest) = path.canonicalize() {
        ensure!(
            dest != project.path.canonicalize()?,
            "请选择其他文件名，不能覆盖原文件"
        );
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("保存目录无效")?)?;
    let written =
        encode(BufWriter::new(tmp.as_file_mut()), &project.edit, q, p).context("GIF 编码失败")?;
    p.check()?;
    let file = tmp
        .persist(path)
        .context("无法保存，请检查目录权限及文件占用情况")?;
    Ok((file.metadata()?.len(), written))
}

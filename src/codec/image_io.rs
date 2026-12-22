use super::{Progress, check_size};
use crate::model::*;
use anyhow::{Context, Result, ensure};
use image::{
    RgbaImage,
    imageops::{self, FilterType::Lanczos3},
};
use std::path::PathBuf;

pub fn sort(paths: &mut [PathBuf]) {
    paths.sort_by(|a, b| {
        natord::compare_ignore_case(
            &a.file_name().unwrap_or_default().to_string_lossy(),
            &b.file_name().unwrap_or_default().to_string_lossy(),
        )
    });
}
// Lanczos operates on channels independently. Premultiply before filtering so
// a fully transparent pixel's hidden RGB cannot tint the silhouette.
pub(super) fn resize(mut img: RgbaImage, w: u32, h: u32) -> RgbaImage {
    if img.dimensions() == (w, h) {
        return img;
    }
    for p in img.pixels_mut() {
        let a = p[3] as u16;
        if a != 255 {
            for c in &mut p.0[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8;
            }
        }
    }
    // imageops filters vertically first. Avoid an oversized intermediate
    // buffer for very wide images exported with a narrow, tall aspect.
    let mut out = if u64::from(img.width()) * u64::from(h) > 48_000_000 {
        let horizontal = imageops::resize(&img, w, img.height(), Lanczos3);
        imageops::resize(&horizontal, w, h, Lanczos3)
    } else {
        imageops::resize(&img, w, h, Lanczos3)
    };
    for p in out.pixels_mut() {
        let a = p[3] as u16;
        if a != 0 && a != 255 {
            for c in &mut p.0[..3] {
                *c = ((*c as u16 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    out
}
pub fn normalize(source: RgbaImage, [w, h]: [u32; 2], cover: bool) -> RgbaImage {
    let (sw, sh) = source.dimensions();
    if (sw, sh) == (w, h) {
        return source;
    }
    let x = w as f64 / sw as f64;
    let y = h as f64 / sh as f64;
    if cover {
        let scale = x.max(y);
        let cw = ((w as f64 / scale).round() as u32).clamp(1, sw);
        let ch = ((h as f64 / scale).round() as u32).clamp(1, sh);
        let cut = imageops::crop_imm(&source, (sw - cw) / 2, (sh - ch) / 2, cw, ch);
        resize(cut.to_image(), w, h)
    } else {
        let scale = x.min(y);
        let nw = ((sw as f64 * scale).round() as u32).clamp(1, w);
        let nh = ((sh as f64 * scale).round() as u32).clamp(1, h);
        let img = resize(source, nw, nh);
        let mut out = RgbaImage::new(w, h);
        imageops::replace(&mut out, &img, ((w - nw) / 2).into(), ((h - nh) / 2).into());
        out
    }
}
pub fn load(
    paths: &[PathBuf],
    target: Option<([u32; 2], usize)>,
    cover: bool,
    delay: u32,
    p: &Progress,
) -> Result<Project> {
    ensure!(!paths.is_empty(), "没有可导入的图片");
    let (w, h) = image::image_dimensions(&paths[0]).context("无法读取图片尺寸")?;
    let (size, existing) = target.unwrap_or(([w, h], 0));
    check_size(size, paths.len() + existing)?;
    let mut frames = Vec::with_capacity(paths.len());
    let mut bytes = 0;
    for (i, path) in paths.iter().enumerate() {
        p.report("正在导入", i + 1, paths.len())?;
        bytes += path.metadata()?.len();
        let (sw, sh) = image::image_dimensions(path)
            .with_context(|| format!("无法读取图片尺寸 {}", path.display()))?;
        check_size([sw, sh], 1)?;
        let img = image::open(path)
            .with_context(|| format!("无法打开图片 {}", path.display()))?
            .into_rgba8();
        frames.push(FrameItem::new(normalize(img, size, cover), delay));
    }
    Ok(Project {
        path: paths[0].clone(),
        bytes,
        edit: EditState::new(frames),
    })
}

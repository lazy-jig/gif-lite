use crate::model::*;
#[test]
fn crop_presets() {
    let canvas = [320, 180];
    assert_eq!(
        CropRect::center(canvas, AspectPreset::Square),
        CropRect {
            x: 70,
            y: 0,
            w: 180,
            h: 180
        }
    );
    assert_eq!(CropRect::center(canvas, AspectPreset::Wide).size(), canvas);
    assert_eq!(
        CropRect::center(canvas, AspectPreset::Tall).size(),
        [101, 180]
    );
    assert_eq!(CropRect::center(canvas, AspectPreset::Free).size(), canvas);
}

use crate::codec::{Progress, gif_io::*, image_io, video_io::*};
use gif::{DisposalMethod::*, Encoder, Frame, Repeat};
use image::{Rgba, RgbaImage};
use std::{io::Cursor, path::Path, sync::Arc};

#[test]
fn anchored_handles_and_pan() {
    for preset in [
        AspectPreset::Square,
        AspectPreset::Wide,
        AspectPreset::Tall,
        AspectPreset::Free,
    ] {
        let canvas = [400, 300];
        let rect = CropRect::center(canvas, preset);
        for i in -1..=1 {
            for j in -1..=1 {
                for d in [[50., -17.], [-800., -500.], [700., 900.]] {
                    let r = rect.drag([i, j], d, canvas, preset);
                    assert!(r.x + r.w <= 400 && r.y + r.h <= 300 && r.w >= 8 && r.h >= 8);
                    if let Some(ratio) = preset.ratio() {
                        assert!((r.w as f32 - ratio * r.h as f32).abs() <= 1.0, "{r:?}");
                    }
                    if [i, j] == [0, 0] {
                        assert_eq!(r.size(), rect.size());
                    }
                }
            }
        }
    }
    let rect = CropRect {
        x: 20,
        y: 10,
        w: 160,
        h: 90,
    };
    assert_eq!(
        rect.drag([1, 1], [32., 18.], [320, 180], AspectPreset::Wide),
        CropRect {
            x: 20,
            y: 10,
            w: 192,
            h: 108
        }
    );
    assert_eq!(
        rect.drag([-1, 0], [50., 0.], [320, 180], AspectPreset::Free)
            .w,
        110
    );
}

fn sample() -> EditState {
    let frames = [100, 80, 120, 60, 150]
        .into_iter()
        .map(|ms| FrameItem::new(RgbaImage::from_pixel(32, 24, Rgba([40, 140, 255, 255])), ms))
        .collect();
    EditState::new(frames)
}
#[test]
fn timing_and_decimation() {
    let mut s = sample();
    s.speed = SpeedMode::Multiplier(2.);
    assert_eq!(s.ms(1), 40);
    s.speed = SpeedMode::Fps(25.);
    assert_eq!(s.ms(0), 40);
    s.speed = SpeedMode::Uniform(71);
    s.frames[2].override_ms = Some(230);
    assert_eq!(s.ms(2), 230);
    s.decimate(2);
    assert_eq!([s.ms(0), s.ms(1), s.ms(2)], [142, 301, 71]);
    assert_eq!(s.trim, [0, 2]);
}
#[test]
fn range_operations_and_history() {
    let mut s = sample();
    let mut h = History::default();
    h.record(s.clone());
    s.set_start(99);
    assert_eq!(s.trim, [4, 4]);
    s.set_end(2);
    assert_eq!(s.trim, [2, 2]);
    s.set_start(1);
    s.apply_trim();
    assert_eq!(s.trim, [0, 1]);
    s.delete(1);
    s.delete(0);
    assert_eq!(s.frames.len(), 1);
    let held = s.frames[0].image.clone();
    h.undo(&mut s);
    assert!(Arc::ptr_eq(&held, &s.frames[1].image));
    h.redo(&mut s);
    assert_eq!(s.frames.len(), 1);
}
#[test]
fn composite_optimized_subframes() {
    let mut data = Vec::new();
    {
        let mut e =
            Encoder::new(&mut data, 3, 2, &[0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255]).unwrap();
        for (left, top, indices, dispose) in [
            (0, 0, vec![1, 1], Keep),
            (1, 0, vec![0, 2], Previous),
            (0, 1, vec![3, 2], Background),
            (1, 1, vec![1], Any),
        ] {
            let f = Frame {
                left,
                top,
                width: indices.len() as u16,
                height: 1,
                buffer: indices.into(),
                transparent: Some(0),
                dispose,
                ..Default::default()
            };
            e.write_frame(&f).unwrap();
        }
    }
    let (frames, _) = decode(Cursor::new(data), &Progress::default()).unwrap();
    let px = |i: usize, x, y| frames[i].image.get_pixel(x, y).0;
    assert_eq!(frames[0].delay, 100);
    assert_eq!(frames[1].image.dimensions(), (3, 2));
    assert_eq!(px(1, 1, 0), [255, 0, 0, 255]);
    assert_eq!(px(1, 2, 0), [0, 255, 0, 255]);
    assert_eq!(px(2, 2, 0)[3], 0);
    assert_eq!(px(2, 0, 1), [0, 0, 255, 255]);
    assert_eq!(px(3, 0, 1)[3], 0);
    assert_eq!(px(3, 1, 1), [255, 0, 0, 255]);
    assert_eq!(px(3, 0, 0), [255, 0, 0, 255]);
}

#[test]
fn export_trim_crop_resize_roundtrip() {
    let mut s = sample();
    s.trim = [1, 3];
    Arc::make_mut(&mut s.frames[2].image).fill(0);
    Arc::make_mut(&mut s.frames[3].image).put_pixel(5, 5, Rgba([0; 4]));
    s.crop = CropRect {
        x: 2,
        y: 2,
        w: 24,
        h: 20,
    };
    s.output = [12, 10];
    s.repeat = LoopMode::Count(3);
    let mut data = Vec::new();
    encode(&mut data, &s, Quality::default(), &Progress::default()).unwrap();
    assert!(data.len() > 40);
    let (out, repeat) = decode(Cursor::new(data), &Progress::default()).unwrap();
    assert_eq!(repeat, Repeat::Finite(2));
    assert_eq!(
        out.iter().map(|f| f.delay).collect::<Vec<_>>(),
        [80, 120, 60]
    );
    assert_eq!(out[0].image.dimensions(), (12, 10));
    assert_eq!(out[0].image.get_pixel(0, 0)[3], 255);
    assert!(out[1].image.pixels().all(|p| p[3] == 0));
    assert_eq!(out[2].image.get_pixel(0, 0)[3], 255);
}
#[test]
fn transparent_index_survives_quantization() {
    let mut s = sample();
    s.trim = [0, 1];
    for (x, _, p) in Arc::make_mut(&mut s.frames[1].image).enumerate_pixels_mut() {
        if x < 16 {
            p.0 = [220, 100, 0, 0];
        }
    }
    let mut data = vec![];
    encode(&mut data, &s, Quality::default(), &Progress::default()).unwrap();
    let (frames, _) = decode(Cursor::new(data), &Progress::default()).unwrap();
    assert_eq!(frames[1].image.get_pixel(7, 1)[3], 0);
    assert_eq!(frames[1].image.get_pixel(20, 1)[3], 255);
}
#[test]
fn image_fit_cover_and_order() {
    let mut files = vec!["图10.png".into(), "图2.png".into()];
    image_io::sort(&mut files);
    assert_eq!(files[0], Path::new("图2.png"));
    let source = RgbaImage::from_pixel(8, 4, Rgba([1, 2, 3, 255]));
    for cover in [false, true] {
        let img = image_io::normalize(source.clone(), [8, 8], cover);
        assert_eq!(img.dimensions(), (8, 8));
        assert_eq!(img.get_pixel(0, 0)[3], if cover { 255 } else { 0 });
        assert_eq!(img.get_pixel(4, 4)[3], 255);
    }
}
#[test]
fn video_arguments_and_missing_binary() {
    let mut opts = VideoOptions {
        start: 2.5,
        cap: 37,
        ..Default::default()
    };
    let source = Path::new("输入 文件.mp4");
    let args = opts.args(source);
    for pair in [
        ["-ss", "2.5"],
        ["-t", "10"],
        ["-i", "输入 文件.mp4"],
        ["-frames:v", "37"],
    ] {
        assert!(args.windows(2).any(|w| w == pair));
    }
    assert!(args.iter().any(|a| a.to_string_lossy().contains("720")));
    assert_eq!(args.last().unwrap(), "frame_%05d.png");
    opts.original = true;
    assert!(
        !opts
            .args(source)
            .iter()
            .any(|a| a.to_string_lossy().contains("scale"))
    );
    assert!(
        find_in(None, Path::new("不存在"), std::iter::empty())
            .unwrap_err()
            .to_string()
            .contains("ffmpeg.exe")
    );
}

#[test]
fn import_export_on_disk_and_cancel() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let paths: Vec<_> = ["照片1.png", "照片2.bmp", "照片3.webp", "照片4.jpg"]
        .map(|n| dir.path().join(n))
        .into();
    for (i, path) in paths.iter().enumerate() {
        image::RgbImage::from_pixel(40 + i as u32 * 4, 30, image::Rgb([99_u8, 150, 210]))
            .save(path)
            .unwrap();
    }
    let p = Progress::default();
    let mut project = image_io::load(&paths, None, false, 100, &p).unwrap();
    assert_eq!(project.edit.frames.len(), 4);
    assert_eq!(
        project.bytes,
        paths
            .iter()
            .map(|p| p.metadata().unwrap().len())
            .sum::<u64>()
    );
    assert_eq!(project.edit.frames[3].image.dimensions(), (40, 30));
    project.edit.repeat = LoopMode::Once;
    let output = dir.path().join("导出.gif");
    let (bytes, count) = save(&output, &project, Quality::default(), &p).unwrap();
    assert_eq!(count, 4);
    let saved = load(&output, &p).unwrap();
    assert_eq!(saved.bytes, bytes);
    assert_eq!(saved.path, output);
    assert!(saved.edit.repeat == LoopMode::Once);
    assert!(save(&output, &saved, Quality::default(), &p).is_err());
    let original = std::fs::read(&output).unwrap();
    p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(save(&output, &project, Quality::default(), &p).is_err());
    assert_eq!(original, std::fs::read(&output).unwrap());
    assert_eq!(dir.path().read_dir().unwrap().count(), 5);
}
#[test]
fn custom_binary_precedes_neighbor_then_search_path() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let neighbor = dir.path().join("ffmpeg.exe");
    let sub = dir.path().join("video");
    std::fs::create_dir(&sub).unwrap();
    let custom = sub.join("ffmpeg.exe");
    std::fs::write(&custom, []).unwrap();
    let find = |preferred| find_in(preferred, dir.path(), std::iter::once(sub.clone())).unwrap();
    assert_eq!(find(None), custom);
    std::fs::write(&neighbor, []).unwrap();
    assert_eq!(find(None), neighbor);
    assert_eq!(find(Some(custom.clone())), custom);
}
#[test]
fn gradient_and_timing_at_low_color_limit() {
    let mut s = sample();
    s.speed = SpeedMode::Uniform(67);
    for item in &mut s.frames {
        for (x, y, p) in Arc::make_mut(&mut item.image).enumerate_pixels_mut() {
            *p = Rgba([
                (x * 7) as u8,
                (y * 10) as u8,
                64,
                if x % 5 == 0 { 0 } else { 255 },
            ]);
        }
    }
    let mut data = Vec::new();
    let p = Progress::default();
    encode(
        &mut data,
        &s,
        Quality {
            quality: 100,
            colors: 16,
            dither: 1.,
        },
        &p,
    )
    .unwrap();
    let (out, repeat) = decode(Cursor::new(data), &p).unwrap();
    assert_eq!(repeat, Repeat::Infinite);
    assert_eq!(out.iter().map(|f| f.delay).sum::<u32>(), 340);
    for (x, _, pixel) in out[1].image.enumerate_pixels() {
        assert_eq!(pixel[3], if x % 5 == 0 { 0 } else { 255 });
    }
}
#[test]
fn scale_survives_incremental_crop_changes() {
    let mut s = sample();
    s.resize(0, 16);
    for w in (8..32).rev() {
        let mut r = s.crop;
        r.w = w;
        s.set_crop(r);
    }
    assert_eq!(s.output, [4, 12]);
}

#[test]
fn resize_does_not_bleed_hidden_rgb_into_visible_edges() {
    let src = RgbaImage::from_fn(16, 16, |x, _| {
        if x < 8 {
            Rgba([255, 0, 0, 255])
        } else {
            Rgba([0, 255, 0, 0])
        }
    });
    let scaled = image_io::normalize(src, [9, 9], false);
    let edge = scaled.get_pixel(4, 4);
    assert!(edge[3] > 100 && edge[3] < 160);
    assert_eq!([edge[0], edge[1]], [255, 0]);
}
#[test]
fn long_frame_is_split_without_losing_duration() {
    let mut s = sample();
    s.trim = [0, 0];
    s.frames[0].delay = 655350;
    s.speed = SpeedMode::Multiplier(0.5);
    let mut data = Vec::new();
    let p = Progress::default();
    encode(&mut data, &s, Quality::default(), &p).unwrap();
    let (out, _) = decode(Cursor::new(data), &p).unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(out.iter().map(|f| f.delay).sum::<u32>(), 1310700);
}

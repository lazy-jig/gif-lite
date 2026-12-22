use super::{Progress, image_io};
use crate::model::Project;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env,
    ffi::OsString,
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

#[derive(Default, Serialize, Deserialize)]
struct Config {
    ffmpeg: Option<PathBuf>,
}
fn beside_exe() -> Result<PathBuf> {
    Ok(env::current_exe()?
        .parent()
        .context("无法定位程序目录")?
        .to_owned())
}
pub fn remember(path: &Path) -> Result<()> {
    ensure!(
        path.is_file()
            && path
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("ffmpeg.exe")),
        "请选择 ffmpeg.exe 文件"
    );
    let config = Config {
        ffmpeg: Some(path.to_owned()),
    };
    fs::write(
        beside_exe()?.join("gif-lite.json"),
        serde_json::to_vec_pretty(&config)?,
    )
    .context("无法在程序目录保存设置")
}
pub fn discover() -> Result<PathBuf> {
    let dir = beside_exe()?;
    let config: Config = fs::read(dir.join("gif-lite.json"))
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default();
    find_in(
        config.ffmpeg,
        &dir,
        env::split_paths(&env::var_os("PATH").unwrap_or_default()),
    )
}
pub fn find_in(
    custom: Option<PathBuf>,
    dir: &Path,
    paths: impl Iterator<Item = PathBuf>,
) -> Result<PathBuf> {
    custom
        .into_iter()
        .chain(std::iter::once(dir.join("ffmpeg.exe")))
        .chain(
            paths
                .filter(|d| !d.as_os_str().is_empty())
                .map(|d| d.join("ffmpeg.exe")),
        )
        .find(|file| file.is_file())
        .context("未找到 ffmpeg.exe")
}
#[derive(Clone)]
pub struct VideoOptions {
    pub start: f64,
    pub duration: f64,
    pub fps: f64,
    pub width: u32,
    pub original: bool,
    pub cap: usize,
}
impl Default for VideoOptions {
    fn default() -> Self {
        Self {
            start: 0.,
            duration: 10.,
            fps: 15.,
            width: 720,
            original: false,
            cap: 300,
        }
    }
}
impl VideoOptions {
    pub fn args(&self, path: &Path) -> Vec<OsString> {
        let mut filter = format!("fps={}", self.fps);
        if !self.original {
            filter.push_str(&format!(",scale='min(iw,{})':-1:flags=lanczos", self.width));
        }
        vec![
            "-nostdin".into(),
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-ss".into(),
            self.start.to_string().into(),
            "-i".into(),
            path.as_os_str().into(),
            "-t".into(),
            self.duration.to_string().into(),
            "-vf".into(),
            filter.into(),
            "-frames:v".into(),
            self.cap.to_string().into(),
            "-an".into(),
            "frame_%05d.png".into(),
        ]
    }
    pub fn estimate(&self) -> usize {
        ((self.duration * self.fps).ceil() as usize).min(self.cap)
    }
}
pub fn extract(binary: &Path, path: &Path, opts: &VideoOptions, p: &Progress) -> Result<Project> {
    let dir = tempfile::Builder::new().prefix("gif-lite-").tempdir()?;
    let error_log = dir.path().join("error.log");
    let mut child = Command::new(binary.canonicalize()?)
        .creation_flags(0x08000000)
        .current_dir(dir.path())
        .args(opts.args(&path.canonicalize()?))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(fs::File::create(&error_log)?)
        .spawn()
        .context("无法启动 ffmpeg.exe，请重新选择程序")?;
    let mut done = 0;
    let frame = |i| dir.path().join(format!("frame_{i:05}.png"));
    let status = loop {
        while frame(done + 1).is_file() {
            done += 1;
        }
        if let Err(e) = p.report("正在提取", done, opts.estimate()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(80)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.into());
            }
        }
    };
    if !status.success() {
        let log = fs::read_to_string(error_log).unwrap_or_default();
        bail!(
            "视频提取失败，请检查视频格式和时间范围。\n{}",
            log.chars().take(350).collect::<String>()
        )
    }
    let files: Vec<_> = (1..=opts.cap)
        .map(frame)
        .take_while(|f| f.is_file())
        .collect();
    ensure!(!files.is_empty(), "该时间段没有画面，请检查开始时间和时长");
    let mut project = image_io::load(&files, None, false, 100, p)?;
    let time = |i: usize| (1000. * i as f64 / opts.fps).round() as u32;
    for (i, f) in project.edit.frames.iter_mut().enumerate() {
        f.delay = time(i + 1) - time(i);
    }
    project.path = path.to_owned();
    project.bytes = path.metadata()?.len();
    Ok(project)
}

<div align="center">

# gif-lite

**轻量级纯 Rust Windows 可视化动图编辑器 —— 启动秒开、约 6.2 MB 单文件绿色版、零运行时依赖。**

[English](README.md) | [简体中文](README.zh-CN.md)

[![Release](https://img.shields.io/github/v/release/lazy-jig/gif-lite?color=64e5bf&style=flat-square)](https://github.com/lazy-jig/gif-lite/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?style=flat-square)](https://github.com/lazy-jig/gif-lite/releases)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust%20%2B%20egui-orange?style=flat-square)](Cargo.toml)

[前往 Releases 下载 v0.1.0 Windows 版](https://github.com/lazy-jig/gif-lite/releases/latest)

</div>

![gif-lite 编辑器主界面：1:1 锁定比例裁剪框、倍速调节与时间轴区间裁切](docs/screenshots/editor-crop-trim.png)

---

## 为什么做 gif-lite？

日常处理 GIF 最常见的高频操作其实很集中：调一下播放速度、按 `1:1` 或 `16:9` 裁一下构图、缩小尺寸、砍掉首尾多余片段，或者把几张图 / 一小段视频转成干净的动图。但很多桌面软件要么过于臃肿，要么需要把本地素材上传到在线网站。

**gif-lite** 用纯 Rust + `egui` 打造了一款专注高频编辑体验的深色原生桌面工具：
- **单文件便携版（约 6.2 MB）**：无 Electron、无 WebView、免安装，双击即用。
- **纯本地离线处理**：所有 GIF、图片与视频均在本机内存与磁盘处理，不上传云端。
- **完整规范的 GIF 帧合成**：严格处理增量局部帧、透明通道以及 `Keep / Background / Previous` 处置方式，打开优化过的透明动图不花屏、不留残影。

---

## 核心功能

### 1. 播放速度与时长控制
- **三种调速模式**：全局按倍速（`0.25×` ~ `4.0×`，带常用快捷倍速）、统一帧率（`1` ~ `50 帧/秒`）、统一单帧时长（`20` ~ `2000 ms`）。
- **单帧独立微调**：可单独覆盖当前选中帧的停留时长（优先于全局速度），随时一键恢复“跟随全局”。
- **循环方式**：支持无限循环、播放一次、自定义播放次数。

### 2. 可视化画面裁剪与导出尺寸调整
- **画布直接拖拽裁剪**：实时预览画面叠加三分构图辅助线与外部暗化遮罩，支持 8 个控制点缩放与框内拖动平移。
- **一键锁定比例预设**：内置 `自由`、`1:1`、`4:3`、`3:4`、`16:9`、`9:16` 比例按钮，切换比例自动居中生成最大选区，拖拽全程严格锁定比例。
- **高质量缩放（Resize）**：支持像素精确输入、锁定长宽比、`100% / 75% / 50% / 25%` 快捷缩放以及 `480 px / 720 px` 常用宽度预设，导出时使用 **Lanczos3** 高质量重采样。

### 3. 时间轴裁切与帧管理
- **按需加载的帧缩略图条**：底部横向胶片式预览，每帧清晰标注序号与当前生效时长，长动图同样流畅。
- **起止区间裁切**：支持“设为起点 / 设为终点”、编号输入与双滑块区间选择，区间外帧自动暗化提示，并可一键“应用区间裁切”。
- **实用帧工具**：删除当前帧、**智能抽帧**（每 *N* 帧保留 1 帧，自动将跳过帧的时长合入保留帧以保持原有播放节奏）、倒放，以及多步撤销 / 重做（`Ctrl+Z` / `Ctrl+Y`）。

### 4. 多格式导入与高质量压缩导出
- **打开 GIF**：支持文件选择框、直接拖入窗口，或将文件拖到 `gif-lite.exe` 图标上 / 通过命令行参数打开。
- **多图合成 GIF**：支持一次导入多张 `PNG / JPEG / WebP / BMP`（按文件名自然排序），可设默认帧时长、选择“居中适应画布（透明留白）”或“居中裁切铺满”，支持新建项目或追加到当前时间轴。
- **视频转 GIF** *(软依赖外部 `ffmpeg.exe`)*：支持 `MP4 / MOV / MKV / WebM / AVI` 等主流视频，内置防爆内存导入弹窗（可设开始时间、截取时长、目标帧率、最大宽度与帧数上限），提取后直接进入编辑器二次精修。
- **高质量量化导出**：内置纯 Rust `imagequant` 调色板量化引擎，支持调节画质（`1–100`）、最大颜色数（`16–256`）与抖动强度（`0.00–1.00`），保留透明通道，异步后台导出不卡界面，并在完成后展示 **原体积 → 导出体积** 对比。

---

## 更多实机截图

| 启动与拖放引导界面 | 高质量导出设置弹窗 |
| :---: | :---: |
| ![启动欢迎界面](docs/screenshots/home.png) | ![导出设置弹窗](docs/screenshots/export-dialog.png) |

---

## 下载与快速上手

1. 前往 **[Releases](https://github.com/lazy-jig/gif-lite/releases/latest)** 页面。
2. 按需下载：
   - **`gif-lite-v0.1.0-windows-x86_64.zip`**（完整便携压缩包，内含程序、说明文档与协议），或
   - 直接下载独立的 **`gif-lite.exe`**。
3. 双击打开 `gif-lite.exe`，把 GIF、多张图片或视频文件拖进窗口即可开始编辑。

> **关于视频导入（`ffmpeg.exe` 说明）**
> 编辑 GIF 和图片转 GIF **零外部依赖，开箱即用**。
> 为保持单文件极致轻量（~6 MB），仅在使用“导入视频”时需要本机存在 `ffmpeg.exe`。程序按以下顺序自动查找：
> 1. 在导入视频弹窗中点击 **选择 ffmpeg.exe...** 手动指定的路径（自动记住）；
> 2. 放在 `gif-lite.exe` 同目录下的 `ffmpeg.exe`；
> 3. 系统 `PATH` 中的 `ffmpeg`（可直接运行 `winget install Gyan.FFmpeg` 安装）。

> **关于 Windows SmartScreen 提示**
> 开源个人构建的可执行文件暂未购买商业代码签名，首次双击时 Windows 可能弹出安全提示，点击 **更多信息 → 仍要运行** 即可；你也可以通过 Release 附带的 `SHA256SUMS.txt` 校验文件完整性，或自行从源码编译。

---

## 快捷键一览

| 快捷键 | 功能 |
| :--- | :--- |
| `Space`（空格） | 播放 / 暂停预览 |
| `←` / `→` | 上一帧 / 下一帧 |
| `Delete` | 删除当前帧 |
| `Ctrl + Z` | 撤销 |
| `Ctrl + Y` | 重做 |
| `鼠标滚轮` | 以鼠标位置为中心缩放预览画面 |

---

## 从源码编译

需要 Rust 工具链（Edition 2024，已在 `rustc 1.100.1` / `x86_64-pc-windows-msvc` 下验证通过）：

```powershell
git clone https://github.com/lazy-jig/gif-lite.git
cd gif-lite

# 运行单元与界面测试
cargo test

# 编译优化后的单文件 Release 版本
cargo build --release
```

编译产物位于 `target\release\gif-lite.exe`。

### 技术栈
- **桌面界面**：[`eframe`](https://crates.io/crates/eframe) + [`egui`](https://crates.io/crates/egui)（OpenGL/glow 渲染，自动加载 Windows 系统微软雅黑/黑体中文字体）
- **图像与动图编解码**：[`gif`](https://crates.io/crates/gif)、[`image`](https://crates.io/crates/image)（`Lanczos3` 缩放及 PNG/JPEG/WebP/BMP）、[`imagequant`](https://crates.io/crates/imagequant)
- **系统原生弹窗**：[`rfd`](https://crates.io/crates/rfd)

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。

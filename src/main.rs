#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod codec;
mod model;
#[cfg(test)]
mod tests;
mod ui;

use egui::{FontData, FontDefinitions, FontFamily, ViewportBuilder};

fn fonts() -> std::io::Result<FontDefinitions> {
    let data = std::fs::read(r"C:\Windows\Fonts\msyh.ttc")
        .or_else(|_| std::fs::read(r"C:\Windows\Fonts\simhei.ttf"))?;
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("中文".into(), FontData::from_owned(data).into());
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.get_mut(&family).unwrap().push("中文".into());
    }
    Ok(fonts)
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1190., 800.])
            .with_min_inner_size([960., 640.])
            .with_drag_and_drop(true)
            .with_icon(ui::icon()),
        centered: true,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "gif-lite",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_fonts(fonts()?);
            ui::style(&cc.egui_ctx);
            let mut app = ui::App::default();
            let args: Vec<std::path::PathBuf> =
                std::env::args_os().skip(1).map(Into::into).collect();
            if !args.is_empty() {
                app.open(args);
            }
            Ok(Box::new(app))
        }),
    )
}

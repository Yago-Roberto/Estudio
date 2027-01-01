#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Estúdio para Windows.
mod app;
mod audio;
mod brilho;
mod editor;
mod equalizador;
mod estudio_de_som;
mod pro;
mod icones;
mod tocador;
mod trabalho;
mod video;
mod vidro;
mod visual;

use eframe::egui::ViewportBuilder;

fn main() -> eframe::Result {
    cinema::preparar();
    let marca = eframe::icon_data::from_png_bytes(include_bytes!("../icone/estudio.png")).unwrap_or_default();
    let janela = ViewportBuilder::default().with_title("Estúdio").with_app_id("estudio").with_inner_size([1280.0, 820.0]).with_min_inner_size([880.0, 600.0]).with_icon(marca);
    let opcoes = eframe::NativeOptions { viewport: janela, ..Default::default() };
    eframe::run_native("Estúdio", opcoes, Box::new(|cc| Ok(Box::new(app::App::novo(&cc.egui_ctx, std::env::args_os().nth(1).map(Into::into))))))
}

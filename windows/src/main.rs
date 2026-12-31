#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Estúdio para Windows.
mod app;
mod brilho;
mod editor;
mod pro;
mod icones;
mod tocador;
mod trabalho;
mod video;
mod vidro;
mod visual;

use eframe::egui::{IconData, ViewportBuilder};

/// O mesmo desenho do ícone do app: play com um risco de luz.
fn marca() -> IconData {
    let n = 64usize;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / n as f32 * 24.0, (y as f32 + 0.5) / n as f32 * 24.0);
            // quadrado de canto redondo
            let (dx, dy) = ((u - 12.0).abs() - 6.0, (v - 12.0).abs() - 6.0);
            let fora = dx.max(0.0).hypot(dy.max(0.0)) - 6.0;
            let segmento = |a: (f32, f32), b: (f32, f32)| {
                let (bx, by) = (b.0 - a.0, b.1 - a.1);
                let t = (((u - a.0) * bx + (v - a.1) * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
                (u - a.0 - t * bx).hypot(v - a.1 - t * by)
            };
            let play = segmento((8.5, 6.5), (8.5, 17.5)).min(segmento((8.5, 17.5), (17.5, 12.0))).min(segmento((17.5, 12.0), (8.5, 6.5)));
            let cor = if play < 0.95 {
                [255, 255, 255]
            } else if segmento((5.3, 8.5), (5.3, 15.5)) < 0.95 {
                [0x96, 0xB4, 0xFA]
            } else {
                [0x26, 0x26, 0x28]
            };
            let i = (y * n + x) * 4;
            rgba[i..i + 3].copy_from_slice(&cor);
            rgba[i + 3] = ((0.5 - fora * n as f32 / 24.0).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    IconData { rgba, width: n as u32, height: n as u32 }
}

fn main() -> eframe::Result {
    cinema::preparar();
    let janela = ViewportBuilder::default().with_title("Estúdio").with_app_id("estudio").with_inner_size([1280.0, 820.0]).with_min_inner_size([880.0, 600.0]).with_icon(marca());
    let opcoes = eframe::NativeOptions { viewport: janela, ..Default::default() };
    eframe::run_native("Estúdio", opcoes, Box::new(|cc| Ok(Box::new(app::App::novo(&cc.egui_ctx, std::env::args_os().nth(1).map(Into::into))))))
}

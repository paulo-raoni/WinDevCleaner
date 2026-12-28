//! The kit itself, with fictional figures: each scene of the ring at fixed moments, the parts as
//! they change, and rows coming in and leaving. Demonstration code: none of it is in the app.

use eframe::egui::{self, pos2, vec2, Color32, Rect, Ui};
use wdc_core::i18n::Lang;

use super::State;
use crate::ui::kit::disk::{self, Key, Pace, Ring, Scene, Slice};
use crate::ui::kit::{self, motion, Density, Icon, Palette, Text};
use wdc_app::platform::{Settings, SystemColors};

/// The moment of the images that move.
const END: f64 = 1.0;
const D: Density = Density::Regular;

pub fn states() -> Vec<State> {
    vec![
        State::canvas("scenes", [1120.0, 1150.0], 0.1, scenes),
        State::canvas("scenes-contrast", [1120.0, 1150.0], 0.1, scenes_in_contrast),
        State::canvas("parts", [1120.0, 720.0], END, chosen),
        State::canvas("parts-contrast", [1120.0, 720.0], END, chosen_in_contrast),
        State::canvas("changing", [1120.0, 540.0], END, changing),
        State::canvas("rows", [1120.0, 660.0], END, rows),
    ]
}

/// The background, the styles and the demonstration label.
fn page(ui: &mut Ui, contrast: Option<SystemColors>) -> Palette {
    kit::apply(ui, Settings { animations: true, contrast, software: false });
    let p = Palette::of(ui);
    ui.painter().rect_filled(ui.max_rect(), 0.0, p.bg);
    let corner = ui.max_rect().right_top() + vec2(-12.0, 8.0);
    text(ui, Rect::from_min_size(corner - vec2(90.0, 0.0), vec2(90.0, 20.0)), Text::Small, "demo data", p.text_3);
    p
}

fn text(ui: &mut Ui, at: Rect, style: Text, words: &str, colour: Color32) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
        ui.label(style.rich(D, words).color(colour));
    });
}

fn said(lang: Lang, en: &'static str, pt: &'static str) -> &'static str {
    match lang {
        Lang::En => en,
        Lang::PtBr => pt,
    }
}

const PARTS: [u64; 5] = [27, 14, 11, 5, 3];

fn demo(scene: Scene, slices: Vec<Slice>, parts: &[u64], held: u64, centre: &str, under: &str) -> Ring {
    Ring { parts: parts.to_vec(), slices, held, centre: centre.into(), under: under.into(), name: "demo".into(), scene, ..Default::default() }
}

fn ring_at(ui: &mut Ui, at: Rect, side: f32, data: &Ring, t: f32) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| disk::ring(ui, side, data, t));
}

fn scenes(ui: &mut Ui, lang: Lang) {
    scene_rows(ui, lang, None);
}

fn scenes_in_contrast(ui: &mut Ui, lang: Lang) {
    scene_rows(ui, lang, Some(contrast_colours()));
}

fn contrast_colours() -> SystemColors {
    SystemColors {
        window: Color32::BLACK,
        window_text: Color32::WHITE,
        highlight: Color32::from_rgb(0x1a, 0xeb, 0xff),
        highlight_text: Color32::BLACK,
        hotlight: Color32::from_rgb(0xff, 0xff, 0x00),
        gray_text: Color32::from_rgb(0x3f, 0xf2, 0x3f),
    }
}

fn scene_rows(ui: &mut Ui, lang: Lang, contrast: Option<SystemColors>) {
    let p = page(ui, contrast);
    let moved = Slice { bytes: 9, delete: false };
    let deleted = Slice { bytes: 7, delete: true };
    let gb = "16 GB";
    let rows = [
        (said(lang, "Asked (lift)", "Pedido (levanta)"), demo(Scene::Asked, vec![deleted, moved], &PARTS, 6, gb, "")),
        (said(lang, "Move", "Mover"), demo(Scene::Done, vec![moved], &PARTS, 6, "9 GB", "")),
        (said(lang, "Delete", "Excluir"), demo(Scene::Done, vec![deleted], &PARTS, 6, "7 GB", "")),
        (said(lang, "Mixed", "Misto"), demo(Scene::Done, vec![deleted, moved], &PARTS, 0, gb, "")),
        (said(lang, "Purge", "Excluir da quarentena"), demo(Scene::Purged, vec![deleted], &PARTS, 6, "7 GB", "")),
        (said(lang, "Restore", "Restaurar"), demo(Scene::Restored, vec![moved], &PARTS, 6, "9 GB", "")),
        (said(lang, "Plan alone", "Só o plano"), demo(Scene::Done, vec![deleted, moved], &[], 6, gb, "")),
    ];
    let (side, left, top) = (156.0, 130.0, 34.0);
    for (column, t) in [0.0, 0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
        let x = left + column as f32 * 196.0;
        text(ui, Rect::from_min_size(pos2(x + 60.0, 10.0), vec2(80.0, 20.0)), Text::Strong, &format!("t = {t}"), p.text_2);
        for (row, (name, data)) in rows.iter().enumerate() {
            let y = top + row as f32 * (side + 3.0);
            if column == 0 {
                text(ui, Rect::from_min_size(pos2(8.0, y + side / 2.0 - 10.0), vec2(120.0, 40.0)), Text::Strong, name, p.text);
            }
            ring_at(ui, Rect::from_min_size(pos2(x + 20.0, y), vec2(side, side)), side, data, t);
        }
    }
}

fn keyed(values: &[(u64, u64)]) -> Vec<(Key, u64)> {
    values.iter().map(|&(key, bytes)| (if key == 0 { Key::Rest } else { Key::Part(key) }, bytes)).collect()
}

/// Draws the ring `id` of a list that changes from the first of `lists` to the second `since`
/// seconds before the image is taken.
fn change(ui: &mut Ui, id: egui::Id, at: Rect, [before, after]: [&[(u64, u64)]; 2], since: f64, pace: Pace) {
    let now = ui.input(|i| i.time);
    let list = keyed(if now >= END - since - 0.0025 { after } else { before });
    let drawn = disk::parts(ui, id, &list, true, pace);
    let mut data = demo(Scene::Asked, vec![], &drawn.parts, 0, "demo", "");
    data.tones = drawn.tones;
    ring_at(ui, at, at.width(), &data, 0.0);
}

fn changing(ui: &mut Ui, lang: Lang) {
    let p = page(ui, None);
    let side = 200.0;
    let at = |column: usize, y: f32| Rect::from_min_size(pos2(20.0 + column as f32 * 220.0, y), vec2(side, side));
    let caption = |ui: &mut Ui, column: usize, y: f32, words: String| {
        text(ui, Rect::from_min_size(pos2(70.0 + column as f32 * 220.0, y), vec2(160.0, 20.0)), Text::Body, &words, p.text_2);
    };
    text(ui, Rect::from_min_size(pos2(20.0, 8.0), vec2(400.0, 24.0)), Text::Heading, said(lang, "Drill-in (0.48 s)", "Abrir pasta (0,48 s)"), p.text);
    let home = [(1, 27), (2, 14), (3, 11), (4, 5), (5, 3)];
    let inside = [(11, 12), (12, 8), (13, 4), (14, 2), (0, 1)];
    for (column, since) in [0.0, 0.06, 0.14, 0.24, 0.5].into_iter().enumerate() {
        change(ui, egui::Id::unique(("drill", column)), at(column, 36.0), [&home, &inside], since, Pace::Smooth);
        caption(ui, column, 36.0 + side, format!("{since:.2} s"));
    }
    text(ui, Rect::from_min_size(pos2(20.0, 282.0), vec2(400.0, 24.0)), Text::Heading, said(lang, "Scan, as folders are read", "Análise, pasta a pasta"), p.text);
    // Sorted by size, as a screen passes it: a new folder enters where it belongs.
    let read: [&[(u64, u64)]; 6] = [
        &[(3, 11)],
        &[(3, 11), (4, 5)],
        &[(1, 27), (3, 11), (4, 5)],
        &[(1, 27), (3, 11), (4, 5), (5, 3)],
        &[(1, 27), (2, 14), (3, 11), (4, 5), (5, 3)],
        &[(1, 27), (2, 14), (3, 11), (4, 5), (5, 3), (0, 9)],
    ];
    for column in 0..5 {
        change(ui, egui::Id::unique(("scan", column)), at(column, 310.0), [read[column], read[column + 1]], 0.08, Pace::Scan);
        caption(ui, column, 310.0 + side, format!("{} > {}", read[column].len(), read[column + 1].len()));
    }
}

const ROWS: [(Icon, &str); 7] = [
    (Icon::ChevronRight, "demo-projects"),
    (Icon::ChevronDown, "AppData"),
    (Icon::Code, "vscode-caches"),
    (Icon::Globe, "browser-cache"),
    (Icon::Puzzle, "demo-extensions"),
    (Icon::Cpu, "build-output"),
    (Icon::History, "old-installers"),
];

fn line(ui: &mut Ui, icon: Icon, name: &str) {
    let p = Palette::of(ui);
    egui::Frame::new().fill(p.card).stroke(egui::Stroke::new(1.0, p.border)).corner_radius(8.0).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (slot, _) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
            icon.paint(ui.painter(), slot.center(), 16.0, p.text_2);
            ui.label(Text::Body.rich(D, name).color(p.text));
        });
    });
}

fn rows(ui: &mut Ui, lang: Lang) {
    let p = page(ui, None);
    let now = ui.input(|i| i.time);
    let column = |ui: &mut Ui, n: usize, y: f32, inside: &mut dyn FnMut(&mut Ui)| {
        let at = Rect::from_min_size(pos2(70.0 + n as f32 * 210.0, y), vec2(180.0, 290.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
            // The list the rows are in: what slides out of it is cut at its edge.
            ui.set_clip_rect(at.expand2(vec2(20.0, 4.0)));
            inside(ui);
        });
    };
    text(ui, Rect::from_min_size(pos2(20.0, 8.0), vec2(500.0, 24.0)), Text::Heading, said(lang, "Rows coming in (enter)", "Linhas entrando (enter)"), p.text);
    for (n, since) in [0.06, 0.14, 0.26, 0.42, 0.8].into_iter().enumerate() {
        text(ui, Rect::from_min_size(pos2(70.0 + n as f32 * 210.0, 34.0), vec2(180.0, 20.0)), Text::Small, &format!("{since:.2} s"), p.text_2);
        column(ui, n, 58.0, &mut |ui| {
            if now >= END - since - 0.0025 {
                for (index, (icon, name)) in ROWS.into_iter().enumerate() {
                    motion::enter(ui, egui::Id::unique(("enter", n)), index, true, |ui| line(ui, icon, name));
                }
            }
        });
    }
    text(ui, Rect::from_min_size(pos2(20.0, 372.0), vec2(500.0, 24.0)), Text::Heading, said(lang, "A row whose act is done (leave)", "Linha cujo ato terminou (leave)"), p.text);
    for (n, since) in [0.0, 0.04, 0.1, 0.18, 0.4].into_iter().enumerate() {
        text(ui, Rect::from_min_size(pos2(70.0 + n as f32 * 210.0, 398.0), vec2(180.0, 20.0)), Text::Small, &format!("{since:.2} s"), p.text_2);
        column(ui, n, 422.0, &mut |ui| {
            for (index, (icon, name)) in ROWS.into_iter().take(4).enumerate() {
                if index == 1 && now >= END - since - 0.0025 {
                    motion::leave(ui, egui::Id::unique(("leave", n)), true, |ui| line(ui, icon, name));
                } else {
                    line(ui, icon, name);
                }
            }
        });
    }
}

/// Draws the ring `id` with its parts chosen: the part at `marked` as under the pointer, the one
/// at `focus` with the keyboard's focus.
fn choosable(ui: &mut Ui, id: &str, at: Rect, data: &Ring, t: f32, marked: Option<usize>, focus: Option<usize>) {
    let names: Vec<String> = (0..data.parts.len()).map(|n| format!("demo part {n}")).collect();
    let id = egui::Id::unique(id);
    let mut current = focus.unwrap_or(0);
    if let Some(place) = focus {
        ui.memory_mut(|m| m.request_focus(disk::part_id(id, place)));
    }
    let choices = disk::Choices { names: &names, held_name: Some("demo quarantine"), marked };
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
        disk::choose(ui, id, at.width(), data, t, choices, &mut current);
    });
}

fn chosen(ui: &mut Ui, lang: Lang) {
    chosen_rows(ui, lang, None);
}

fn chosen_in_contrast(ui: &mut Ui, lang: Lang) {
    chosen_rows(ui, lang, Some(contrast_colours()));
}

/// The number that stands for what is not read yet in the lists of a scan.
const UNREAD: u64 = u64::MAX;

fn chosen_rows(ui: &mut Ui, lang: Lang, contrast: Option<SystemColors>) {
    let p = page(ui, contrast);
    let side = 200.0;
    let at = |column: usize, row: usize| Rect::from_min_size(pos2(20.0 + column as f32 * 220.0, 56.0 + row as f32 * 224.0), vec2(side, side));
    let caption = |ui: &mut Ui, column: usize, row: usize, words: &str| {
        let cell = at(column, row);
        text(ui, Rect::from_min_size(pos2(cell.left() + 30.0, cell.top() - 22.0), vec2(190.0, 20.0)), Text::Small, words, p.text_2);
    };
    let lit = |scene, slices: Vec<Slice>, parts: &[u64], held, centre: &str| Ring {
        lit: true,
        ..demo(scene, slices, parts, held, centre, said(lang, "in quarantine", "em quarentena"))
    };
    let piece = |delete| vec![Slice { bytes: 5, delete }];
    let cells = [
        (0, 0, said(lang, "Lit, no parts", "Acesa, sem partes"), lit(Scene::Asked, vec![], &[], 16, "16 GB"), 0.0),
        (1, 0, said(lang, "Lit, nothing held", "Acesa, nada retido"), lit(Scene::Asked, vec![], &[], 0, "0 GB"), 0.0),
        (2, 0, said(lang, "Lit, with parts", "Acesa, com partes"), lit(Scene::Asked, vec![], &PARTS, 16, "16 GB"), 0.0),
        (3, 0, said(lang, "Not lit, to compare", "Apagada, para comparar"), demo(Scene::Asked, vec![], &PARTS, 16, "16 GB", ""), 0.0),
        (0, 1, said(lang, "Purge, t = 0.25", "Excluir, t = 0,25"), lit(Scene::Purged, piece(true), &[], 11, "11 GB"), 0.25),
        (1, 1, said(lang, "Purge, t = 0.6", "Excluir, t = 0,6"), lit(Scene::Purged, piece(true), &[], 11, "11 GB"), 0.6),
        (2, 1, said(lang, "Restore, t = 0.25", "Restaurar, t = 0,25"), lit(Scene::Restored, piece(false), &[], 11, "11 GB"), 0.25),
        (3, 1, said(lang, "Restore, t = 0.6", "Restaurar, t = 0,6"), lit(Scene::Restored, piece(false), &[], 11, "11 GB"), 0.6),
        (4, 1, said(lang, "Purge with parts, t = 0.3", "Excluir com partes"), lit(Scene::Purged, piece(true), &PARTS, 11, "11 GB"), 0.3),
    ];
    for (column, row, words, data, t) in cells {
        caption(ui, column, row, words);
        choosable(ui, words, at(column, row), &data, t, None, None);
    }
    let held = demo(Scene::Asked, vec![], &PARTS, 9, "60 GB", said(lang, "in use", "em uso"));
    caption(ui, 3, 2, said(lang, "Part hovered", "Parte sob o ponteiro"));
    choosable(ui, "hovered", at(3, 2), &held, 0.0, Some(2), None);
    caption(ui, 4, 2, said(lang, "Part focused", "Parte com o foco"));
    choosable(ui, "focused", at(4, 2), &held, 0.0, None, Some(0));
    caption(ui, 4, 0, said(lang, "A long line under", "Linha longa embaixo"));
    let long = demo(Scene::Asked, vec![], &PARTS, 0, "60 GB", said(lang, "in a folder with a very long name", "em uma pasta de nome muito longo"));
    choosable(ui, "long", at(4, 0), &long, 0.0, None, None);
    // A scan: early on, further on, and as it ends and the rest of the track leaves.
    let scan: [[&[(u64, u64)]; 2]; 3] = [
        [&[(UNREAD, 60)], &[(1, 14), (UNREAD, 46)]],
        [&[(1, 27), (3, 11), (UNREAD, 22)], &[(1, 27), (2, 14), (3, 11), (UNREAD, 8)]],
        [&[(1, 27), (2, 14), (3, 11), (UNREAD, 8)], &[(1, 27), (2, 14), (3, 11), (4, 5), (0, 3)]],
    ];
    let words = [said(lang, "Scan, at first", "Análise, no começo"), said(lang, "Scan, further on", "Análise, adiante"), said(lang, "Scan, ending", "Análise, terminando")];
    for (column, ([before, after], words)) in scan.into_iter().zip(words).enumerate() {
        caption(ui, column, 2, words);
        let now = ui.input(|i| i.time);
        let list: Vec<(Key, u64)> = if now >= END - 0.0825 { after } else { before }
            .iter()
            .map(|&(key, bytes)| (match key {
                0 => Key::Rest,
                UNREAD => Key::Unread,
                key => Key::Part(key),
            }, bytes))
            .collect();
        let drawn = disk::parts(ui, egui::Id::unique(("unread", column)), &list, true, Pace::Scan);
        let mut data = demo(Scene::Asked, vec![], &drawn.parts, 0, "demo", "");
        (data.tones, data.keys, data.places) = (drawn.tones, drawn.keys, drawn.places);
        choosable(ui, words, at(column, 2), &data, 0.0, None, None);
    }
}

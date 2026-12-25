//! One clock per transition. Where motion is not allowed the final state is drawn at once and no
//! frame is asked for.

use eframe::egui;

/// How far the transition `id` of `secs` seconds has gone, from 0 to 1, eased out. It starts
/// when first asked about. A transition that was once drawn without motion stays finished.
pub fn progress(ui: &egui::Ui, id: egui::Id, allowed: bool, secs: f64) -> f32 {
    let now = ui.input(|i| i.time);
    let start = ui.data_mut(|d| {
        let start = d.get_temp_mut_or_insert_with(id, || now);
        if !allowed {
            *start = f64::NEG_INFINITY;
        }
        *start
    });
    let t = ((now - start) / secs).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    1.0 - (1.0 - t).powi(3)
}

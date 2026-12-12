//! Free iso (#30653): a base view tumbled by dragging it on the sheet, the way the model orbits,
//! then locked. While it tumbles nothing is written: the view's new lines are worked out beside the
//! window and drawn in its place. Lock writes the direction the drag left (a looking direction, not
//! a named corner) through `drawing.view.edit`, one undo step, and the views projected from it
//! redraw; the view stays where it is on the sheet.

use egui::{Color32, Painter};
use serde_json::json;
use solidcraft_engine::doc::drawing::{Drawing, view::ViewKind};
use solidcraft_engine::doc::drawing_view::ViewDirection;
use solidcraft_engine::doc::ids::encode;
use solidcraft_engine::drawing_scene::SheetObject;
use solidcraft_engine::geom::paper::ObjectKind;

use super::placement::Preview;
use crate::SolveApp;
use crate::drawing_sheet_page::OnScreen;

/// Radians a view turns for each point the pointer moves: the 3D view's orbit rate
/// (`Camera::orbit`), so a drag tumbles a drawing view as far as it orbits the model.
const RADIANS_PER_POINT: f64 = 0.008;

pub(crate) struct Tumble {
    /// The session and drawing it belongs to: another one ends it.
    owner: (u64, u64),
    view: u64,
    /// The view's direction when the tumble started, which Cancel keeps.
    start: ViewDirection,
    /// Where the drags have turned it so far.
    now: ViewDirection,
    preview: Preview,
}

/// Starts tumbling base view `view` of the open drawing from its saved direction. Nothing is
/// written until [`lock`].
pub(super) fn start(app: &mut SolveApp, view: u64) -> bool {
    let Ok(drawing) = app.session.drawing("drawing.view.edit") else { return false };
    let Some(ViewKind::Base { view: direction, .. }) = drawing.view(view).map(|v| &v.kind) else { return false };
    let direction = *direction;
    let owner = (app.session.uid, drawing.id);
    app.drawing_workspace.tumble = Some(Tumble { owner, view, start: direction, now: direction, preview: Preview::following() });
    true
}

/// The view being tumbled in the open drawing, if any.
pub(crate) fn tumbling(app: &SolveApp) -> Option<u64> {
    let tumble = app.drawing_workspace.tumble.as_ref()?;
    let drawing = app.session.drawing("drawing.inspect").ok()?;
    (tumble.owner == (app.session.uid, drawing.id) && drawing.view(tumble.view).is_some()).then_some(tumble.view)
}

/// The direction the drags have turned `view` to, while it tumbles.
pub(super) fn direction(app: &SolveApp, view: u64) -> Option<ViewDirection> {
    app.drawing_workspace.tumble.as_ref().filter(|tumble| tumble.view == view).map(|tumble| tumble.now)
}

/// Turns the tumbling view by a pointer move of `dx`, `dy` points (y down), as the model orbits.
pub(crate) fn drag(app: &mut SolveApp, dx: f32, dy: f32) {
    let Some(tumble) = app.drawing_workspace.tumble.as_mut() else { return };
    if let Some(next) = tumble.now.orbited(f64::from(dx) * RADIANS_PER_POINT, f64::from(dy) * RADIANS_PER_POINT) {
        tumble.now = next;
    }
}

/// Writes the tumbled direction to the view, one undo step, and ends the tumble. Nothing is
/// written when the drags left it where it started. False when the edit was refused.
pub(super) fn lock(app: &mut SolveApp) -> bool {
    let Some(tumble) = app.drawing_workspace.tumble.take() else { return true };
    if tumble.now == tumble.start || tumbling_owner(app) != Some(tumble.owner) {
        return true;
    }
    match app.run("drawing.view.edit", json!({"view": encode(tumble.view), "set": {"view": tumble.now}})) {
        Ok(_) => true,
        Err(error) => {
            app.set_status(error, true);
            false
        }
    }
}

/// Ends the tumble and leaves the view as it was saved.
pub(crate) fn cancel(app: &mut SolveApp) -> bool {
    app.drawing_workspace.tumble.take().is_some()
}

fn tumbling_owner(app: &SolveApp) -> Option<(u64, u64)> {
    Some((app.session.uid, app.session.drawing("drawing.inspect").ok()?.id))
}

/// Draws the tumbling view as the drags have turned it: the paper is cleared over the view as it is
/// saved, and its lines worked out for the new direction are drawn at its centre in `ink`.
pub(crate) fn paint(app: &mut SolveApp, painter: &Painter, at: OnScreen, drawing: &Drawing, objects: &[SheetObject], paper: Color32, ink: Color32) {
    let Some(view) = tumbling(app) else {
        app.drawing_workspace.tumble = None;
        return;
    };
    let Ok(centre) = drawing.view_centre(view) else { return };
    let Ok(settings) = drawing.resolve_view(view) else { return };
    let Some(tumble) = app.drawing_workspace.tumble.as_mut() else { return };
    let mut request = json!({
        "view": tumble.now,
        "scale": settings.scale.value.to_string(),
        "visual_style": settings.visual_style.value,
        "tangent_edges": settings.tangent_edges.value,
    });
    if let Some(paths) = &settings.occurrences.value {
        request["source"] = json!({"occurrences": paths.to_vec()});
    }
    let mut preview = std::mem::take(&mut tumble.preview);
    preview.update(app, painter.ctx(), request);
    for object in objects.iter().filter(|object| object.object == view && object.kind == ObjectKind::View) {
        let bounds = object.boundary_mm.unwrap_or(object.bounds_mm);
        let corners = [at.screen(bounds.min), at.screen(bounds.max)];
        painter.rect_filled(egui::Rect::from_two_pos(corners[0], corners[1]), 0.0, paper);
    }
    if let Some(marks) = preview.marks() {
        at.paint_preview(painter, marks, centre, ink);
    }
    if let Some(tumble) = app.drawing_workspace.tumble.as_mut() {
        tumble.preview = preview;
    }
}

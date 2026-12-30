//! Finds text that a user could not read, from what a frame really painted.

use egui::epaint::{ClippedShape, Shape, TextShape};
use egui::Rect;
use egui_kittest::Harness;

#[derive(Debug, Clone)]
struct PaintedText {
    text: String,
    rect: Rect,
    clip: Rect,
    shortened: bool,
}

fn collect(shape: &Shape, clip: Rect, out: &mut Vec<PaintedText>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, out)),
        Shape::Text(TextShape { pos, galley, angle, .. }) if *angle == 0.0 && !galley.text().trim().is_empty() => {
            // Row by row: the first line of wrapped text starts after whatever stands before it.
            for row in &galley.rows {
                let bounds = row.visuals.mesh_bounds;
                if bounds.is_positive() {
                    let rect = bounds.translate(pos.to_vec2() + row.pos.to_vec2());
                    out.push(PaintedText { text: galley.text().to_owned(), rect, clip, shortened: galley.elided });
                }
            }
        }
        _ => {}
    }
}

fn painted_text(shapes: &[ClippedShape]) -> Vec<PaintedText> {
    let mut texts = Vec::new();
    for ClippedShape { clip_rect, shape, .. } in shapes {
        collect(shape, *clip_rect, &mut texts);
    }
    texts
}

/// Differences below this are anti-aliasing and glyph overhang.
const TOLERANCE: f32 = 1.5;

/// Every problem with the text of the last frame. `may_be_cut` names texts in fields that scroll sideways.
pub fn text_problems<State>(harness: &Harness<'_, State>, may_be_cut: &[&str]) -> Vec<String> {
    let screen = harness.ctx.content_rect();
    let texts = painted_text(&harness.output().shapes);
    let mut problems = Vec::new();
    // What a scroll area hides below or above is reachable, so only what shows is compared.
    let visible: Vec<_> = texts.iter().filter(|t| t.rect.intersects(t.clip) && t.rect.intersects(screen)).collect();
    for t in &visible {
        if may_be_cut.iter().any(|allowed| t.text.contains(allowed)) {
            continue;
        }
        let room = t.clip.intersect(screen).expand(TOLERANCE);
        if t.rect.left() < room.left() || t.rect.right() > room.right() {
            problems.push(format!("cut off at the side: {:?} {:?} in {:?}", t.text, t.rect, t.clip));
        }
        if t.shortened {
            problems.push(format!("shortened: {:?}", t.text));
        }
    }
    for (i, a) in visible.iter().enumerate() {
        for b in &visible[i + 1..] {
            let shared = a.rect.intersect(a.clip).intersect(b.rect.intersect(b.clip));
            // Bold text is painted twice.
            if a.text != b.text && shared.width() > TOLERANCE && shared.height() > TOLERANCE {
                problems.push(format!("overlap: {:?} {:?} and {:?} {:?}", a.text, a.rect, b.text, b.rect));
            }
        }
    }
    problems
}

/// Texts painted in the last frame, for looking something up.
pub fn texts<State>(harness: &Harness<'_, State>) -> Vec<String> {
    painted_text(&harness.output().shapes).into_iter().map(|t| t.text).collect()
}

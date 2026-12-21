use std::cell::RefCell;
use std::rc::Rc;

use tiny_skia::Pixmap;

use super::*;
use crate::badge::{RunModeBadge, BADGE_HEIGHT};
use crate::i18n::I18n;
use crate::theme::{Rgba, ThemeRegistry};

fn prediction(x: i32, z: i32, weight: f64) -> PredictionView {
    PredictionView {
        chunk_x: x,
        chunk_z: z,
        weight,
        overworld_distance: 1234,
        player_in_nether: false,
        travel_angle: -123.456,
        travel_angle_diff: 12.34,
    }
}

fn sample_view(main: MainContent) -> OverlayView {
    let registry = ThemeRegistry::load("a", "");
    OverlayView {
        theme: registry.get(1).clone(),
        options: ViewOptions::default(),
        title: "Ninjabrain Bot ".to_owned(),
        version_text: "v1.5.2".to_owned(),
        locked: false,
        main,
        messages: vec![
            InformationMessage {
                severity: Severity::Warning,
                message: "Mismeasure: the last throw is far from the others, so it was probably misread".to_owned(),
            },
            InformationMessage { severity: Severity::Info, message: "Nothing to see".to_owned() },
        ],
        throws: vec![
            ThrowRow {
                x: 12.5,
                z: -300.25,
                angle_without_correction: -45.12,
                correction: Correction::Increments(2),
                error: Some(0.012),
                kind: ThrowKind::Normal,
                status: ThrowStatus::Normal,
                zoomed: true,
            },
            ThrowRow {
                x: 1.0,
                z: 2.0,
                angle_without_correction: 10.0,
                correction: Correction::None,
                error: Some(-0.4),
                kind: ThrowKind::Boat,
                status: ThrowStatus::Normal,
                zoomed: false,
            },
        ],
        divine_fossil: None,
        badge: RunModeBadge::new(false, "1.5.2", "dev"),
    }
}

fn triangulation() -> MainContent {
    MainContent::Triangulation(vec![
        prediction(10, -20, 0.912),
        prediction(11, -20, 0.05),
        prediction(-3, 4, 0.02),
        prediction(5, 5, 0.01),
        prediction(6, 6, 0.005),
    ])
}

fn pixel(p: &Pixmap, x: u32, y: u32) -> Rgba {
    let c = p.pixel(x, y).unwrap().demultiply();
    Rgba { r: c.red(), g: c.green(), b: c.blue(), a: c.alpha() }
}

fn renderer() -> Renderer {
    Renderer::new(I18n::english())
}

#[test]
fn frame_size_follows_java_layout() {
    let r = renderer();
    let mut view = sample_view(triangulation());
    // small: width 320 + angle column 100 in the detailed view
    let (w, h) = r.frame_size(&view);
    assert_eq!(w, 420);
    // title 15 + 12 + 1, main 6 * (6 + 14), button panel 24, throw header + 3 rows of 12 + 4
    let base = 28 + 6 * 20 + 24 + 4 * 16;
    assert!(h as i32 > base, "messages add height: {h} vs {base}");
    view.messages.clear();
    assert_eq!(r.frame_size(&view), (420, base as u32));
    view.options.show_angle_updates = false;
    assert_eq!(r.frame_size(&view).0, 320);
    view.options.detailed = false;
    view.options.show_angle_updates = true;
    // basic view: four labels of (6 + 14) with 2 px gaps, no angle column
    assert_eq!(r.frame_size(&view), (320, (28 + 4 * 20 + 3 * 2 + 24 + 4 * 16) as u32));
    view.divine_fossil = Some(3);
    assert_eq!(
        r.frame_size(&view).1,
        (28 + 4 * 20 + 3 * 2 + 24 + 4 * 16) as u32,
        "the fossil row replaces one empty throw row"
    );
    view.throws = vec![view.throws[0].clone(); 5];
    assert_eq!(r.frame_size(&view).1, (28 + 4 * 20 + 3 * 2 + 24 + (1 + 1 + 5) * 16) as u32);
}

#[test]
fn larger_sizes_scale_the_window() {
    let r = renderer();
    let mut view = sample_view(triangulation());
    view.options.size = SizeSetting::Large;
    assert_eq!(r.frame_size(&view).0, 570 + 160);
}

#[test]
fn render_matches_frame_size_and_uses_theme_colors() {
    let r = renderer();
    let view = sample_view(triangulation());
    let image = r.render(&view);
    let (w, h) = r.frame_size(&view);
    assert_eq!((image.width(), image.height()), (w, h + BADGE_HEIGHT as u32));
    let t = &view.theme;
    assert_eq!(pixel(&image, 1, 1), t.strongest, "title bar");
    // header row of the detailed table
    assert_eq!(pixel(&image, 1, 28 + 1), t.strong);
    // first prediction row
    assert_eq!(pixel(&image, 1, 28 + 20 + 1), t.slightly_weak);
    assert_eq!(pixel(&image, 1, h - 1), t.divider, "last throw row border");
    assert!((0..w).all(|x| pixel(&image, x, 0).a == 255));
}

fn count_distinct(p: &Pixmap) -> usize {
    let mut seen = std::collections::HashSet::new();
    for y in 0..p.height() {
        for x in 0..p.width() {
            seen.insert(
                p.pixel(x, y).unwrap().red() as u32
                    | (p.pixel(x, y).unwrap().green() as u32) << 8
                    | (p.pixel(x, y).unwrap().blue() as u32) << 16,
            );
        }
    }
    seen.len()
}

#[test]
fn every_main_content_renders_text() {
    let r = renderer();
    let contents = vec![
        triangulation(),
        MainContent::Failed { too_far: false },
        MainContent::Blind(BlindView {
            x: 1200.0,
            z: -300.0,
            evaluation_key: "blind_good_highroll".to_owned(),
            evaluation_value: 0.7,
            excellent: false,
            highroll_threshold: 30.0,
            highroll_probability: 0.1,
            optimal_highroll_probability: 0.2,
            improve_direction: 1.0,
            improve_distance: 123.0,
        }),
        MainContent::Divine(DivineView {
            fossil_x: 7,
            safe: vec![(1, 2), (3, 4), (5, 6)],
            highroll: vec![(7, 8), (9, 10), (11, 12)],
        }),
        MainContent::AllAdvancements(vec![AllAdvancementsRow {
            name: "Stronghold".into(),
            cells: vec!["(1, 2)".into(), "(0, 0)".into(), "12.3".into()],
        }]),
    ];
    for content in contents {
        let mut view = sample_view(content.clone());
        view.options.detailed = false;
        let basic = r.render(&view);
        view.options.detailed = true;
        let detailed = r.render(&view);
        for image in [&basic, &detailed] {
            assert!(count_distinct(image) > 6, "{content:?} rendered flat");
        }
    }
}

#[test]
fn text_changes_pixels() {
    let r = renderer();
    let mut a = sample_view(triangulation());
    a.options.detailed = false;
    let mut b = a.clone();
    if let MainContent::Triangulation(p) = &mut b.main {
        p[0].chunk_x = 99;
    }
    assert_ne!(r.render(&a).data(), r.render(&b).data());
}

#[test]
fn color_coded_negative_coords_use_the_negative_color() {
    let r = renderer();
    let mut view = sample_view(MainContent::Triangulation(vec![prediction(-10, -20, 0.9)]));
    view.options.detailed = false;
    view.options.color_code_negative_coords = true;
    let image = r.render(&view);
    let negative = view.theme.negative;
    let found = (0..image.height()).any(|y| (0..image.width()).any(|x| pixel(&image, x, y) == negative));
    assert!(found, "no pixel in the negative colour");
    view.options.color_code_negative_coords = false;
    let image = r.render(&view);
    let found = (0..image.height()).any(|y| (0..image.width()).any(|x| pixel(&image, x, y) == negative));
    assert!(!found);
}

#[test]
fn blank_is_transparent_and_same_size() {
    let r = renderer();
    let view = sample_view(triangulation());
    let blank = r.blank(&view);
    assert_eq!((blank.width(), blank.height()), r.image_size(&view));
    let window_bytes = (r.frame_size(&view).0 * r.frame_size(&view).1 * 4) as usize;
    assert!(blank.data()[..window_bytes].iter().all(|b| *b == 0));
}

fn badge_strip_has(image: &Pixmap, r: &Renderer, view: &OverlayView, color: Rgba) -> bool {
    let (w, h) = r.frame_size(view);
    (h..h + BADGE_HEIGHT as u32).all(|y| pixel(image, 0, y) == color && pixel(image, w - 1, y) == color)
}

#[test]
fn the_badge_is_drawn_on_every_image_and_ignores_the_theme() {
    let r = renderer();
    for verified in [false, true] {
        let mut view = sample_view(triangulation());
        view.badge = RunModeBadge::new(verified, "0.1.0", "abc1234");
        let (background, _) = view.badge.colors();
        let registry = ThemeRegistry::load("a", "");
        for uid in [1, 2, 3] {
            view.theme = registry.get(uid).clone();
            for image in
                [r.render(&view), r.blank(&view), r.render(&OverlayView { main: MainContent::Idle, ..view.clone() })]
            {
                assert!(badge_strip_has(&image, &r, &view, background), "verified {verified}, theme {uid}");
                let (w, h) = r.frame_size(&view);
                let strip = (h..h + BADGE_HEIGHT as u32).flat_map(|y| (0..w).map(move |x| (x, y)));
                assert!(strip.into_iter().any(|(x, y)| pixel(&image, x, y) != background), "the text is drawn");
            }
        }
    }
}

#[test]
fn the_verified_and_practice_badges_differ() {
    let r = renderer();
    let mut view = sample_view(triangulation());
    let practice = r.blank(&view);
    view.badge.verified = true;
    let verified = r.blank(&view);
    assert_ne!(practice.data(), verified.data());
}

// ---- controller ----

#[derive(Clone, Default)]
struct Recorder {
    events: Rc<RefCell<Vec<Event>>>,
}

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Write { blank: bool },
    Delete,
}

impl ImageWriter for Recorder {
    fn write(&mut self, image: &Pixmap) {
        // Blank means the window part is transparent; the badge strip below it is always drawn.
        let window_rows = image.height() as usize - BADGE_HEIGHT as usize;
        let window = &image.data()[..window_rows * image.width() as usize * 4];
        let blank = window.iter().all(|b| *b == 0);
        self.events.borrow_mut().push(Event::Write { blank });
    }
    fn delete(&mut self) {
        self.events.borrow_mut().push(Event::Delete);
    }
}

impl Recorder {
    fn take(&self) -> Vec<Event> {
        std::mem::take(&mut *self.events.borrow_mut())
    }
}

fn settings() -> OverlaySettings {
    OverlaySettings { enabled: true, ..Default::default() }
}

fn live() -> OverlayView {
    sample_view(triangulation())
}

fn idle() -> OverlayView {
    sample_view(MainContent::Idle)
}

#[test]
fn controller_draws_on_construction_and_throttles() {
    let recorder = Recorder::default();
    let mut c = OverlayController::new(recorder.clone(), renderer(), settings(), 1000, &mut live);
    assert_eq!(recorder.take(), [Event::Write { blank: false }]);

    c.mark_changed(1050, &mut live);
    assert!(recorder.take().is_empty(), "within the minimum delay");
    c.tick(1100, &mut live);
    assert!(recorder.take().is_empty(), "scheduled for 10 ms after the delay has elapsed");
    c.tick(1160, &mut live);
    assert_eq!(recorder.take(), [Event::Write { blank: false }]);

    c.mark_changed(1300, &mut live);
    assert_eq!(recorder.take(), [Event::Write { blank: false }]);
}

#[test]
fn only_the_latest_pending_draw_runs() {
    let recorder = Recorder::default();
    let mut c = OverlayController::new(recorder.clone(), renderer(), settings(), 0, &mut live);
    recorder.take();
    for t in [10, 20, 30] {
        c.mark_changed(t, &mut live);
    }
    c.tick(500, &mut live);
    assert_eq!(recorder.take().len(), 1);
    c.tick(900, &mut live);
    assert!(recorder.take().is_empty());
}

#[test]
fn idle_and_locked_views_write_a_blank_image() {
    let recorder = Recorder::default();
    let mut c = OverlayController::new(recorder.clone(), renderer(), settings(), 0, &mut idle);
    assert_eq!(recorder.take(), [Event::Write { blank: true }]);

    let mut locked = || OverlayView { locked: true, ..live() };
    c.mark_changed(1000, &mut locked);
    assert_eq!(recorder.take(), [Event::Write { blank: false }], "locked is shown unless hide-when-locked is set");
    c.set_settings(OverlaySettings { hide_when_locked: true, ..settings() }, 2000, &mut locked);
    assert_eq!(recorder.take(), [Event::Write { blank: true }]);
}

#[test]
fn an_idle_view_is_drawn_when_hiding_when_idle_is_off() {
    let recorder = Recorder::default();
    let off = OverlaySettings { hide_when_idle: false, ..settings() };
    let mut c = OverlayController::new(recorder.clone(), renderer(), off, 0, &mut idle);
    assert_eq!(recorder.take(), [Event::Write { blank: false }]);
    c.set_settings(settings(), 1000, &mut idle);
    assert_eq!(recorder.take(), [Event::Write { blank: true }], "turning it on redraws");
}

#[test]
fn auto_hide_clears_after_the_delay_once() {
    let recorder = Recorder::default();
    let s = OverlaySettings { auto_hide: true, hide_delay_secs: 5.0, ..settings() };
    let mut c = OverlayController::new(recorder.clone(), renderer(), s, 0, &mut live);
    recorder.take();
    c.tick(4999, &mut live);
    assert!(recorder.take().is_empty());
    c.tick(5000, &mut live);
    assert_eq!(recorder.take(), [Event::Write { blank: true }]);
    c.tick(20_000, &mut live);
    assert!(recorder.take().is_empty(), "the clear timer stops with auto-hide");

    c.mark_changed(30_000, &mut live);
    recorder.take();
    c.mark_changed(33_000, &mut live);
    recorder.take();
    c.tick(37_999, &mut live);
    assert!(recorder.take().is_empty(), "each draw restarts the hide timer");
    c.tick(38_000, &mut live);
    assert_eq!(recorder.take(), [Event::Write { blank: true }]);
}

#[test]
fn without_auto_hide_nothing_is_cleared() {
    let recorder = Recorder::default();
    let mut c = OverlayController::new(recorder.clone(), renderer(), settings(), 0, &mut live);
    recorder.take();
    c.tick(1_000_000, &mut live);
    assert!(recorder.take().is_empty());
}

#[test]
fn disabling_deletes_and_enabling_redraws() {
    let recorder = Recorder::default();
    let mut c = OverlayController::new(recorder.clone(), renderer(), OverlaySettings::default(), 0, &mut live);
    assert!(recorder.take().is_empty(), "disabled overlays write nothing");
    c.mark_changed(1000, &mut live);
    assert!(recorder.take().is_empty());
    c.set_settings(settings(), 2000, &mut live);
    assert_eq!(recorder.take(), [Event::Write { blank: false }]);
    c.set_settings(OverlaySettings { enabled: false, ..settings() }, 3000, &mut live);
    assert_eq!(recorder.take(), [Event::Delete]);
}

#[test]
fn dispose_leaves_a_transparent_image() {
    let recorder = Recorder::default();
    let c = OverlayController::new(recorder.clone(), renderer(), settings(), 0, &mut live);
    recorder.take();
    c.dispose(10, &mut live);
    assert_eq!(recorder.take(), [Event::Write { blank: true }]);
}

#[test]
fn png_writer_writes_and_deletes_the_file() {
    let dir = std::env::temp_dir().join(format!("oxeye-overlay-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(OVERLAY_FILE_NAME);
    let mut writer = PngFileWriter::at(path.clone());
    let r = renderer();
    let view = sample_view(triangulation());
    writer.write(&r.render(&view));
    let decoded = Pixmap::load_png(&path).unwrap();
    assert_eq!((decoded.width(), decoded.height()), r.image_size(&view));
    writer.write(&r.blank(&view));
    let blank = Pixmap::load_png(&path).unwrap();
    assert_eq!(pixel(&blank, 1, 1).a, 0, "the window part is transparent");
    writer.delete();
    assert!(!path.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn default_location_is_tmpdir_nb_overlay_png() {
    assert_eq!(overlay_path(), std::env::temp_dir().join("nb-overlay.png"));
    assert_eq!(PngFileWriter::new().path(), overlay_path());
}

/// Writes sample images when `OXEYE_OVERLAY_DUMP` names a directory; handy for looking at the renderer.
#[test]
fn dump_samples_for_manual_inspection() {
    let Ok(dir) = std::env::var("OXEYE_OVERLAY_DUMP") else { return };
    let r = renderer();
    let mut view = sample_view(triangulation());
    view.locked = true;
    view.options.color_code_negative_coords = true;
    view.options.show_angle_errors = true;
    r.render(&view).save_png(format!("{dir}/detailed.png")).unwrap();
    view.options.detailed = false;
    r.render(&view).save_png(format!("{dir}/basic.png")).unwrap();
    view.options.size = SizeSetting::Medium;
    view.divine_fossil = Some(5);
    r.render(&view).save_png(format!("{dir}/basic_medium.png")).unwrap();
    view.badge.verified = true;
    r.render(&view).save_png(format!("{dir}/verified.png")).unwrap();
    r.blank(&view).save_png(format!("{dir}/verified_blank.png")).unwrap();
}

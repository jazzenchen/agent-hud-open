//! Four windows side by side, each one step from the window that drew its
//! glass (a plain see-through Tauri window, glass under a blank page), so
//! the step that loses the glass is the one whose window stops blurring:
//!   1  the plain window, as it was
//!   2  the plain window built hidden and shown afterwards
//!   3  the plain window built as Statistics is (appearance::build: the
//!      startup script, an opaque ground first, built hidden)
//!   4  the plain window with Agent HUD's own page, empty and clear
//!   5  the plain window with its page inside the glass's content view
//!      rather than beside it (a Mac's question)
//!   6  the plain window with Statistics' look: clear glass, and the page
//!      laying 35% of a dark ground over it (65% transparency)
use tauri::{WebviewUrl, WebviewWindowBuilder};

use super::{host, LabOptions};

const WIDTH: f64 = 340.;
const HEIGHT: f64 = 240.;

#[derive(Clone, Copy)]
enum Step {
    Plain,
    Hidden,
    Built,
    OwnPage,
    Nested,
    Recipe,
}

const STEPS: [(Step, &str, &str); 6] = [
    (Step::Plain, "glass-lab-1", "1  Plain (as before)"),
    (Step::Hidden, "glass-lab-2", "2  Built hidden, then shown"),
    (Step::Built, "glass-lab-3", "3  Built as Statistics is"),
    (Step::OwnPage, "glass-lab-4", "4  Agent HUD's own page"),
    (Step::Nested, "glass-lab-5", "5  Page inside the glass"),
    (
        Step::Recipe,
        "glass-lab-6",
        "6  Statistics' look: clear + 35% ground",
    ),
];

fn glass(style: isize) -> LabOptions {
    LabOptions {
        kind: host::COMPARED_GLASS.into(),
        style,
        material: 0,
        blending: 0,
        dark: Some(true),
        radius: 0.,
        tint: None,
        inset: 0.,
        opaque: false,
        hide_web_backdrops: false,
    }
}

/// The text a blank page shows (which window this is), over `ground`.
fn page(title: &str, ground: &str) -> String {
    format!(
        "document.documentElement.style.background={ground:?};\
         document.body.style.cssText='margin:0;background:transparent;font:600 15px -apple-system,Segoe UI;color:#fff;text-shadow:0 1px 2px #000;padding:16px';\
         document.body.textContent={title:?};"
    )
}

pub(super) fn open(app: &tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    for (index, (step, label, title)) in STEPS.into_iter().enumerate() {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.destroy();
        }
        let url = match step {
            Step::OwnPage => WebviewUrl::App("index.html?window=glass-lab-bare".into()),
            _ => WebviewUrl::External("about:blank".parse().map_err(|e| format!("{e}"))?),
        };
        let builder = WebviewWindowBuilder::new(app, label, url)
            .title(title)
            .inner_size(WIDTH, HEIGHT)
            .position(
                60. + (index % 3) as f64 * (WIDTH + 16.),
                120. + (index / 3) as f64 * (HEIGHT + 60.),
            );
        let window = match step {
            Step::Plain | Step::OwnPage | Step::Nested | Step::Recipe => builder
                .transparent(true)
                .build()
                .map_err(|e| e.to_string())?,
            Step::Hidden => {
                let window = builder
                    .transparent(true)
                    .visible(false)
                    .build()
                    .map_err(|e| e.to_string())?;
                window.show().map_err(|e| e.to_string())?;
                window
            }
            Step::Built => {
                let window = crate::appearance::build(app, crate::shell::see_through(builder))?;
                window.show().map_err(|e| e.to_string())?;
                window
            }
        };
        window
            .set_background_color(Some(tauri::window::Color(0, 0, 0, 0)))
            .map_err(|e| e.to_string())?;
        if matches!(step, Step::Nested) {
            host::nest(&window)?;
        } else {
            host::apply(
                &window,
                glass(if matches!(step, Step::Recipe) { 1 } else { 0 }),
            )?;
        }
        if !matches!(step, Step::OwnPage) {
            let ground = if matches!(step, Step::Recipe) {
                "rgba(40,40,40,0.35)"
            } else {
                "transparent"
            };
            let text = page(title, ground);
            let later = window.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(600));
                let _ = later.eval(&text);
            });
        }
    }
    Ok(())
}

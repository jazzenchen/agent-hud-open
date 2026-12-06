//! Comparison windows: plain see-through Tauri windows with glass under a
//! blank page, each one step from the window that drew its glass, so the
//! step that loses it is the one whose window stops blurring.
//!
//! The first round (12-07) found every one of these blurring: built hidden,
//! built as Statistics is, Agent HUD's own page, the page inside the glass,
//! and Statistics' clear glass under a 35% dark ground. Each laid its glass
//! as its window was made. Statistics, the HUD and the lab lay theirs once
//! the window is on screen, so this round asks whether that is the step:
//!   A  glass laid as the window is made (the first round's window)
//!   B  glass laid 3 s after the window is shown
//!   C  as B, then the window ordered out and back in
//!   D  glass laid hidden as the window is made, shown after 3 s
//!   E  glass laid 1 x 1 as the window is made, grown to the window after 3 s
//!   F  glass laid as the window is made, under the lab's whole page
use std::time::Duration;

use tauri::{WebviewUrl, WebviewWindowBuilder};

use super::{host, LabOptions};

const WIDTH: f64 = 340.;
const HEIGHT: f64 = 240.;
const LATER: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    AtMaking,
    Later,
    LaterReordered,
    HiddenThenShown,
    SmallThenGrown,
    WholePage,
}

const STEPS: [(Step, &str, &str); 6] = [
    (
        Step::AtMaking,
        "glass-lab-a",
        "A  Glass laid as the window is made",
    ),
    (
        Step::Later,
        "glass-lab-b",
        "B  Glass laid 3 s after showing",
    ),
    (
        Step::LaterReordered,
        "glass-lab-c",
        "C  As B, then the window reordered",
    ),
    (
        Step::HiddenThenShown,
        "glass-lab-d",
        "D  Glass laid hidden, shown after 3 s",
    ),
    (
        Step::SmallThenGrown,
        "glass-lab-e",
        "E  Glass laid 1×1, grown after 3 s",
    ),
    (Step::WholePage, "glass-lab-f", "F  The lab's whole page"),
];

fn glass() -> LabOptions {
    LabOptions {
        kind: host::COMPARED_GLASS.into(),
        style: 0,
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

/// The text a blank page shows: which window this is.
fn page(title: &str) -> String {
    format!(
        "document.documentElement.style.background='transparent';\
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
        let url = if step == Step::WholePage {
            WebviewUrl::App("index.html?window=glass-lab".into())
        } else {
            WebviewUrl::External("about:blank".parse().map_err(|e| format!("{e}"))?)
        };
        let window = WebviewWindowBuilder::new(app, label, url)
            .title(title)
            .inner_size(WIDTH, HEIGHT)
            .position(
                60. + (index % 3) as f64 * (WIDTH + 16.),
                120. + (index / 3) as f64 * (HEIGHT + 60.),
            )
            .transparent(true)
            .build()
            .map_err(|e| e.to_string())?;
        window
            .set_background_color(Some(tauri::window::Color(0, 0, 0, 0)))
            .map_err(|e| e.to_string())?;
        match step {
            Step::AtMaking | Step::WholePage => host::apply(&window, glass()).map(drop)?,
            Step::Later | Step::LaterReordered => {}
            Step::HiddenThenShown => {
                host::apply(&window, glass())?;
                host::glass_hidden(&window, true)?;
            }
            Step::SmallThenGrown => {
                host::apply(&window, glass())?;
                host::glass_size(&window, false)?;
            }
        }
        let later = window.clone();
        std::thread::spawn(move || {
            std::thread::sleep(LATER);
            let done = match step {
                Step::Later => host::apply(&later, glass()).map(drop),
                Step::LaterReordered => host::apply(&later, glass())
                    .map(drop)
                    .and_then(|()| host::reorder(&later)),
                Step::HiddenThenShown => host::glass_hidden(&later, false),
                Step::SmallThenGrown => host::glass_size(&later, true),
                Step::AtMaking | Step::WholePage => Ok(()),
            };
            if let Err(error) = done {
                eprintln!("Agent HUD glass lab: {error}");
            }
        });
        if step != Step::WholePage {
            let text = page(title);
            let shown = window.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(600));
                let _ = shown.eval(&text);
            });
        }
    }
    Ok(())
}

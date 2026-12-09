//! Internal Linux desktop backend selection.
#[cfg(feature = "x11")]
mod x11;

#[cfg(feature = "x11")]
pub(crate) use x11::{
    capture_screen_portion, location, move_to, scale, scroll, size, toggle_button, toggle_key,
};

/// Run the test under Xvfb, returning false in the child that runs its assertions.
#[cfg(all(test, feature = "x11"))]
pub(crate) fn run_x11_test(test: &str) -> bool {
    if std::env::var("AUTOPILOT_XVFB_TEST").as_deref() == Ok(test) {
        return false;
    }
    // Older xvfb-run wrappers can pick the same display for concurrent launches.
    static XVFB: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = XVFB.lock().unwrap_or_else(|error| error.into_inner());
    let output = std::process::Command::new("xvfb-run")
        .arg("-a")
        .arg(std::env::current_exe().expect("Could not find the test executable"))
        .args(["--exact", test, "--include-ignored", "--nocapture"])
        .env("AUTOPILOT_XVFB_TEST", test)
        .output()
        .expect("Linux desktop tests require xvfb-run; install Xvfb and xauth");
    assert!(
        output.status.success(),
        "Xvfb test {test} failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    true
}

// Image processing remains usable without a desktop backend. Display operations
// retain the existing API and fail explicitly when no backend was compiled.
#[cfg(not(feature = "x11"))]
mod disabled {
    use crate::bitmap::Bitmap;
    use crate::geometry::{Point, Rect, Size};
    use crate::mouse::{Button, ScrollDirection};
    use image::ImageResult;

    fn unavailable() -> ! {
        panic!("No Linux desktop backend enabled; enable the x11 feature");
    }

    pub(crate) fn size() -> Size {
        unavailable()
    }
    pub(crate) fn scale() -> f64 {
        unavailable()
    }
    pub(crate) fn location() -> Point {
        unavailable()
    }
    pub(crate) fn move_to(_point: Point) {
        unavailable()
    }
    pub(crate) fn toggle_button(_button: Button, _down: bool) {
        unavailable()
    }
    pub(crate) fn toggle_key(_keysym: u64, _down: bool) {
        unavailable()
    }
    pub(crate) fn scroll(_direction: ScrollDirection, _clicks: u32) {
        unavailable()
    }
    pub(crate) fn capture_screen_portion(_rect: Rect) -> ImageResult<Bitmap> {
        Err(
            std::io::Error::other("No Linux desktop backend enabled; enable the x11 feature")
                .into(),
        )
    }
}
#[cfg(not(feature = "x11"))]
pub(crate) use disabled::*;

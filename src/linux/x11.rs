//! X11/XTest desktop operations.
use crate::bitmap::Bitmap;
use crate::geometry::{Point, Rect, Size};
use crate::mouse::{Button, ScrollDirection};
use crate::screen;
use image::{DynamicImage, GenericImage, ImageError, ImageResult, Rgba};
use scopeguard::guard;
use std::ptr::NonNull;

thread_local!(pub static X_MAIN_DISPLAY: NonNull<x11::xlib::Display> = unsafe {
    let display = x11::xlib::XOpenDisplay(std::ptr::null());
    if display.is_null() {
        panic!("Can't open X display. Is it currently running?");
    }
    NonNull::new_unchecked(display)
});

thread_local!(pub static X_SCALE_FACTOR: f64 = {
    use std::ffi::{CString, CStr};
    use libc;
    // From https://github.com/glfw/glfw/issues/1019#issuecomment-302772498
    X_MAIN_DISPLAY.with(|display| unsafe {
        let screen = x11::xlib::XDefaultScreen(display.as_ptr());
        let width = f64::from(x11::xlib::XDisplayWidth(display.as_ptr(), screen));
        let width_mm = f64::from(x11::xlib::XDisplayWidthMM(display.as_ptr(), screen));

        // Default to display-wide DPI if Xft.dpi is unset.
        let mut dpi = width * 25.4 / width_mm;

        // Prefer value set in xrdb.
        let rms = x11::xlib::XResourceManagerString(display.as_ptr());
        if !rms.is_null() {
            let db = x11::xlib::XrmGetStringDatabase(rms);
            if !db.is_null() {
                defer!({
                    x11::xlib::XrmDestroyDatabase(db);
                });
                let mut value = x11::xlib::XrmValue{
                    size: 0,
                    addr: std::ptr::null_mut(),
                };

                let mut value_type: *mut libc::c_char = std::ptr::null_mut();
                let dpi_c_str = CString::new("Xft.dpi").unwrap();
                let c_str = CString::new("String").unwrap();
                if x11::xlib::XrmGetResource(
                    db,
                    dpi_c_str.as_ptr(),
                    c_str.as_ptr(),
                    &mut value_type,
                    &mut value
                ) != 0 && !value.addr.is_null() {
                    let value_addr: &CStr = CStr::from_ptr(value.addr);
                    if let Some(parsed_dpi) = value_addr
                        .to_str()
                        .ok()
                        .and_then(|s| s.parse::<f64>().ok()) {
                        dpi = parsed_dpi;
                    }
                }
            }
        }
        let scale = dpi / 96.0;
        (scale * 100.0).floor() / 100.0
    })
});

pub(crate) fn size() -> Size {
    X_MAIN_DISPLAY.with(|display| unsafe {
        let scale_factor = scale();
        let screen = x11::xlib::XDefaultScreen(display.as_ptr());
        let width = f64::from(x11::xlib::XDisplayWidth(display.as_ptr(), screen));
        let height = f64::from(x11::xlib::XDisplayHeight(display.as_ptr(), screen));
        Size::new(width, height).scaled(1.0 / scale_factor)
    })
}

pub(crate) fn scale() -> f64 {
    X_SCALE_FACTOR.with(|scale| *scale)
}

impl From<Button> for XButton {
    fn from(button: Button) -> XButton {
        match button {
            Button::Left => X_BUTTON_LEFT,
            Button::Middle => X_BUTTON_MIDDLE,
            Button::Right => X_BUTTON_RIGHT,
        }
    }
}

impl From<ScrollDirection> for XButton {
    fn from(direction: ScrollDirection) -> XButton {
        match direction {
            ScrollDirection::Up => X_BUTTON_SCROLL_UP,
            ScrollDirection::Down => X_BUTTON_SCROLL_DOWN,
        }
    }
}

pub(crate) fn move_to(point: Point) {
    use scopeguard::guard;
    X_MAIN_DISPLAY.with(|display| unsafe {
        let scaled_point = point.scaled(screen::scale()).round();
        let root_window = guard(x11::xlib::XDefaultRootWindow(display.as_ptr()), |w| {
            x11::xlib::XDestroyWindow(display.as_ptr(), w);
        });
        x11::xlib::XWarpPointer(
            display.as_ptr(),
            0,
            *root_window,
            0,
            0,
            0,
            0,
            scaled_point.x as i32,
            scaled_point.y as i32,
        );
        x11::xlib::XFlush(display.as_ptr());
    });
}

pub(crate) fn location() -> Point {
    X_MAIN_DISPLAY.with(|display| unsafe {
        let root_window = x11::xlib::XDefaultRootWindow(display.as_ptr());
        let mut x: i32 = 0;
        let mut y: i32 = 0;
        let mut unused_a: x11::xlib::Window = 0;
        let mut unused_b: x11::xlib::Window = 0;
        let mut unused_c: i32 = 0;
        let mut unused_d: i32 = 0;
        let mut unused_e: u32 = 0;
        x11::xlib::XQueryPointer(
            display.as_ptr(),
            root_window,
            &mut unused_a,
            &mut unused_b,
            &mut x,
            &mut y,
            &mut unused_c,
            &mut unused_d,
            &mut unused_e,
        );
        Point::from_pixel(f64::from(x), f64::from(y), screen::scale())
    })
}

fn send_button_event(display: *mut x11::xlib::Display, button: XButton, down: bool) {
    unsafe {
        XTestFakeButtonEvent(display, button, down as i32, x11::xlib::CurrentTime);
        x11::xlib::XFlush(display);
    };
}

pub(crate) fn toggle_button(button: Button, down: bool) {
    X_MAIN_DISPLAY.with(|display| {
        send_button_event(display.as_ptr(), XButton::from(button), down);
    });
}

pub(crate) fn scroll(direction: ScrollDirection, clicks: u32) {
    X_MAIN_DISPLAY.with(|display| {
        for _ in 0..clicks {
            send_button_event(display.as_ptr(), XButton::from(direction), true);
            send_button_event(display.as_ptr(), XButton::from(direction), false);
        }
    });
}

type XButton = u32;

const X_BUTTON_LEFT: XButton = 1;
const X_BUTTON_MIDDLE: XButton = 2;
const X_BUTTON_RIGHT: XButton = 3;
const X_BUTTON_SCROLL_UP: XButton = 4;
const X_BUTTON_SCROLL_DOWN: XButton = 5;

unsafe extern "C" {
    unsafe fn XTestFakeButtonEvent(
        display: *mut x11::xlib::Display,
        button: u32,
        is_press: i32,
        delay: x11::xlib::Time,
    ) -> i32;
}

pub(crate) fn toggle_key(keycode: u64, down: bool) {
    X_MAIN_DISPLAY.with(|display| unsafe {
        let display = display.as_ptr();
        XTestFakeKeyEvent(
            display,
            x11::xlib::XKeysymToKeycode(display, keycode as libc::c_ulong),
            down as i32,
            x11::xlib::CurrentTime,
        );
        x11::xlib::XFlush(display);
    });
}

unsafe extern "C" {
    unsafe fn XTestFakeKeyEvent(
        display: *mut x11::xlib::Display,
        keycode: u8,
        is_press: i32,
        delay: x11::xlib::Time,
    ) -> i32;
}

pub(crate) fn capture_screen_portion(rect: Rect) -> ImageResult<Bitmap> {
    X_MAIN_DISPLAY.with(|display| {
        let mut scaled_rect = rect.scaled(screen::scale()).round();
        let size_pixels = screen::size().scaled(screen::scale()).round();
        scaled_rect.size.width = scaled_rect.size.width.min(size_pixels.width - scaled_rect.origin.x);
        scaled_rect.size.height = scaled_rect.size.height.min(size_pixels.height - scaled_rect.origin.y);
        let root_window = unsafe {
            guard(x11::xlib::XDefaultRootWindow(display.as_ptr()), |w| {
                x11::xlib::XDestroyWindow(display.as_ptr(), w);
            })
        };
        let image_ptr = unsafe {
            guard(
                x11::xlib::XGetImage(
                    display.as_ptr(),
                    *root_window,
                    scaled_rect.origin.x as i32,
                    scaled_rect.origin.y as i32,
                    scaled_rect.size.width as u32,
                    scaled_rect.size.height as u32,
                    x11::xlib::XAllPlanes(),
                    x11::xlib::ZPixmap,
                ),
                |i| {
                    x11::xlib::XDestroyImage(i);
                },
            )
        };
        if image_ptr.is_null() {
            return Err(ImageError::IoError(std::io::Error::other(
                "Could not capture screen portion".to_string()
            )));
        }
        let image = unsafe { **image_ptr };
        let bytes_per_pixel = image.bits_per_pixel / 8;
        let buflen: usize = image.width as usize * image.height as usize * bytes_per_pixel as usize;
        let buffer: &[u8] = unsafe { std::slice::from_raw_parts(image.data as *mut u8, buflen) };
        let mut img = DynamicImage::new_rgb8(image.width as u32, image.height as u32);
        for x in 0..image.width {
            for y in 0..image.height {
                let offset: usize = image.bytes_per_line as usize * y as usize
                    + bytes_per_pixel as usize * x as usize;
                let (b, g, r) = (buffer[offset], buffer[offset + 1], buffer[offset + 2]);
                img.put_pixel(x as u32, y as u32, Rgba([r, g, b, 255]));
            }
        }
        let bmp = Bitmap::new(img, Some(screen::scale()));
        Ok(bmp)
    })
}

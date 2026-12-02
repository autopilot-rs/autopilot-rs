//! Internal Linux desktop operations.
mod x11;

pub(crate) use x11::{
    capture_screen_portion, location, move_to, scale, scroll, size, toggle_button, toggle_key,
};

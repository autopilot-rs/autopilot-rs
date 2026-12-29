// Copyright 2018, 2019, 2020 Michael Sanders
//
// Licensed under the Apache License, Version 2.0, <LICENSE-APACHE or
// https://apache.org/licenses/LICENSE-2.0> or the MIT License <LICENSE-MIT or
// https://opensource.org/licenses/MIT>, at your option. This file may not be
// copied, modified, or distributed except according to those terms.
//
//! This module contains functions for getting the current state of and
//! controlling the mouse cursor.
//!
//! Unless otherwise stated, coordinates are those of a screen coordinate
//! system, where the origin is at the top left.

use crate::geometry::Point;
use crate::screen;
use std::fmt;
use std::sync::RwLock;

#[cfg(target_os = "macos")]
use core_graphics::event::{
    CGEvent, CGEventTapLocation, CGEventType, CGMouseButton, ScrollEventUnit,
};
#[cfg(target_os = "macos")]
use core_graphics::event_source::CGEventSource;
#[cfg(target_os = "macos")]
use core_graphics::event_source::CGEventSourceStateID::HIDSystemState;
#[cfg(target_os = "macos")]
use core_graphics::geometry::CGPoint;

#[cfg(target_os = "macos")]
static mac_down_buttons: RwLock<u16> = RwLock::new(0);

#[cfg(windows)]
use winapi::shared::minwindef::DWORD;


#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

impl From<Button> for u16 {
    fn from(button: Button) -> u16 {
        match button {
            Button::Left => 0x1,
            Button::Middle => 0x2,
            Button::Right => 0x4,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum ScrollDirection {
    Up,
    Down,
}

#[derive(Debug)]
pub enum MouseError {
    OutOfBounds,
}

impl fmt::Display for MouseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            MouseError::OutOfBounds => write!(f, "Out of bounds"),
        }
    }
}

impl std::error::Error for MouseError {}

/// Gradually moves the mouse to a coordinate in a straight line in the given
/// time frame (in seconds). If no duration is given a 1 millisecond delay is
/// defaulted to between mouse movements.
///
/// Returns `MouseError` if coordinate is outside the screen boundaries.
pub fn smooth_move(destination: Point, duration: Option<f64>) -> Result<(), MouseError> {
    if !screen::is_point_visible(destination) {
        return Err(MouseError::OutOfBounds);
    }

    let (positions, interval) = smooth_move_steps(location(), destination, duration);
    for position in positions {
        move_to(position)?;
        std::thread::sleep(interval);
    }

    Ok(())
}

fn smooth_move_steps(
    start_position: Point,
    destination: Point,
    duration: Option<f64>,
) -> (impl Iterator<Item = Point>, std::time::Duration) {
    let distance = (start_position.x - destination.x).hypot(start_position.y - destination.y);
    let step_count = distance.ceil() as i64;
    let interval_ms = match (step_count, duration) {
        (0, _) => 0,
        (_, Some(seconds)) => (seconds * 1000.0 / step_count as f64).round() as u64,
        (_, None) => 1,
    };

    let positions = (1..=step_count).map(move |step| {
        Point::new(
            (destination.x - start_position.x) * (step as f64 / step_count as f64)
                + start_position.x,
            (destination.y - start_position.y) * (step as f64 / step_count as f64)
                + start_position.y,
        )
    });
    (positions, std::time::Duration::from_millis(interval_ms))
}

/// A convenience wrapper around `toggle()` that holds down and then releases
/// the given mouse button. Delay between pressing and releasing the key can be
/// controlled using the `delay_ms` parameter. If `delay` is not given, the
/// value defaults to 100 ms.
pub fn click(button: Button, delay_ms: Option<u64>) {
    toggle(button, true);
    std::thread::sleep(std::time::Duration::from_millis(delay_ms.unwrap_or(100)));
    toggle(button, false);
}

/// Immediately moves the mouse to the given coordinate.
///
/// Returns `MouseError` if coordinate is outside the screen boundaries.
pub fn move_to(point: Point) -> Result<(), MouseError> {
    if !screen::is_point_visible(point) {
        Err(MouseError::OutOfBounds)
    } else {
        system_move_to(point);
        Ok(())
    }
}

/// Returns the current position of the mouse cursor.
pub fn location() -> Point {
    system_location()
}

/// Holds down or releases a mouse button in the current position.
pub fn toggle(button: Button, down: bool) {
    system_toggle(button, down);
}

/// Performs a scroll event in a direction a given number of times.
pub fn scroll(direction: ScrollDirection, clicks: u32) {
    system_scroll(direction, clicks);
}

#[cfg(target_os = "macos")]
impl Button {
    fn event_type(self, down: bool) -> CGEventType {
        use core_graphics::event::CGEventType::*;
        match (self, down) {
            (Button::Left, true) => LeftMouseDown,
            (Button::Left, false) => LeftMouseUp,
            (Button::Right, true) => RightMouseDown,
            (Button::Right, false) => RightMouseUp,
            (Button::Middle, true) => OtherMouseDown,
            (Button::Middle, false) => OtherMouseUp,
        }
    }
}

#[cfg(target_os = "macos")]
impl From<Button> for CGMouseButton {
    fn from(button: Button) -> CGMouseButton {
        use core_graphics::event::CGMouseButton::*;
        match button {
            Button::Left => Left,
            Button::Middle => Center,
            Button::Right => Right,
        }
    }
}

#[cfg(target_os = "macos")]
fn system_move_to(point: Point) {
    let point = CGPoint::from(point);

    macro_rules! send {
        ($event_type:expr, $btn:expr) => {
            let source = CGEventSource::new(HIDSystemState).unwrap();
            let event = CGEvent::new_mouse_event(source, $event_type, point.clone(), $btn);
            event.unwrap().post(CGEventTapLocation::HID);
        };
    }

    let button_bits: u16 = *mac_down_buttons.read().unwrap();

    if button_bits & u16::from(Button::Left) != 0 {
        send!(CGEventType::LeftMouseDragged, CGMouseButton::Left);
    }
    if button_bits & u16::from(Button::Right) != 0 {
        send!(CGEventType::RightMouseDragged, CGMouseButton::Right);
    }
    if button_bits & u16::from(Button::Middle) != 0 {
        send!(CGEventType::OtherMouseDragged, CGMouseButton::Center);
    }
    if button_bits == 0 {
        send!(CGEventType::MouseMoved, CGMouseButton::Left);
    }
    
}

#[cfg(target_os = "macos")]
fn system_location() -> Point {
    let source = CGEventSource::new(HIDSystemState).unwrap();
    let event = CGEvent::new(source).unwrap();
    Point::from(event.location())
}

#[cfg(target_os = "macos")]
fn system_toggle(button: Button, down: bool) {
    let point = CGPoint::from(location());
    let source = CGEventSource::new(HIDSystemState).unwrap();
    let event_type = button.event_type(down);
    let event = CGEvent::new_mouse_event(source, event_type, point, CGMouseButton::from(button));
    event.unwrap().post(CGEventTapLocation::HID);

    let mut p_write = mac_down_buttons.write().unwrap();
    let mask: u16 = button.into();
    if down {
        *p_write |= mask;
    } else {
        *p_write &= !mask;
    }
}

#[cfg(target_os = "macos")]
fn system_scroll(direction: ScrollDirection, clicks: u32) {
    for _ in 0..clicks {
        let wheel_count = if direction == ScrollDirection::Up {
            10
        } else {
            -10
        };
        let source = CGEventSource::new(HIDSystemState).unwrap();
        let event = CGEvent::new_scroll_event(source, ScrollEventUnit::LINE, 1, wheel_count, 0, 0);
        event.unwrap().post(CGEventTapLocation::HID);
    }
}

#[cfg(windows)]
fn mouse_event_for_button(button: Button, down: bool) -> DWORD {
    use winapi::um::winuser::{
        MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
        MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    };
    match (button, down) {
        (Button::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (Button::Left, false) => MOUSEEVENTF_LEFTUP,
        (Button::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (Button::Right, false) => MOUSEEVENTF_RIGHTUP,
        (Button::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
        (Button::Middle, false) => MOUSEEVENTF_MIDDLEUP,
    }
}

#[cfg(windows)]
fn system_move_to(point: Point) {
    use winapi::ctypes::c_int;
    use winapi::um::winuser::SetCursorPos;
    let scaled_point = point.scaled(screen::scale()).round();
    unsafe {
        SetCursorPos(scaled_point.x as c_int, scaled_point.y as c_int);
    };
}

#[cfg(windows)]
fn system_location() -> Point {
    use winapi::shared::windef::POINT;
    use winapi::um::winuser::GetCursorPos;
    let mut point: POINT = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut point);
    }
    Point::from_pixel(f64::from(point.x), f64::from(point.y), screen::scale())
}

#[cfg(windows)]
fn system_toggle(button: Button, down: bool) {
    use winapi::um::winuser::mouse_event;
    unsafe {
        mouse_event(mouse_event_for_button(button, down), 0, 0, 0, 0);
    };
}

#[cfg(windows)]
fn system_scroll(direction: ScrollDirection, clicks: u32) {
    use winapi::um::winuser::{mouse_event, MOUSEEVENTF_WHEEL, WHEEL_DELTA};
    let distance: DWORD = WHEEL_DELTA as DWORD * clicks as DWORD;
    let units: DWORD = if direction == ScrollDirection::Up {
        distance
    } else {
        u32::MAX - (distance - 1)
    };
    unsafe {
        mouse_event(MOUSEEVENTF_WHEEL, 0, 0, units, 0);
    };
}

#[cfg(target_os = "linux")]
fn system_move_to(point: Point) {
    crate::linux::move_to(point);
}

#[cfg(target_os = "linux")]
fn system_location() -> Point {
    crate::linux::location()
}

#[cfg(target_os = "linux")]
fn system_toggle(button: Button, down: bool) {
    crate::linux::toggle_button(button, down);
}

#[cfg(target_os = "linux")]
fn system_scroll(direction: ScrollDirection, clicks: u32) {
    crate::linux::scroll(direction, clicks);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smooth_move_diagonal() {
        let start = Point::new(1.0, 4.0);
        let destination = Point::new(2.0, 3.0);
        let (positions, interval) = smooth_move_steps(start, destination, None);
        assert_eq!(
            positions.collect::<Vec<_>>(),
            [Point::new(1.5, 3.5), destination]
        );
        assert_eq!(interval, std::time::Duration::from_millis(1));
    }

    #[test]
    fn test_smooth_move_duration() {
        for (destination, steps, interval_ms) in [
            (Point::new(3.0, 4.0), 5, 20),
            (Point::new(0.25, 0.0), 1, 100),
            (Point::new(1.5, 0.0), 2, 50),
        ] {
            let (positions, interval) = smooth_move_steps(Point::ZERO, destination, Some(0.1));
            assert_eq!(positions.count(), steps);
            assert_eq!(interval, std::time::Duration::from_millis(interval_ms));
        }
    }

    #[test]
    fn test_smooth_move_same_position() {
        let (positions, interval) = smooth_move_steps(Point::ZERO, Point::ZERO, Some(0.1));
        assert_eq!(positions.count(), 0);
        assert_eq!(interval, std::time::Duration::ZERO);
    }
}

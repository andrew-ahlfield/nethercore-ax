//! Linux stand-in for the slice of Windows.Gaming.Input that `pads` uses,
//! backed by gilrs (evdev). Names and button bits match WGI so seat logic,
//! saved control profiles and tests are shared between hosts.
#![allow(non_snake_case, non_upper_case_globals)]
use std::cell::RefCell;

/// WGI `GamepadButtons` bit flags. Saved profiles store these values.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct GamepadButtons(pub u32);

impl GamepadButtons {
    pub const Menu: Self = Self(1);
    pub const View: Self = Self(2);
    pub const A: Self = Self(4);
    pub const B: Self = Self(8);
    pub const X: Self = Self(16);
    pub const Y: Self = Self(32);
    pub const DPadUp: Self = Self(64);
    pub const DPadDown: Self = Self(128);
    pub const DPadLeft: Self = Self(256);
    pub const DPadRight: Self = Self(512);
    pub const LeftShoulder: Self = Self(1024);
    pub const RightShoulder: Self = Self(2048);
    pub const LeftThumbstick: Self = Self(4096);
    pub const RightThumbstick: Self = Self(8192);

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for GamepadButtons {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// One reading, in WGI units: sticks -1..1 with up positive, triggers 0..1.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct GamepadReading {
    pub Buttons: GamepadButtons,
    pub LeftTrigger: f64,
    pub RightTrigger: f64,
    pub LeftThumbstickX: f64,
    pub LeftThumbstickY: f64,
    pub RightThumbstickX: f64,
    pub RightThumbstickY: f64,
}

thread_local! {
    // gilrs is read on the window thread only, like WGI in an STA.
    static GILRS: RefCell<Option<gilrs::Gilrs>> = const { RefCell::new(None) };
}

/// Run `f` with an up-to-date gilrs, opening it on first use.
fn with<T>(f: impl FnOnce(&gilrs::Gilrs) -> T) -> Result<T, ()> {
    GILRS.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            *cell = Some(gilrs::Gilrs::new().map_err(|_| ())?);
        }
        let gilrs = cell.as_mut().unwrap();
        // Drain events so the cached state and hotplug list are current.
        while gilrs.next_event().is_some() {}
        Ok(f(gilrs))
    })
}

/// WGI lists only gamepads. evdev also reports keyboards' media and system
/// control interfaces as joysticks, so require a face button and a stick.
fn standard(pad: &gilrs::Gamepad<'_>) -> bool {
    pad.button_code(gilrs::Button::South).is_some()
        && pad.axis_code(gilrs::Axis::LeftStickX).is_some()
}

/// A controller, identified for as long as it stays connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gamepad(gilrs::GamepadId);

/// Connected controllers in connection order, like `Gamepad::Gamepads()`.
pub struct GamepadList(Vec<Gamepad>);

impl Gamepad {
    pub fn Gamepads() -> Result<GamepadList, ()> {
        with(|g| {
            let mut ids: Vec<_> = g
                .gamepads()
                .filter(|(_, pad)| pad.is_connected() && standard(pad))
                .map(|(id, _)| id)
                .collect();
            ids.sort_by_key(|id| usize::from(*id));
            GamepadList(ids.into_iter().map(Gamepad).collect())
        })
    }

    pub fn GetCurrentReading(&self) -> Result<GamepadReading, ()> {
        use gilrs::{Axis, Button};
        with(|g| {
            let pad = g.connected_gamepad(self.0)?;
            let pairs = [
                (Button::South, GamepadButtons::A),
                (Button::East, GamepadButtons::B),
                (Button::West, GamepadButtons::X),
                (Button::North, GamepadButtons::Y),
                (Button::LeftTrigger, GamepadButtons::LeftShoulder),
                (Button::RightTrigger, GamepadButtons::RightShoulder),
                (Button::LeftThumb, GamepadButtons::LeftThumbstick),
                (Button::RightThumb, GamepadButtons::RightThumbstick),
                (Button::DPadUp, GamepadButtons::DPadUp),
                (Button::DPadDown, GamepadButtons::DPadDown),
                (Button::DPadLeft, GamepadButtons::DPadLeft),
                (Button::DPadRight, GamepadButtons::DPadRight),
                (Button::Start, GamepadButtons::Menu),
                (Button::Select, GamepadButtons::View),
            ];
            let buttons = pairs
                .iter()
                .filter(|(b, _)| pad.is_pressed(*b))
                .fold(0, |bits, (_, k)| bits | k.0);
            let trigger = |b| {
                pad.button_data(b)
                    .map_or(0., |d| f64::from(d.value()))
                    .clamp(0., 1.)
            };
            let axis = |a| f64::from(pad.value(a)).clamp(-1., 1.);
            Some(GamepadReading {
                Buttons: GamepadButtons(buttons),
                LeftTrigger: trigger(Button::LeftTrigger2),
                RightTrigger: trigger(Button::RightTrigger2),
                LeftThumbstickX: axis(Axis::LeftStickX),
                LeftThumbstickY: axis(Axis::LeftStickY),
                RightThumbstickX: axis(Axis::RightStickX),
                RightThumbstickY: axis(Axis::RightStickY),
            })
        })?
        .ok_or(())
    }
}

impl GamepadList {
    pub fn Size(&self) -> Result<u32, ()> {
        Ok(self.0.len() as u32)
    }
    pub fn GetAt(&self, index: u32) -> Result<Gamepad, ()> {
        self.0.get(index as usize).copied().ok_or(())
    }
    pub fn IndexOf(&self, pad: &Gamepad, index: &mut u32) -> Result<bool, ()> {
        match self.0.iter().position(|p| p == pad) {
            Some(i) => {
                *index = i as u32;
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

// No apartment on Linux. Keep the WGI call shape for `pads::Apartment`.
pub const RO_INIT_SINGLETHREADED: () = ();
pub unsafe fn RoInitialize(_: ()) -> Result<(), ()> {
    Ok(())
}
pub unsafe fn RoUninitialize() {}

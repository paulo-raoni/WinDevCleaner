//! What Windows says that changes how the window is drawn: whether animations are wanted, the
//! high contrast colours, and whether the renderer is software; and how long a double click may
//! take. On other systems: motion is allowed, there is no high contrast, and 500 ms. A test, or the image tool, puts its own answer in
//! place of the system's.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use eframe::egui::Color32;

/// The colours of Windows' high contrast theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemColors {
    pub window: Color32,
    pub window_text: Color32,
    pub highlight: Color32,
    pub highlight_text: Color32,
    pub hotlight: Color32,
    pub gray_text: Color32,
}

/// What one frame is drawn under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Windows' "show animations in Windows" setting.
    pub animations: bool,
    /// The colours, when high contrast is on.
    pub contrast: Option<SystemColors>,
    /// The window is drawn without a graphics card.
    pub software: bool,
}

impl Settings {
    /// Whether anything may move.
    pub fn motion(&self) -> bool {
        self.animations && !self.software
    }
}

#[derive(Default)]
pub struct Platform {
    software: AtomicBool,
    replaced: Mutex<Option<Settings>>,
}

impl Platform {
    /// The settings as they are now; read on every frame.
    pub fn read(&self) -> Settings {
        if let Some(s) = *self.replaced.lock().unwrap() {
            return s;
        }
        Settings { animations: system::animations(), contrast: system::contrast(), software: self.software.load(Ordering::Relaxed) }
    }

    /// The renderer that was chosen is a software one.
    pub fn set_software(&self, software: bool) {
        self.software.store(software, Ordering::Relaxed);
    }

    /// Answers with `settings` instead of asking the system.
    pub fn replace(&self, settings: Option<Settings>) {
        *self.replaced.lock().unwrap() = settings;
    }
}

/// The longest two presses may be apart and still be a double click, in seconds: Windows'
/// setting. Read once, at the start.
pub fn double_click_delay() -> f64 {
    f64::from(system::double_click_ms()) / 1000.0
}

#[cfg(windows)]
mod system {
    use eframe::egui::Color32;
    use windows_sys::Win32::Graphics::Gdi::{
        GetSysColor, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT,
    };
    use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST};

    use super::SystemColors;

    pub(super) fn double_click_ms() -> u32 {
        // SAFETY: takes nothing and returns a number.
        unsafe { GetDoubleClickTime() }
    }

    pub(super) fn animations() -> bool {
        let mut on: windows_sys::core::BOOL = 1;
        // SAFETY: the call writes one BOOL.
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
        ok == 0 || on != 0
    }

    pub(super) fn contrast() -> Option<SystemColors> {
        let size = std::mem::size_of::<HIGHCONTRASTW>() as u32;
        let mut hc = HIGHCONTRASTW { cbSize: size, dwFlags: 0, lpszDefaultScheme: std::ptr::null_mut() };
        // SAFETY: the structure's size is passed with it.
        let ok = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, (&raw mut hc).cast(), 0) };
        if ok == 0 || hc.dwFlags & HCF_HIGHCONTRASTON == 0 {
            return None;
        }
        let colour = |index| {
            // SAFETY: GetSysColor takes an index and returns a value; it touches no memory.
            let v = unsafe { GetSysColor(index) };
            let [r, g, b, _] = v.to_le_bytes();
            Color32::from_rgb(r, g, b)
        };
        Some(SystemColors {
            window: colour(COLOR_WINDOW),
            window_text: colour(COLOR_WINDOWTEXT),
            highlight: colour(COLOR_HIGHLIGHT),
            highlight_text: colour(COLOR_HIGHLIGHTTEXT),
            hotlight: colour(COLOR_HOTLIGHT),
            gray_text: colour(COLOR_GRAYTEXT),
        })
    }
}

#[cfg(not(windows))]
mod system {
    use super::SystemColors;

    pub(super) fn double_click_ms() -> u32 {
        500
    }

    pub(super) fn animations() -> bool {
        true
    }

    pub(super) fn contrast() -> Option<SystemColors> {
        None
    }
}

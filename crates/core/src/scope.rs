//! Window shapes of the system's status and navigation bars.

use crate::geometry::Size;
use crate::raw::RawWindow;

/// The most of the screen's longer side a status or navigation bar takes: a bar is as thick turned on its side, and
/// a tenth of the shorter side left the landscape status bar listed (first-time-user round, 2026-12-01).
const BAR_HEIGHT: f32 = 0.1;
/// The package of Android's status and navigation bars. Another app's overlay window is reported to accessibility as
/// a system window too, so a bar's shape alone does not make it a bar.
pub const SYSTEM_UI: &str = "com.android.systemui";

pub(crate) fn is_bottom_bar(w: &RawWindow, screen: Size) -> bool {
    w.bounds.w >= 0.98 * screen.w
        && w.bounds.h <= BAR_HEIGHT * screen.w.max(screen.h)
        && w.bounds.y + w.bounds.h >= screen.h - 0.5
}

/// A bar down one side of the screen, where three-button navigation goes on a phone on its side.
pub(crate) fn is_side_bar(w: &RawWindow, screen: Size) -> bool {
    w.bounds.h >= 0.98 * screen.h
        && w.bounds.w <= BAR_HEIGHT * screen.w.max(screen.h)
        && (w.bounds.x <= 0.5 || w.bounds.x + w.bounds.w >= screen.w - 0.5)
}

/// The system's status bar where a bar `side` wide down the screen takes the rest of the top.
pub(crate) fn is_status_bar_beside(w: &RawWindow, screen: Size, side: f32) -> bool {
    w.kind == "system"
        && w.package.as_deref() == Some(SYSTEM_UI)
        && w.bounds.y <= 0.5
        && w.bounds.h <= BAR_HEIGHT * screen.w.max(screen.h)
        && w.bounds.w + side >= 0.98 * screen.w
}

pub(crate) fn is_bar(w: &RawWindow, screen: Size) -> bool {
    w.kind == "system"
        && w.package.as_deref() == Some(SYSTEM_UI)
        && w.bounds.w >= 0.98 * screen.w
        && w.bounds.h <= BAR_HEIGHT * screen.w.max(screen.h)
        && (w.bounds.y <= 0.5 || w.bounds.y + w.bounds.h >= screen.h - 0.5)
}

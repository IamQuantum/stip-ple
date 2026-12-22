//! Pure placement maths for the bar and the Sheet, in physical pixels.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    pub rect: Rect,
    pub primary: bool,
    pub scale: f64,
}

pub const BAR_HEIGHT_DIP: f64 = 44.0;
pub const SHEET_WIDTH_DIP: f64 = 1040.0;
/// The panel is lower; this leaves room for the open row of Inks.
pub const SHEET_HEIGHT_DIP: f64 = 720.0;
pub const SHEET_GAP_DIP: f64 = 8.0;

fn px(dip: f64, scale: f64) -> i32 {
    (dip * scale).round() as i32
}

pub fn primary(monitors: &[Monitor]) -> Option<&Monitor> {
    monitors.iter().find(|m| m.primary)
}

pub fn bar_rect(m: &Monitor) -> Rect {
    Rect {
        bottom: m.rect.top + px(BAR_HEIGHT_DIP, m.scale),
        ..m.rect
    }
}

/// How much smaller the Sheet, Seek and the flyout are drawn so that they fit under the bar:
/// a 1080p laptop at 150% has only 720 units of height.
pub fn fit(m: &Monitor) -> f64 {
    let (w, h) = (m.rect.width() as f64, m.rect.height() as f64);
    let wide = w / m.scale / (SHEET_WIDTH_DIP + 2.0 * SHEET_GAP_DIP);
    let high = (h / m.scale - BAR_HEIGHT_DIP) / (SHEET_HEIGHT_DIP + 2.0 * SHEET_GAP_DIP);
    wide.min(high).min(1.0)
}

pub fn sheet_rect(bar: &Rect, scale: f64) -> Rect {
    let width = px(SHEET_WIDTH_DIP, scale);
    let left = bar.left + (bar.width() - width) / 2;
    let top = bar.bottom + px(SHEET_GAP_DIP, scale);
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + px(SHEET_HEIGHT_DIP, scale),
    }
}

/// The Background apps flyout: right-aligned under the bar's right edge, 4 icons per row.
pub fn tray_rect(bar: &Rect, scale: f64, count: usize) -> Rect {
    let rows = count.div_ceil(4).max(1) as f64;
    let right = bar.right - px(8.0, scale);
    let top = bar.bottom + px(4.0, scale);
    Rect {
        left: right - px(240.0, scale),
        top,
        right,
        bottom: top + px((24.0 + rows * 48.0).min(320.0), scale),
    }
}

/// Seek: centred, a quarter down the screen. The window is as tall as a full list of results.
pub fn seek_rect(m: &Monitor) -> Rect {
    let scale = m.scale * fit(m);
    let width = px(720.0, scale);
    let left = m.rect.left + (m.rect.width() - width) / 2;
    let top = m.rect.top + m.rect.height() / 4;
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + px(560.0, scale),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seek_rect_is_centred() {
        let rect = Rect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1600,
        };
        let r = seek_rect(&Monitor {
            rect,
            primary: true,
            scale: 1.5,
        });
        assert_eq!((r.left, r.right), (740, 1820));
        assert_eq!((r.top, r.bottom), (400, 1240));
    }

    #[test]
    fn everything_fits_common_screens() {
        let screens = [
            (1280, 720, 1.0),
            (1366, 768, 1.0),
            (1366, 768, 1.25),
            (1920, 1080, 1.0),
            (1920, 1080, 1.5),
            (1920, 1080, 1.75),
            (1920, 1200, 1.5),
            (2560, 1440, 2.0),
            (2560, 1600, 1.5),
            (3440, 1440, 1.0),
            (3840, 2160, 3.0),
            (1080, 1920, 1.25),
        ];
        for (w, h, scale) in screens {
            let m = mon(0, w, h, scale, true);
            let fit = fit(&m);
            assert!((0.5..=1.0).contains(&fit), "{w} {h} {scale}: {fit}");
            for r in [sheet_rect(&bar_rect(&m), scale * fit), seek_rect(&m)] {
                assert!(
                    r.left >= 0 && r.right <= w && r.bottom <= h,
                    "{w} {h} {scale}"
                );
            }
        }
        // where there is room, nothing changes
        assert_eq!(fit(&mon(0, 2560, 1600, 1.5, true)), 1.0);
        assert_eq!(fit(&mon(0, 1920, 1080, 1.25, true)), 1.0);
    }

    #[test]
    fn tray_rect_sits_under_the_right_edge() {
        let bar = Rect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 44,
        };
        let r = tray_rect(&bar, 1.0, 6);
        assert_eq!(
            (r.right, r.top, r.width(), r.height()),
            (2552, 48, 240, 24 + 2 * 48)
        );
        // scales with the display, and never taller than 320
        let r = tray_rect(&bar, 1.5, 40);
        assert_eq!((r.width(), r.height()), (360, 480));
        // no icons still leaves room for "No background apps"
        assert_eq!(tray_rect(&bar, 1.0, 0).height(), 72);
    }

    fn mon(left: i32, width: i32, height: i32, scale: f64, primary: bool) -> Monitor {
        Monitor {
            rect: Rect {
                left,
                top: 0,
                right: left + width,
                bottom: height,
            },
            primary,
            scale,
        }
    }

    #[test]
    fn bar_spans_the_monitor_top_at_44_dip() {
        assert_eq!(
            bar_rect(&mon(0, 1920, 1080, 1.0, true)),
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 44
            }
        );
        assert_eq!(bar_rect(&mon(0, 1920, 1080, 1.5, true)).bottom, 66);
        let r = bar_rect(&mon(-2560, 2560, 1440, 1.0, true));
        assert_eq!((r.left, r.right), (-2560, 0));
    }

    #[test]
    fn primary_picks_the_primary_monitor() {
        let ms = [
            mon(-2560, 2560, 1440, 1.0, false),
            mon(0, 1920, 1080, 1.25, true),
        ];
        assert_eq!(primary(&ms), Some(&ms[1]));
        assert_eq!(primary(&[]), None);
    }

    #[test]
    fn sheet_is_centred_under_the_bar() {
        let bar = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 44,
        };
        let s = sheet_rect(&bar, 1.0);
        assert_eq!((s.width(), s.left, s.top, s.height()), (1040, 440, 52, 720));

        let bar = Rect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 55,
        };
        let s = sheet_rect(&bar, 1.25);
        assert_eq!((s.width(), s.left, s.top), (1300, 630, 65));
    }

    #[test]
    fn sheet_follows_a_bar_on_a_monitor_left_of_zero() {
        let bar = Rect {
            left: -2560,
            top: 0,
            right: 0,
            bottom: 44,
        };
        assert_eq!(sheet_rect(&bar, 1.0).left, -2560 + 760);
    }
}

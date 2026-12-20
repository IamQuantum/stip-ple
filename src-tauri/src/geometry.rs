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
pub const SHEET_HEIGHT_DIP: f64 = 640.0;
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!((s.width(), s.left, s.top, s.height()), (1040, 440, 52, 640));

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

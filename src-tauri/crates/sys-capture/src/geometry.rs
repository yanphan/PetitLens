//! Pixel regions inside a captured monitor frame.

/// A rectangle in screen coordinates (physical pixels), right and bottom exclusive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenRect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// A rectangle in frame pixels, relative to the top-left corner of the captured monitor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Region {
    /// The part of this region inside a `width` x `height` frame, or `None` when nothing
    /// of it is inside.
    pub fn clamped(self, width: u32, height: u32) -> Option<Region> {
        if self.x >= width || self.y >= height || self.w == 0 || self.h == 0 {
            return None;
        }
        Some(Region {
            x: self.x,
            y: self.y,
            w: self.w.min(width - self.x),
            h: self.h.min(height - self.y),
        })
    }
}

/// Where the game's client area sits inside the captured monitor frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameArea {
    /// The client area relative to the monitor, cut to the monitor's bounds.
    pub region: Region,
    /// False when the client area fills the whole monitor (borderless or maximized
    /// without a frame), true for a framed window.
    pub windowed: bool,
}

/// Smallest client area treated as a visible game window; anything smaller is a
/// minimized window or one that lies almost entirely on another monitor.
const MIN_CLIENT: (u32, u32) = (64, 36);

/// The game's client area inside `monitor`, both in screen coordinates.
pub fn game_area(monitor: ScreenRect, client: ScreenRect) -> Option<GameArea> {
    let left = client.left.clamp(monitor.left, monitor.right);
    let top = client.top.clamp(monitor.top, monitor.bottom);
    let right = client.right.clamp(monitor.left, monitor.right);
    let bottom = client.bottom.clamp(monitor.top, monitor.bottom);
    let w = (right - left).max(0) as u32;
    let h = (bottom - top).max(0) as u32;
    if w < MIN_CLIENT.0 || h < MIN_CLIENT.1 {
        return None;
    }
    let region = Region {
        x: (left - monitor.left) as u32,
        y: (top - monitor.top) as u32,
        w,
        h,
    };
    let fills = left == monitor.left
        && top == monitor.top
        && right == monitor.right
        && bottom == monitor.bottom;
    Some(GameArea {
        region,
        windowed: !fills,
    })
}

#[cfg(test)]
mod tests {
    use super::{GameArea, Region, ScreenRect, game_area};

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRect {
        ScreenRect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn region(x: u32, y: u32, w: u32, h: u32) -> Region {
        Region { x, y, w, h }
    }

    #[test]
    fn borderless_fills_the_monitor() {
        let monitor = rect(0, 0, 1920, 1080);
        assert_eq!(
            game_area(monitor, monitor),
            Some(GameArea {
                region: region(0, 0, 1920, 1080),
                windowed: false
            })
        );
    }

    #[test]
    fn windowed_client_is_relative_to_the_monitor() {
        // Measured in phase 0: windowed client (9,38)-(1911,1042) on a 1920x1080 monitor.
        let area = game_area(rect(0, 0, 1920, 1080), rect(9, 38, 1911, 1042)).unwrap();
        assert_eq!(area.region, region(9, 38, 1902, 1004));
        assert!(area.windowed);
    }

    #[test]
    fn secondary_monitor_offsets_are_removed() {
        let monitor = rect(-1920, 0, 0, 1080);
        let area = game_area(monitor, rect(-1900, 40, -100, 1000)).unwrap();
        assert_eq!(area.region, region(20, 40, 1800, 960));
    }

    #[test]
    fn window_partly_off_the_monitor_is_cut() {
        let area = game_area(rect(0, 0, 1920, 1080), rect(1000, -50, 2500, 900)).unwrap();
        assert_eq!(area.region, region(1000, 0, 920, 900));
    }

    #[test]
    fn minimized_or_other_monitor_gives_none() {
        let monitor = rect(0, 0, 1920, 1080);
        // Minimized windows report a client area of zero size at (-32000, -32000).
        assert_eq!(
            game_area(monitor, rect(-32000, -32000, -32000, -32000)),
            None
        );
        assert_eq!(game_area(monitor, rect(1900, 0, 3800, 1080)), None);
    }

    #[test]
    fn clamp_keeps_regions_inside_the_frame() {
        assert_eq!(
            region(1800, 1000, 300, 200).clamped(1920, 1080),
            Some(region(1800, 1000, 120, 80))
        );
        assert_eq!(region(1920, 0, 10, 10).clamped(1920, 1080), None);
        assert_eq!(region(0, 0, 0, 10).clamped(1920, 1080), None);
        assert_eq!(
            region(0, 0, 50, 50).clamped(1920, 1080),
            Some(region(0, 0, 50, 50))
        );
    }
}

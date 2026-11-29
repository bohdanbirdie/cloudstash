//! Cloudstash's colour tokens in OKLCH: pure greys, one blue accent used rarely, red for destructive
//! actions, green and amber for status. Before adding or using a colour, read the rules in
//! `context/01-product/spec.md` § Colour and Depth (why: `.decisions/0002-use-greys-with-one-blue-accent.md` there).
//! `_10` and `_20` are the same colour at 10% and 20% opacity.

use rune::{Color, oklch, oklcha};

/// Some tokens have no consumer yet; they are here so new surfaces take colours from one place.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub background: Color,
    pub card: Color,
    pub card_foreground: Color,
    pub foreground_10: Color,
    /// The one filled main action, and "on" states. White text passes 4.5:1 on it.
    pub primary: Color,
    pub primary_foreground: Color,
    /// Top and bottom of the main button's barely visible gradient.
    pub primary_top: Color,
    pub primary_bottom: Color,
    /// The keyboard focus ring: the accent, which marks "you are here".
    pub focus: Color,
    /// The accent as text or an icon directly on the background.
    pub accent_text: Color,
    pub accent_tint: Color,
    pub muted: Color,
    pub muted_foreground: Color,
    pub hint_foreground: Color,
    /// Destructive text and icons on the background.
    pub destructive: Color,
    pub destructive_10: Color,
    pub destructive_20: Color,
    /// A filled destructive button and its label.
    pub destructive_fill: Color,
    pub destructive_fill_foreground: Color,
    pub success: Color,
    pub warning: Color,
    pub border: Color,
    pub selected: Color,
    pub field: Color,
    /// The outline button's fill: none on light, a faint white on dark.
    pub outline_fill: Color,
    /// The shadow under a small raised card: faint in dark, where depth comes from the border.
    pub shadow: Color,
    /// The soft square behind a site's mark where a link has no picture.
    pub mark: Color,
    /// A tooltip's surface: a step above the content card in dark, white in light.
    pub popover: Color,
}

/// The keyboard focus ring's width and its gap outside the control, in points.
pub const FOCUS_RING: (f32, f32) = (2.0, 2.0);

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            background: oklch(0.15, 0.0, 0.0),
            card: oklch(0.19, 0.0, 0.0),
            card_foreground: oklch(0.93, 0.0, 0.0),
            foreground_10: oklcha(0.93, 0.0, 0.0, 0.1),
            primary: oklch(0.545, 0.19, 254.0),
            focus: oklch(0.545, 0.19, 254.0),
            primary_foreground: oklch(0.99, 0.0, 0.0),
            primary_top: oklch(0.56, 0.19, 254.0),
            primary_bottom: oklch(0.53, 0.19, 254.0),
            accent_text: oklch(0.73, 0.14, 254.0),
            accent_tint: oklcha(0.73, 0.14, 254.0, 0.16),
            muted: oklch(0.24, 0.0, 0.0),
            muted_foreground: oklch(0.72, 0.0, 0.0),
            hint_foreground: oklch(0.6, 0.0, 0.0),
            destructive: oklch(0.74, 0.16, 25.0),
            destructive_10: oklcha(0.74, 0.16, 25.0, 0.1),
            destructive_20: oklcha(0.74, 0.16, 25.0, 0.2),
            destructive_fill: oklch(0.62, 0.2, 25.0),
            destructive_fill_foreground: oklch(0.99, 0.0, 0.0),
            success: oklch(0.78, 0.15, 155.0),
            warning: oklch(0.82, 0.14, 80.0),
            border: oklcha(1.0, 0.0, 0.0, 0.08),
            selected: oklcha(1.0, 0.0, 0.0, 0.07),
            field: oklcha(1.0, 0.0, 0.0, 0.05),
            outline_fill: oklcha(1.0, 0.0, 0.0, 0.15 * 0.3),
            shadow: oklcha(0.0, 0.0, 0.0, 0.16),
            mark: oklcha(1.0, 0.0, 0.0, 0.06),
            popover: oklch(0.235, 0.0, 0.0),
        }
    } else {
        Palette {
            background: oklch(0.985, 0.0, 0.0),
            card: oklch(1.0, 0.0, 0.0),
            card_foreground: oklch(0.2, 0.0, 0.0),
            foreground_10: oklcha(0.2, 0.0, 0.0, 0.1),
            primary: oklch(0.545, 0.19, 254.0),
            focus: oklch(0.545, 0.19, 254.0),
            primary_foreground: oklch(0.99, 0.0, 0.0),
            primary_top: oklch(0.56, 0.19, 254.0),
            primary_bottom: oklch(0.53, 0.19, 254.0),
            accent_text: oklch(0.5, 0.19, 254.0),
            accent_tint: oklcha(0.5, 0.19, 254.0, 0.16),
            muted: oklch(0.97, 0.0, 0.0),
            muted_foreground: oklch(0.44, 0.0, 0.0),
            hint_foreground: oklch(0.52, 0.0, 0.0),
            destructive: oklch(0.52, 0.2, 27.0),
            destructive_10: oklcha(0.52, 0.2, 27.0, 0.1),
            destructive_20: oklcha(0.52, 0.2, 27.0, 0.2),
            destructive_fill: oklch(0.53, 0.21, 27.0),
            destructive_fill_foreground: oklch(0.99, 0.0, 0.0),
            success: oklch(0.48, 0.13, 155.0),
            warning: oklch(0.5, 0.11, 70.0),
            border: oklcha(0.0, 0.0, 0.0, 0.08),
            selected: oklcha(0.0, 0.0, 0.0, 0.06),
            field: oklcha(0.0, 0.0, 0.0, 0.045),
            outline_fill: Color::TRANSPARENT,
            shadow: oklcha(0.0, 0.0, 0.0, 0.08),
            mark: oklcha(0.0, 0.0, 0.0, 0.05),
            popover: oklch(1.0, 0.0, 0.0),
        }
    }
}

/// Colours over pictures and video, the same in both themes: the dark stage they sit on and white
/// controls over a shade, so the controls read over any picture.
#[derive(Clone, Copy, Debug)]
pub struct Media {
    /// Behind a video, around the picture where it doesn't fill its frame.
    pub letterbox: Color,
    /// The picture viewer's stage and its bars.
    pub stage: Color,
    /// The controls' glyphs, their time and the played part of the line.
    pub on: Color,
    /// A control under the pointer.
    pub hover: Color,
    /// The part of the line still to play.
    pub track: Color,
    /// The shade under the controls at the video's edge, clearing towards its middle.
    pub shade: Color,
    /// The round play button over a video's first picture, and its ring.
    pub play: Color,
    pub play_ring: Color,
}

pub fn media() -> Media {
    Media {
        letterbox: Color::BLACK,
        stage: oklch(0.1, 0.0, 0.0),
        on: Color::WHITE,
        hover: oklcha(1.0, 0.0, 0.0, 0.16),
        track: oklcha(1.0, 0.0, 0.0, 0.35),
        shade: oklcha(0.0, 0.0, 0.0, 0.6),
        play: oklcha(0.0, 0.0, 0.0, 0.55),
        play_ring: oklcha(1.0, 0.0, 0.0, 0.28),
    }
}

/// A Space's colour from its hue. Every hue gets the same lightness, so no Space is louder than another.
pub fn space(dark: bool, hue: f32) -> Color {
    if dark { oklch(0.74, 0.13, hue) } else { oklch(0.6, 0.15, hue) }
}

//! The app's one tooltip, as Linear's: a small quiet label beside a control, its shortcut as
//! keycaps after the text. The first waits [`DELAY`]; while one shows, or for [`WARM`] after it
//! hides, the next one shows at once. A press, a key or a scroll hides it, and it takes no input.
//! Keyboard focus shows it at once. It opens under its control, or on the side asked for, and
//! flips or shifts to stay inside the window. Rune draws it (`HelpLook`); the look comes from
//! `theme.rs`. Give a control one with `.tip(Tip::new("Back").shortcut("Esc"))`, never with
//! `El::help` directly, and call [`install`] in every window's view.

use std::sync::Mutex;

use rune::{Cx, El, HelpLook, Shadow, Side, TextStyle};

/// Seconds the pointer rests on a control before its tooltip shows.
pub const DELAY: f64 = 0.5;
/// Seconds after a tooltip hides during which the next one shows with no wait.
pub const WARM: f64 = 0.4;
/// Seconds the tooltip fades in and out; Reduce Motion skips the fade.
const FADE: (f64, f64) = (0.12, 0.08);

/// A keycap's corners; the tooltip's are this plus its padding, so the two stay concentric.
const KEYCAP_RADIUS: f32 = 3.0;
/// Points above and below a line of the tooltip, keycaps included.
const PAD_Y: f32 = 4.0;
/// Even-width figures, so `⌘1` and `⌘4` keycaps are one size.
const TABULAR: &str = "'tnum' 1";

/// The tooltip text a headless snapshot keeps showing (`hold_open`).
static HELD: Mutex<Option<&'static str>> = Mutex::new(None);

/// Draws every tooltip in this window as the app's own, in its theme.
pub fn install<S>(cx: &mut Cx<S>) {
    cx.help_look(look(cx.system_dark()));
}

pub fn look(dark: bool) -> HelpLook {
    let t = crate::theme::palette(dark);
    HelpLook::system(dark)
        .fill(t.popover)
        .ink(t.card_foreground)
        .ring(0.0, t.border)
        .shadows([
            Shadow { spread: 1.0, color: t.border, ..Shadow::default() },
            Shadow { y: 1.0, blur: 2.0, color: t.shadow, ..Shadow::default() },
            Shadow { y: 4.0, blur: 12.0, color: t.shadow, ..Shadow::default() },
        ])
        .radius(KEYCAP_RADIUS + PAD_Y)
        .padding(8.0, PAD_Y)
        .font(TextStyle::new(12.0, 500.0).lh(16.0).features(TABULAR))
        .max_width(Some(280.0))
        .gap(6.0)
        .margin(8.0)
        .delay(DELAY)
        .skip_delay(WARM)
        .on_focus(true)
        .fade(FADE.0, FADE.1, 0.97)
        .keycaps(t.foreground_10, t.muted_foreground, TextStyle::new(11.0, 500.0).lh(11.0).features(TABULAR), false)
        .keycap_shape(16.0, 4.0, KEYCAP_RADIUS, 2.0, 6.0)
}

/// What a control's tooltip says: `Tip::new("Hide sidebar").shortcut("⌘B").side(Side::Right)`.
pub struct Tip {
    text: String,
    keys: Vec<String>,
    side: Option<Side>,
}

impl Tip {
    pub fn new(text: impl Into<String>) -> Tip {
        Tip { text: text.into(), keys: Vec::new(), side: None }
    }
    /// The shortcut, as the menu bar writes it (`"⇧⌘B"`, `"Esc"`, `"Ctrl+Shift+B"`): one
    /// keycap per key.
    pub fn shortcut(mut self, shortcut: &str) -> Tip {
        self.keys = keycaps(shortcut);
        self
    }
    /// The side it opens on, in place of under the control. No control asks for one yet.
    #[allow(dead_code)]
    pub fn side(mut self, side: Side) -> Tip {
        self.side = Some(side);
        self
    }
}

pub trait WithTip {
    fn tip(self, tip: Tip) -> El;
}

impl WithTip for El {
    fn tip(self, tip: Tip) -> El {
        let held = HELD.lock().is_ok_and(|held| *held == Some(tip.text.as_str()));
        let e = self.help(tip.text).help_keys(tip.keys).help_open(held);
        match tip.side {
            Some(side) => e.help_side(side),
            None => e,
        }
    }
}

/// Keeps the tooltip that says `text` showing, for a headless snapshot of it.
pub fn hold_open(text: &'static str) {
    if let Ok(mut held) = HELD.lock() {
        *held = Some(text);
    }
}

/// `"⇧⌘B"` as `["⇧", "⌘", "B"]`, `"Ctrl+Shift+B"` as `["Ctrl", "Shift", "B"]`.
fn keycaps(shortcut: &str) -> Vec<String> {
    if shortcut.len() > 1 && shortcut.contains('+') {
        return shortcut.split('+').filter(|k| !k.is_empty()).map(str::to_owned).collect();
    }
    let mut keys = Vec::new();
    let mut rest = shortcut;
    while let Some(c) = rest.chars().next().filter(|c| "⌃⌥⇧⌘".contains(*c)) {
        keys.push(c.to_string());
        rest = &rest[c.len_utf8()..];
    }
    if !rest.is_empty() {
        keys.push(rest.to_owned());
    }
    keys
}

#[cfg(test)]
mod tests {
    use rune::{Env, Key, KeyEvent, Mods, Runtime, el};

    use super::*;

    /// Two neighbouring buttons and one far off, each with a tooltip.
    fn view(_: &(), cx: &mut Cx<()>) -> El {
        install(cx);
        let button = |key: &'static str, x: f32, y: f32, tip: Tip| {
            el().key(key)
                .role("button")
                .label(key)
                .focusable(true)
                .size(28.0, 28.0)
                .pin(Some(x), Some(y), None, None)
                .on_press(|_: &mut ()| {})
                .tip(tip)
        };
        el().w_full()
            .h_full()
            .scroll(rune::ScrollSpec::default())
            .child(el().w_full().h(2000.0))
            .child(button("back", 20.0, 20.0, Tip::new("Back").shortcut("Esc")))
            .child(button("next", 52.0, 20.0, Tip::new("Next")))
            .child(button("foot", 200.0, 266.0, Tip::new("Foot")))
            .child(button("edge", 286.0, 120.0, Tip::new("A label wider than the room left").side(Side::Right)))
    }

    fn runtime() -> Runtime<()> {
        let mut rt = Runtime::new((), view, (320.0, 300.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    fn rect(rt: &Runtime<()>, key: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).target
    }

    /// The pointer onto the middle of `key`, and one frame.
    fn hover(rt: &mut Runtime<()>, key: &str) {
        let r = rect(rt, key);
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.frame(FRAME);
    }

    /// The pointer onto empty window, and one frame.
    fn away(rt: &mut Runtime<()>) {
        rt.pointer_move(160.0, 150.0);
        rt.frame(FRAME);
    }

    const FRAME: f64 = 1.0 / 60.0;

    fn shown(rt: &Runtime<()>) -> Option<String> {
        rt.help_tooltip().map(|(text, _)| text.to_owned())
    }

    #[test]
    fn the_first_tooltip_waits_for_the_delay() {
        let mut rt = runtime();
        hover(&mut rt, "back");
        rt.frame(DELAY - 0.1);
        assert_eq!(shown(&rt), None, "not before the delay");
        rt.frame(0.1);
        assert_eq!(shown(&rt).as_deref(), Some("Back Esc"), "the label and its shortcut");
    }

    #[test]
    fn a_neighbour_shows_at_once_while_warm_and_waits_again_once_cool() {
        let mut rt = open_on_back();
        hover(&mut rt, "next");
        assert_eq!(shown(&rt).as_deref(), Some("Next"), "straight from one to the next");

        away(&mut rt);
        assert_eq!(shown(&rt), None, "off every control it hides");
        rt.frame(WARM - 0.15);
        hover(&mut rt, "back");
        assert_eq!(shown(&rt).as_deref(), Some("Back Esc"), "back within the warm window: no wait");

        away(&mut rt);
        rt.frame(WARM + 0.1);
        hover(&mut rt, "next");
        assert_eq!(shown(&rt), None, "cooled down: the wait is back");
        rt.frame(DELAY);
        assert_eq!(shown(&rt).as_deref(), Some("Next"));
    }

    fn open_on_back() -> Runtime<()> {
        let mut rt = runtime();
        hover(&mut rt, "back");
        rt.frame(DELAY);
        assert!(shown(&rt).is_some());
        rt
    }

    #[test]
    fn a_press_a_key_or_a_scroll_hides_it_until_the_pointer_leaves() {
        let (x, y) = (34.0, 34.0);
        let mut rt = open_on_back();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(FRAME);
        assert_eq!(shown(&rt), None, "a press hides it");
        rt.frame(2.0);
        assert_eq!(shown(&rt), None, "and it stays hidden while the pointer stays");

        let mut rt = open_on_back();
        rt.key(KeyEvent { key: Key::Text("j".to_owned()), mods: Mods::default() });
        rt.frame(FRAME);
        assert_eq!(shown(&rt), None, "a key hides it");

        let mut rt = open_on_back();
        rt.wheel(x, y, 40.0);
        rt.frame(FRAME);
        assert_eq!(shown(&rt), None, "a scroll hides it");
    }

    #[test]
    fn keyboard_focus_shows_it_at_once() {
        let mut rt = runtime();
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        assert_eq!(shown(&rt).as_deref(), Some("Back Esc"));
    }

    #[test]
    fn it_opens_under_its_control_and_flips_or_shifts_to_stay_inside() {
        let mut rt = runtime();
        hover(&mut rt, "back");
        rt.frame(DELAY);
        let (b, tip) = (rect(&rt, "back"), rt.help_tooltip().unwrap().1);
        assert_eq!(tip[1], b[1] + b[3] + 6.0, "6 points under it");

        let mut rt = runtime();
        hover(&mut rt, "foot");
        rt.frame(DELAY);
        let (f, tip) = (rect(&rt, "foot"), rt.help_tooltip().unwrap().1);
        assert!(tip[1] + tip[3] <= f[1], "no room under it, so over it: {tip:?} {f:?}");

        let mut rt = runtime();
        hover(&mut rt, "edge");
        rt.frame(DELAY);
        let tip = rt.help_tooltip().unwrap().1;
        assert!(tip[0] >= 8.0 && tip[0] + tip[2] <= 320.0 - 8.0, "kept 8 points inside the window: {tip:?}");
    }

    #[test]
    fn a_shortcut_becomes_one_keycap_a_key() {
        assert_eq!(keycaps("⇧⌘B"), ["⇧", "⌘", "B"]);
        assert_eq!(keycaps("⌘,"), ["⌘", ","]);
        assert_eq!(keycaps("Esc"), ["Esc"]);
        assert_eq!(keycaps("Ctrl+Shift+B"), ["Ctrl", "Shift", "B"]);
        assert_eq!(keycaps("+"), ["+"]);
        assert!(keycaps("").is_empty());
    }
}

//! A page's pictures shown over the whole window, on a black stage between the app's own
//! toolbar (the zoom and the way to the browser) and, under the picture, which
//! one of the page's this is. The picture grows out of its tile and goes back into it. A pinch,
//! ⌘ + and ⌘ − zoom it, a drag or a scroll pans it and a double-click shows it at its own
//! size. ← and →, a sideways drag or swipe, or the arrows under the picture step through the
//! page's pictures, which slide. Esc or a click beside the picture closes it. A right click on
//! a picture, here or in the page, offers to copy it.

use std::cell::Cell;

use rune::{
    ClipboardContent, ClipboardImage, Cursor, Drag, El, GesturePhase, Icon, Key, KeyEvent, MagnifyEvent, Phase, PointerPress, PopupItem, PopupMenu,
    Spring, SurfaceFit, Transition, Tx, WheelEvent, el, icon, row, text,
};
use rune_kit::image_zoom::math::{self, FIT_VIEW, ZoomBounds, ZoomView};

use crate::State;
use crate::images::{self, Request};
use crate::shell::{BACK, BROWSER, CRUMB_H, DIM, FORWARD, GROW, WHOLE, font, look};
use crate::tooltip::{Tip, WithTip};

/// The picture shown big, sharper than the copy its tile shows: at most this many pixels a side.
const SHARP: (u32, u32) = (2048, 2048);
/// A small picture grows to fill the stage, to at most this many points a pixel.
const GROWS: f32 = 2.0;
/// The pictures slide to the next on this.
const SLIDE: Spring = Spring::new(0.34, 0.0);
/// A sideways drag or swipe this long steps to the next picture.
const PULL: f32 = 64.0;
/// The band under the picture that says which one it is, and the space left there without it.
const PAGER: f32 = 48.0;
const FOOT: f32 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub url: String,
    /// In pixels; zeros when X didn't say.
    pub size: (u32, u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lightbox {
    pub pictures: Vec<Picture>,
    pub at: usize,
}

/// How the picture on the stage is zoomed and panned, and the gesture under way.
pub struct PictureZoom {
    view: ZoomView,
    /// What the last view measured: the fitted picture and the stage, and how far the fit
    /// scales the picture from its pixels.
    bounds: Cell<ZoomBounds>,
    fit: Cell<f32>,
    /// How far down the stage the picture's part of it starts.
    top: Cell<f32>,
    /// Where the pointer last was in a pan.
    last: [f32; 2],
    /// How far a sideways drag has pulled the pictures.
    pull: f32,
    /// A sideways swipe gathered toward a step, and whether it has stepped already.
    swipe: (f32, bool),
}

impl Default for PictureZoom {
    fn default() -> Self {
        PictureZoom {
            view: FIT_VIEW,
            bounds: Cell::default(),
            fit: Cell::new(1.0),
            top: Cell::new(0.0),
            last: [0.0; 2],
            pull: 0.0,
            swipe: (0.0, false),
        }
    }
}

impl PictureZoom {
    fn zoomed(&self) -> bool {
        self.view.scale > 1.0
    }

    /// `at` on the stage, from its middle.
    fn centred(&self, at: [f32; 2]) -> [f32; 2] {
        let b = self.bounds.get();
        [at[0] - b.viewport_width / 2.0, at[1] - self.top.get() - b.viewport_height / 2.0]
    }

    fn hits(&self, at: [f32; 2]) -> bool {
        let (b, v) = (self.bounds.get(), self.view);
        let [x, y] = self.centred(at);
        (x - v.x).abs() <= b.width * v.scale / 2.0 && (y - v.y).abs() <= b.height * v.scale / 2.0
    }

    fn zoom_by(&mut self, factor: f32, about: [f32; 2]) {
        self.view = math::zoom_at(self.view, self.view.scale * factor, about, &self.bounds.get());
    }

    /// The picture at its own size about `about`, or fitted again.
    fn detail(&mut self, about: [f32; 2]) {
        self.view = if self.zoomed() { FIT_VIEW } else { math::zoom_at(self.view, math::detail_scale(self.fit.get()), about, &self.bounds.get()) };
    }
}

/// What a picture's tile and the picture on the stage share, so one grows into the other.
pub fn flight(url: &str) -> String {
    format!("x-picture-{url}")
}

/// A picture in the page that opens on the stage: it leaves its place while the stage is up and
/// comes back to it with these `corners`.
pub fn still(s: &State, key: String, url: &str, corners: [f32; 4]) -> Option<El> {
    s.lightbox.is_none().then(|| {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .key(key)
            .matched(flight(url))
            .matched_motion(GROW)
            .corners(corners)
            .pixels_fit(&images::picture(&Request::whole(url, WHOLE)), SurfaceFit::Fill)
    })
}

/// A right click on `el` offers to copy the picture at `url`, the sharpest copy that has
/// loaded, or its address.
pub fn menu(el: El, url: &str) -> El {
    let url = url.to_owned();
    el.on_secondary_press(move |_: &mut State, at: PointerPress, tx: &mut Tx| {
        let url = url.clone();
        let menu = PopupMenu::new().item(PopupItem::new("copy", "Copy Image")).item(PopupItem::new("address", "Copy Image Address"));
        tx.popup_menu(menu, at, move |_: &mut State, picked, tx| match picked {
            Some("copy") => {
                let copy = [SHARP, WHOLE].into_iter().find_map(|size| {
                    images::picture(&Request::whole(&url, size)).with_rgba(|w, h, rgba| ClipboardImage::from_rgba(w, h, rgba)).flatten()
                });
                if let Some(image) = copy {
                    tx.copy_rich(ClipboardContent::default().with_image(image));
                }
            }
            Some("address") => tx.copy(url),
            _ => {}
        });
    })
}

/// The copies the stage shows, which stay in memory while it's up: every picture as its tile
/// has it and the one in front sharper.
pub fn held(lb: &Lightbox) -> Vec<Request> {
    let whole = lb.pictures.iter().map(|p| Request::whole(&p.url, WHOLE));
    whole.chain(lb.pictures.get(lb.at).map(|p| Request::whole(&p.url, SHARP))).collect()
}

pub fn open(s: &mut State, pictures: Vec<Picture>, at: usize) {
    if let Some((_, player)) = &s.x_video {
        player.pause();
    }
    s.picture_zoom = PictureZoom::default();
    s.lightbox = Some(Lightbox { pictures, at });
}

fn close(s: &mut State) {
    s.lightbox = None;
    s.picture_zoom = PictureZoom::default();
}

fn go(s: &mut State, to: usize) {
    let Some(lb) = s.lightbox.as_mut().filter(|lb| to < lb.pictures.len() && to != lb.at) else { return };
    lb.at = to;
    s.picture_zoom = PictureZoom::default();
}

fn step(s: &mut State, by: isize) {
    if let Some(to) = s.lightbox.as_ref().map(|lb| lb.at.saturating_add_signed(by)) {
        go(s, to);
    }
}

/// Esc fits a zoomed picture first, then closes.
fn escape(s: &mut State, _: &mut Tx) {
    if s.picture_zoom.zoomed() { s.picture_zoom.view = FIT_VIEW } else { close(s) }
}

/// A press on the stage: a drag pans a zoomed picture and pulls a fitted one toward the next, a
/// click beside the picture closes it and a double-click on it shows it at its own size.
fn press(s: &mut State, d: &mut Drag, _: &mut Tx) {
    let at = [d.x, d.y];
    let z = &mut s.picture_zoom;
    match d.phase {
        Phase::Down => z.last = at,
        Phase::Move if z.zoomed() => {
            z.view = math::pan_by(z.view, [at[0] - z.last[0], at[1] - z.last[1]], &z.bounds.get());
            z.last = at;
        }
        Phase::Move => z.pull = d.dx,
        Phase::Up => {
            let pulled = std::mem::take(&mut z.pull);
            if d.cancelled() {
                return;
            }
            if d.dx.hypot(d.dy) < 4.0 {
                if !z.hits(at) {
                    close(s);
                } else if d.clicks == 2 {
                    let about = z.centred(at);
                    z.detail(about);
                }
            } else if pulled.abs() > PULL {
                step(s, if pulled < 0.0 { 1 } else { -1 });
            }
        }
    }
}

/// A scroll pans a zoomed picture, zooms with ⌘ held, and steps a fitted one once a swipe.
fn wheel(s: &mut State, e: WheelEvent, tx: &mut Tx) -> bool {
    let z = &mut s.picture_zoom;
    if e.mods.ctrl || e.mods.cmd {
        let about = z.centred([e.x, e.y]);
        z.zoom_by(math::wheel_zoom_factor(-e.dy), about);
        tx.instant();
    } else if z.zoomed() {
        z.view = math::pan_by(z.view, [e.dx, e.dy], &z.bounds.get());
        tx.instant();
    } else {
        if !e.momentum && !matches!(e.phase, GesturePhase::Moved) {
            z.swipe = (0.0, false);
        }
        if e.momentum || z.swipe.1 {
            return true;
        }
        z.swipe.0 += e.dx;
        if z.swipe.0.abs() > PULL {
            let by = if z.swipe.0 < 0.0 { 1 } else { -1 };
            z.swipe = (0.0, true);
            step(s, by);
            s.picture_zoom.swipe.1 = true;
        }
    }
    true
}

fn magnify(s: &mut State, e: MagnifyEvent, tx: &mut Tx) -> bool {
    let z = &mut s.picture_zoom;
    let delta = if e.wheel { -e.delta * 200.0 } else { -100.0 * (1.0 + e.delta).max(0.01).ln() };
    let about = z.centred([e.x, e.y]);
    z.zoom_by(math::wheel_zoom_factor(delta), about);
    tx.instant();
    true
}

fn key(s: &mut State, e: &KeyEvent, _: &mut Tx) -> bool {
    match &e.key {
        Key::Left => step(s, -1),
        Key::Right => step(s, 1),
        Key::Command('=' | '+') => s.picture_zoom.zoom_by(math::STEP, [0.0, 0.0]),
        Key::Command('-' | '_') => s.picture_zoom.zoom_by(1.0 / math::STEP, [0.0, 0.0]),
        Key::Command('0') => s.picture_zoom.view = FIT_VIEW,
        _ => return false,
    }
    true
}

/// The stage over a `window` of points. `bar` is where the opened link's toolbar is in it and
/// `lead` where that toolbar's first control starts, so the stage's own sits in its place.
pub fn view(s: &State, lb: &Lightbox, window: [f32; 2], bar: [f32; 4], lead: f32) -> El {
    let [w, h] = window;
    let z = &s.picture_zoom;
    let (at, count) = (lb.at.min(lb.pictures.len().saturating_sub(1)), lb.pictures.len());
    let layer = || el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    // The picture has what's between the toolbar and the pager, so neither ever lies over it.
    let top = bar[1] + bar[3];
    let foot = if count > 1 { PAGER } else { FOOT };
    let room = (h - top - foot).max(1.0);
    z.top.set(top);
    let pages: Vec<El> = lb
        .pictures
        .iter()
        .enumerate()
        .map(|(i, p)| {
            // A picture whose size nobody said has its loaded copy's.
            let copy = images::picture(&Request::whole(&p.url, WHOLE));
            let size = if p.size.0 > 0 && p.size.1 > 0 { p.size } else { copy.size() };
            let known = size.0 > 0 && size.1 > 0;
            let [nw, nh] = if known { [size.0 as f32, size.1 as f32] } else { [1600.0, 1000.0] };
            let k = (w / nw).min(room / nh).min(GROWS);
            let (fw, fh) = (nw * k, nh * k);
            let v = if i == at {
                let bounds = ZoomBounds { width: fw, height: fh, viewport_width: w, viewport_height: room, max_scale: math::max_scale(k) };
                z.fit.set(k);
                z.bounds.set(bounds);
                math::clamp_view(z.view, &bounds)
            } else {
                FIT_VIEW
            };
            let (pw, ph) = (fw * v.scale, fh * v.scale);
            let fit = if known { SurfaceFit::Fill } else { SurfaceFit::Fit };
            let picture = el()
                .key(format!("viewer-picture-{i}"))
                .absolute(w / 2.0 + v.x - pw / 2.0, top + room / 2.0 + v.y - ph / 2.0)
                .size(pw, ph)
                .corners([0.0; 4])
                .pixels_fit(&copy, fit)
                .children((i == at).then(|| layer().pixels_fit(&images::picture(&Request::whole(&p.url, SHARP)), fit)));
            let picture = if i == at { picture.matched(flight(&p.url)).matched_motion(GROW) } else { picture };
            el().key(format!("viewer-page-{i}")).size(w, h).child(picture)
        })
        .collect();
    // Past the first and the last picture a pull gives, a little.
    let end = (at == 0 && z.pull > 0.0) || (at + 1 == count && z.pull < 0.0);
    let pull = z.pull * if end { 0.3 } else { 1.0 };
    let strip = row().key("viewer-strip").absolute(pull - at as f32 * w, 0.0).size(count as f32 * w, h).motion(SLIDE).children(pages);
    // The app's toolbar in the opened link's toolbar's place, with the zoom and the way to the
    // browser at its far end; Esc or a click beside the picture is the way back. It and the pager are bands
    // of the stage, over a zoomed picture, so they read the same over any picture.
    let l = look(true);
    let stage = crate::theme::media().stage;
    let button = |key: &str, label: &str, shortcut: &str, on: bool| {
        let b = row().key(key.to_owned()).role("button").label(label.to_owned()).h(CRUMB_H).min_w(CRUMB_H).center().radius(8.0);
        if on { b.focusable(true).hover(l.hover).press_scale(0.96).cursor(Cursor::Pointer).tip(Tip::new(label).shortcut(shortcut)) } else { b }
    };
    let glyph = |glyph: &'static Icon, on: bool| icon(glyph, 14.0).color(if on { l.fg } else { l.fg3.alpha(0.5) });
    let small = font(12.5, 400.0).features("'tnum' 1");
    let level = button("viewer-level", if z.zoomed() { "Fit the picture" } else { "Show at full size" }, if z.zoomed() { "⌘0" } else { "" }, true)
        .min_w(48.0)
        .px(8.0)
        .child(text(format!("{}%", (z.view.scale * z.fit.get() * 100.0).round() as u32)).font(small.clone()).color(l.fg))
        .on_press(|s: &mut State| s.picture_zoom.detail([0.0, 0.0]));
    let url = lb.pictures.get(at).map(|p| p.url.clone()).unwrap_or_default();
    let menu_url = url.clone();
    let browser = button("viewer-browser", "Open the picture in the browser", "", true)
        .child(glyph(&BROWSER, true))
        .on_press(move |_: &mut State| crate::open_link(&url));
    let bar = row()
        .key("viewer-bar")
        .absolute(bar[0], bar[1])
        .size(bar[2], bar[3])
        .pl(lead)
        .pr(12.0)
        .gap(2.0)
        .center_y()
        .child(el().grow(1.0))
        .child(level)
        .child(browser);
    let pager = (count > 1).then(|| {
        let (first, last) = (at == 0, at + 1 == count);
        let step_to = |key: &str, label: &str, shortcut: &str, icon: &'static Icon, on: bool, by: isize| {
            let b = button(key, label, shortcut, on).child(glyph(icon, on));
            if on { b.on_press(move |s: &mut State| step(s, by)) } else { b }
        };
        row().key("viewer-pager").pin(Some(0.0), None, Some(0.0), Some(0.0)).h(PAGER).fill(stage).center().child(
            row()
                .gap(2.0)
                .center_y()
                .child(step_to("viewer-previous", "Previous picture", "←", &BACK, !first, -1))
                .child(text(format!("{} of {count}", at + 1)).font(small.clone()).color(l.fg).mx(8.0))
                .child(step_to("viewer-next", "Next picture", "→", &FORWARD, !last, 1)),
        )
    });
    // The controls sit inside the stage's body, so a press between them is still the stage's.
    let head = el().key("viewer-head").absolute(0.0, 0.0).size(w, top).fill(stage).child(bar);
    let body = el()
        .key("viewer-body")
        .absolute(0.0, 0.0)
        .size(w, h)
        .cursor(if z.zoomed() { Cursor::Grab } else { Cursor::Default })
        .on_drag(press)
        .on_wheel(wheel)
        .on_magnify(magnify)
        .child(strip)
        .child(head)
        .children(pager);
    let body = menu(body, &menu_url);
    el().key("viewer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .role("dialog")
        .label("Picture")
        .focusable(true)
        .no_focus_ring()
        .autofocus()
        .modal_tx(false, escape)
        .on_key(key)
        .transition(Transition::opacity().springs(DIM))
        .child(layer().key("viewer-stage").fill(stage))
        .child(body)
}

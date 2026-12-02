//! A link opened all the way: the reader page. The page is the original and nothing else, in one
//! centred column: where it's from, then what `crate::reader` read it as (`post` for an X post,
//! `page` for a link nothing reads yet). What the library holds about the link (its tags, its
//! summary, when it was saved) sits in `side`, a quiet column set apart by space alone, which the
//! toolbar puts away and which gives way when the window is too narrow for both.

mod lightbox;
mod page;
mod post;
mod screen;
mod side;
mod video;
mod worst;

use std::cell::RefCell;
use std::sync::OnceLock;

use rune::{Cursor, El, Icon, Live, ScrollFade, ScrollSpec, Transition, Tx, col, el, icon, row, text};
use rune_kit::ScrollBar;

pub use lightbox::{Lightbox, Picture, PictureZoom};
pub(super) use screen::leave as leave_screen;
pub use screen::{Link as ScreenLink, link as screen_link, window as screen_window};
pub use video::poll as poll_video;
pub use worst::VIDEO as WORST_VIDEO;

/// A page's picture, over the whole window; `bar` is where the opened link's toolbar is in it
/// and `lead` where that toolbar's first control starts.
pub(super) fn viewer(s: &State, window: [f32; 2], bar: [f32; 4], lead: f32) -> Option<El> {
    crate::images::hold(s.lightbox.as_ref().map(lightbox::held).unwrap_or_default());
    s.lightbox.as_ref().map(|lb| lightbox::view(s, lb, window, bar, lead))
}

use super::{
    BACK, BROWSER, CLOSE, CRUMB_H, DETAILS, DOWN, FADE, GROW, LINK, Look, OPENING, Reveal, UP, close_preview, divider_opacity, font, grown, kit,
    one_line, place_name, scroll_bar, shown, solid, step_page,
};
use crate::State;
use crate::livestore::library::LinkItem;
use crate::reader::Reading;
use crate::shell_kit::TOOLBAR_HEIGHT;
use crate::tooltip::{Tip, WithTip};

/// The reading column's widest, and the space on each side of it.
const COLUMN_W: f32 = 640.0;
const COLUMN_PAD: f32 = 32.0;
/// The space over the page's first line, which the details column shares, and under its last.
const TOP: f32 = 28.0;
/// Between the parts of a page: its first line, its heading, its text, its media.
const GAP: f32 = 16.0;
const BOTTOM: f32 = 140.0;
/// The details column gives way once the reading column beside it would be narrower than this.
const READING_MIN: f32 = 560.0;

/// The toolbar while a link is open all the way: back and forward, the way back to the list in
/// the title's place, so it moves as the title does when the sidebar opens or closes, the link's
/// place in the list, and the page's three actions. `fits` is whether there's room for the details
/// column, whose button rests while there isn't.
fn bar(s: &State, link: &LinkItem, lead: f32, fits: bool, l: &Look) -> El {
    let place = place_name(s.place);
    let button = |key: &str, glyph: &'static Icon, label: &str, shortcut: &str, on: bool| {
        let b = row()
            .key(key.to_owned())
            .role("button")
            .label(label.to_owned())
            .size(CRUMB_H, CRUMB_H)
            .center()
            .radius(8.0)
            .child(icon(glyph, 14.0).color(if on { l.fg2 } else { l.fg3.alpha(0.5) }));
        if on { b.focusable(true).hover(l.hover).press_scale(0.96).cursor(Cursor::Pointer).tip(Tip::new(label).shortcut(shortcut)) } else { b }
    };
    let to_list = row()
        .key("page-place")
        .role("button")
        .label(format!("Back to {place}"))
        .focusable(true)
        .h(CRUMB_H)
        .pl(4.0)
        .pr(8.0)
        .gap(4.0)
        .center_y()
        .radius(8.0)
        .hover(l.hover)
        .press_scale(0.96)
        .cursor(Cursor::Pointer)
        .tip(Tip::new(format!("Back to {place}")))
        .child(icon(&BACK, 14.0).color(l.fg2))
        .child(text(place).font(font(13.5, 500.0)).color(l.fg2))
        .on_press_tx(close_preview);
    let list = shown(s);
    let at = list.iter().position(|x| x.id == link.id);
    let position = at.map(|at| {
        let (first, last) = (at == 0, at + 1 >= list.len());
        row()
            .gap(2.0)
            .center_y()
            .child(text(format!("{} of {}", at + 1, list.len())).font(font(12.5, 400.0).features("'tnum' 1")).color(l.fg3).mr(4.0))
            .child(button("page-previous", &UP, "Previous link", "⌘↑", !first).on_press_tx(|s: &mut State, tx: &mut Tx| step_page(s, tx, -1)))
            .child(button("page-next", &DOWN, "Next link", "⌘↓", !last).on_press_tx(|s: &mut State, tx: &mut Tx| step_page(s, tx, 1)))
    });
    let url = link.url.clone();
    let browser = button("page-browser", &BROWSER, "Open in browser", "⌘↵", true).on_press(move |_: &mut State| crate::open_link(&url));
    let url = link.url.clone();
    let copy = button("page-copy", &LINK, "Copy link", "⇧⌘C", true).on_press_tx(move |_: &mut State, tx: &mut Tx| tx.copy(url.clone()));
    let details_name = if s.hide_details { "Show details" } else { "Hide details" };
    let details = button("page-details", &DETAILS, details_name, "⌘→", fits).on_press(|s: &mut State| s.hide_details = !s.hide_details);
    row()
        .key("opened-bar")
        .w_full()
        .h(TOOLBAR_HEIGHT)
        .pl(lead)
        .pr(12.0)
        .gap(2.0)
        .center_y()
        .window_drag()
        .child(to_list)
        .child(text("/").font(font(13.5, 400.0)).color(l.fg3).mx(2.0))
        .child(text(one_line(&link.title)).font(font(13.5, 500.0)).color(l.fg).truncate().min_w(0.0).shrink().px(6.0))
        .child(el().grow(1.0))
        .children(position)
        .child(copy.ml(10.0))
        .child(browser)
        .child(details)
}

thread_local! {
    /// The open link and how far its page and its details are scrolled.
    static SCROLLED: RefCell<(String, [f32; 2])> = const { RefCell::new((String::new(), [0.0; 2])) };
}

/// The line under the toolbar, which shows once the page or the details scroll under it, as the
/// library's does.
fn divider() -> &'static Live<f32> {
    static DIVIDER: OnceLock<Live<f32>> = OnceLock::new();
    DIVIDER.get_or_init(|| Live::new(0.0))
}

/// Notes that `link`'s page (0) or details (1) scrolled to `offset`; another link starts from the top.
fn scrolled(link: &str, which: usize, offset: f32) {
    let furthest = SCROLLED.with_borrow_mut(|(open, offsets)| {
        if open != link {
            *open = link.to_owned();
            *offsets = [0.0; 2];
        }
        offsets[which] = offset;
        offsets[0].max(offsets[1])
    });
    divider().set(divider_opacity(furthest));
}

/// The page's first line: where the link is from, which opens it in the browser, then a fact or
/// two about it, quieter.
fn source_line(link: &LinkItem, facts: &[String], l: &Look) -> El {
    let url = link.url.clone();
    let site = row()
        .role("link")
        .label(format!("Open {} in the browser", link.domain))
        .focusable(true)
        .min_w(0.0)
        .shrink()
        .gap(7.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .tip(Tip::new(link.url.clone()))
        .child(super::picture::site_icon(link, 14.0, l))
        .child(text(link.domain.clone()).font(font(13.0, 400.0)).color(l.fg2).truncate().min_w(0.0).shrink())
        .on_press(move |_: &mut State| crate::open_link(&url));
    facts.iter().fold(row().w_full().gap(7.0).center_y().child(site), |line, fact| {
        line.child(text("·").font(font(13.0, 400.0)).color(l.fg3)).child(text(fact.clone()).font(font(13.0, 400.0).features("'tnum' 1")).color(l.fg3))
    })
}

/// A link opened all the way, over the content under the toolbar, which shows the way back: the
/// reading column, which scrolls, beside the details column. `width` is how wide it last drew,
/// which says whether both fit. It takes every click on it, and the grid keeps its place
/// underneath for when it closes.
pub(super) fn opened(s: &State, link: &LinkItem, lead: f32, width: Option<f32>, l: &Look) -> El {
    let fixture = if crate::flavor::DEV { worst::case(s.fixture, link) } else { None };
    let (link, reading) = match &fixture {
        Some((link, reading)) => (link, reading.clone()),
        None => (link, crate::reader::read(&link.url)),
    };
    let content = match reading {
        Reading::Post(post) => post::view(s, link, &post, l),
        Reading::Loading => post::loading(link, l),
        Reading::Page => page::view(s, link, l),
    };
    let column = col().w_full().max_w(COLUMN_W + 2.0 * COLUMN_PAD).px(COLUMN_PAD).pt(TOP).pb(BOTTOM).child(content);
    let reading = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_fade(ScrollFade::strength(FADE).end_only())
        .on_scroll_offset({
            let id = link.id.clone();
            move |at| scrolled(&id, 0, at.offset[1])
        })
        .child(col().w_full().items_center().child(column))
        .key(format!("preview-text-{}", link.id))
        .scroll_bar_styled(scroll_bar(Reveal::Scroll, l));
    let reading = col().key("reader-reading").grow(1.0).min_w(0.0).h_full().child(reading);
    let fits = width.is_none_or(|w| w - side::WIDTH >= READING_MIN);
    let side = (!s.hide_details && fits).then(|| {
        let id = link.id.clone();
        side::view(link, TOP, move |offset| scrolled(&id, 1, offset), l).transition(Transition::asymmetric(Transition::opacity(), Transition::none()))
    });
    scrolled(&link.id, 1, if side.is_some() { SCROLLED.with_borrow(|(open, offsets)| if *open == link.id { offsets[1] } else { 0.0 }) } else { 0.0 });
    let k = kit(l.dark);
    col()
        .key("opened")
        .matched(OPENING)
        .matched_motion(GROW)
        .role("main")
        .label(link.title.clone())
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(k.radius.lg)
        .clip_rounded(k.radius.lg)
        .fill(l.panel)
        .border(1.0, k.c.border_muted)
        .transition(Transition::scale(0.98).combined(Transition::opacity()).springs(CLOSE))
        .on_background_press(|_: &mut State| {})
        .child(
            col()
                .key("opened-body")
                .w_full()
                .h_full()
                .origin(0.5, 0.0)
                .live_scale(grown().smooth(GROW))
                .on_layout_tx(|_: &mut State, _, tx| {
                    grown().set(1.0);
                    tx.live_only();
                })
                .child(bar(s, link, lead, fits, l))
                .child(el().key("opened-divider").w_full().h(1.0).fill(solid(l.line2, l.panel)).live_opacity(divider()))
                .child(row().w_full().grow(1.0).min_h(0.0).child(reading).children(side)),
        )
}

//! The opened link's details: what the library holds about the link, beside the page. What every
//! link has comes first, as named rows (its tags, when it was saved, where it's from), so they
//! keep their place from link to link; the summary, whose length varies, comes last. Space sets
//! the summary apart from the rows, with no lines.

use rune::{Cursor, El, ScrollFade, ScrollSpec, col, icon, row, text};
use rune_kit::ScrollBar;

use crate::State;
use crate::livestore::library::LinkItem;
use crate::shell::{BROWSER, FADE, Look, Reveal, font, now_ms, one_line, saved, scroll_bar};
use crate::tooltip::{Tip, WithTip};

pub const WIDTH: f32 = 288.0;
/// Between the rows and the summary, and between two rows: rows sit much closer than groups.
const GROUP_GAP: f32 = 28.0;
const ROW_GAP: f32 = 8.0;
const NAME_W: f32 = 60.0;
/// The space under the last group, so it scrolls clear of the window's edge and out of the fade.
const BOTTOM: f32 = 72.0;

/// What a value is: every name in the column is set the same.
fn name(t: &str, l: &Look) -> El {
    text(t.to_owned()).font(font(13.0, 400.0).lh(22.0)).color(l.fg3)
}

/// A named value: the name in a narrow column, so every value starts on one edge.
fn fact(key: &str, label: &str, value: El, l: &Look) -> El {
    row().key(key.to_owned()).w_full().gap(12.0).child(name(label, l).w(NAME_W)).child(value.grow(1.0).min_w(0.0))
}

/// `top` is the space over its first row, the same as over the page's first line.
pub fn view(link: &LinkItem, top: f32, on_scroll: impl Fn(f32) + 'static, l: &Look) -> El {
    let tags = (!link.tags.is_empty()).then(|| {
        let chips = link.tags.iter().fold(row().gap(6.0).flex_wrap(), |chips, tag| {
            chips.child(row().h(22.0).px(8.0).center().radius(99.0).fill(l.hover).child(text(format!("#{tag}")).font(font(12.0, 400.0)).color(l.fg2)))
        });
        fact("side-tags", "Tags", chips, l)
    });
    let when = saved(link.created_at, now_ms());
    let when = when.strip_prefix("Saved ").map_or(when.clone(), |rest| {
        let mut letters = rest.chars();
        letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
    });
    let url = link.url.clone();
    let source = row()
        .min_w(0.0)
        .role("link")
        .label(format!("Open {} in the browser", link.domain))
        .focusable(true)
        .gap(6.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .child(text(link.domain.clone()).font(font(13.0, 400.0).lh(22.0)).color(l.fg2).truncate().min_w(0.0).shrink())
        .tip(Tip::new(link.url.clone()))
        .child(icon(&BROWSER, 12.0).color(l.fg3))
        .on_press(move |_: &mut State| crate::open_link(&url));
    let facts = col()
        .key("side-facts")
        .w_full()
        .gap(ROW_GAP)
        .children(tags)
        .child(fact("side-saved", "Saved", text(when).font(font(13.0, 400.0).lh(22.0).features("'tnum' 1")).color(l.fg2), l))
        .child(fact("side-source", "Source", source, l));
    let summary = link.summary.as_deref().map(|t| {
        col()
            .key("side-summary")
            .w_full()
            .gap(ROW_GAP / 2.0)
            .child(name("Summary", l))
            .child(text(one_line(t)).font(font(13.0, 400.0).lh(20.0)).color(l.fg2).wrap().selectable(true))
    });
    let groups = col().w_full().pt(top).pb(BOTTOM).pl(8.0).pr(24.0).gap(GROUP_GAP).child(facts).children(summary);
    let viewport = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_fade(ScrollFade::strength(FADE).end_only())
        .on_scroll_offset(move |at| on_scroll(at.offset[1]))
        .child(groups)
        .key(format!("reader-side-{}", link.id))
        .scroll_bar_styled(scroll_bar(Reveal::Scroll, l));
    col().key("reader-details").role("complementary").label("Details").w(WIDTH).h_full().child(viewport)
}

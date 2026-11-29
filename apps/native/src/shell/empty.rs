//! What a page with no links shows: a card from the grid at its real size and shape, its
//! picture's place dashed where a link would be, and "No links in {page}". It is built from the
//! page's name alone, so any page, renamed or new, gets it without its own copy. A search that
//! finds nothing has its own (`find::empty`), in the same family.

use rune::{Align, El, col, el, row, text};

use super::find::CLEAR_OF_PAGE;
use super::{CARD_MIN, CARD_PAD, Look, PAGE_PAD_TOP, PICTURE_RADIUS, font};

/// The empty page for `name`, its middle at the middle of the page in view, `height` tall, as
/// the search's is.
pub(in crate::shell) fn page(name: &str, height: f32, l: &Look) -> El {
    col()
        .key("empty")
        .w_full()
        .h((height - CLEAR_OF_PAGE).max(320.0))
        .pt(CLEAR_OF_PAGE - 2.0 * PAGE_PAD_TOP)
        .center()
        .child(card(l))
        .child(el().h(24.0))
        .child(
            text(format!("No links in {name}"))
                .font(font(14.0, 500.0).lh(20.0))
                .color(l.fg)
                .wrap_anywhere()
                .max_lines(2)
                .align(Align::Center)
                .max_w(360.0),
        )
}

/// A grid card with nothing in it: the picture's place dashed, then faint bars where the title
/// and the site row go. Twice the card's own gaps separate it from the words under it.
fn card(l: &Look) -> El {
    const W: f32 = CARD_MIN - 2.0 * CARD_PAD;
    let bar = |w: f32, h: f32| el().w(w).h(h).radius(h / 2.0).fill(l.hover);
    col()
        .w(W)
        .gap(8.0)
        .a11y_hidden()
        .child(el().w_full().aspect_ratio(16.0 / 11.0).radius(PICTURE_RADIUS).border(1.2, l.fg3.alpha(0.7)).border_dash(3.0, 5.0))
        .child(bar(W * 0.78, 7.0))
        .child(bar(W * 0.52, 7.0))
        .child(row().gap(6.0).center_y().child(el().size(14.0, 14.0).radius(4.0).fill(l.hover)).child(bar(70.0, 6.0)))
}

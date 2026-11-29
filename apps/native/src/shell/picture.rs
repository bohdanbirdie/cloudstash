//! A link's picture and its site icon, wherever a view draws them, and what stands in for each
//! when there's nothing to draw. Every view takes its pictures from here, so a new one gets the
//! same quiet stand-in: about one link in six has no picture or one that won't load, often many
//! in one screen.
//!
//! The slot is the view's: it sizes, rounds and outlines it, so nothing moves when a picture
//! arrives or fails. Until a picture loads the slot is the bare tile. When the link has none, or
//! every copy of it is known not to load, the slot shows the site's mark: its icon, faded, on a
//! soft square, or its initial when the icon is missing too. A picture known not to load is
//! never asked for again (`images::failed`).

use rune::{El, SurfaceFit, el, row, text};

use super::{FAVICON, Look, font};
use crate::images::{self, Lane, Request};
use crate::livestore::library::LinkItem;

/// `tile`, the view's slot, filled with the link's picture: one copy for each of `sizes`, the
/// least detailed first, each drawn over the last as it loads. Copies known not to load are
/// skipped; with none left, or no picture at all, the slot shows the site's mark, `mark` points
/// wide.
pub(in crate::shell) fn fill(tile: El, link: &LinkItem, sizes: &[(u32, u32)], mark: f32, l: &Look) -> El {
    let layers = layers(link.image.as_deref(), sizes, images::failed);
    let Some((base, over)) = layers.split_first() else {
        return tile.child(site_mark(link, mark, l));
    };
    over.iter().fold(tile.pixels_fit(&images::picture(base), SurfaceFit::Fill), |tile, req| {
        tile.child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).pixels_fit(&images::picture(req), SurfaceFit::Fill))
    })
}

/// Whether the link has a picture that may still load at `size`, so a view can skip what only a
/// picture needs, such as the sharper copy a card fetches ahead on hover.
pub(in crate::shell) fn has_picture(link: &LinkItem, size: (u32, u32)) -> bool {
    !layers(link.image.as_deref(), &[size], images::failed).is_empty()
}

/// The copies to draw, least detailed first, leaving out those `failed` says won't load.
fn layers(url: Option<&str>, sizes: &[(u32, u32)], failed: impl Fn(&Request) -> bool) -> Vec<Request> {
    let Some(url) = url else { return Vec::new() };
    sizes.iter().map(|size| Request::whole(url, *size)).filter(|req| !failed(req)).collect()
}

/// The link's favicon at `size` points, or its domain's initial when there's none or it can't
/// be loaded.
pub(in crate::shell) fn site_icon(link: &LinkItem, size: f32, l: &Look) -> El {
    let tile = row().size(size, size).center().radius(4.0).fill(l.tile);
    match favicon(link) {
        Some(req) => tile.pixels_fit(&images::picture(&req), SurfaceFit::Fill),
        None => tile.child(text(initial(link)).font(font(size * 0.57, 600.0)).color(l.fg2)),
    }
}

fn favicon(link: &LinkItem) -> Option<Request> {
    link.favicon.as_deref().map(|url| Request::new(url, FAVICON, Lane::Icon)).filter(|req| !images::failed(req))
}

fn initial(link: &LinkItem) -> String {
    link.domain.chars().take(1).flat_map(char::to_uppercase).collect()
}

/// What a picture slot shows without a picture: the site's icon, faded, on a soft square `size`
/// points wide in the middle of the slot. Small and low in contrast, so a screen of them stays
/// calm; it says where the link is from rather than that something is missing.
fn site_mark(link: &LinkItem, size: f32, l: &Look) -> El {
    let glyph = (size * 0.55).min(16.0).round();
    let inside = match favicon(link) {
        Some(req) => el().size(glyph, glyph).radius(3.0).pixels_fit(&images::picture(&req), SurfaceFit::Fill).opacity(0.6),
        None => text(initial(link)).font(font((size * 0.5).round(), 600.0)).color(l.fg3),
    };
    row()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .a11y_hidden()
        .child(row().size(size, size).center().radius((size * 0.22).round()).fill(l.mark).child(inside))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: (u32, u32) = (80, 40);
    const BIG: (u32, u32) = (800, 400);

    #[test]
    fn a_link_without_a_picture_shows_the_mark() {
        assert!(layers(None, &[SMALL, BIG], |_| false).is_empty());
    }

    #[test]
    fn copies_draw_least_detailed_first() {
        let sizes: Vec<_> = layers(Some("https://a.com/p.png"), &[SMALL, BIG], |_| false).into_iter().map(|r| r.size).collect();
        assert_eq!(sizes, [SMALL, BIG]);
    }

    #[test]
    fn a_copy_that_failed_is_skipped_and_the_mark_shows_when_all_did() {
        let url = Some("https://a.com/p.png");
        let sizes: Vec<_> = layers(url, &[SMALL, BIG], |r| r.size == SMALL).into_iter().map(|r| r.size).collect();
        assert_eq!(sizes, [BIG]);
        assert!(layers(url, &[SMALL, BIG], |_| true).is_empty());
    }
}

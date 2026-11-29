//! A link no adapter reads yet, from what the library holds about it: its title, its picture and
//! what the page says about itself, then the one way on, to the browser.

use rune::{Cursor, El, col, row, text};

use super::{GAP, source_line};
use crate::State;
use crate::livestore::library::LinkItem;
use crate::shell::{Look, font, kbd, whole_picture};

pub fn view(link: &LinkItem, l: &Look) -> El {
    let about = link.description.as_deref().map(str::trim).filter(|t| !t.is_empty() && Some(*t) != link.summary.as_deref().map(str::trim));
    let url = link.url.clone();
    let open = row()
        .role("button")
        .label("Open in browser")
        .focusable(true)
        .self_start()
        .h(32.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .fill(l.hover)
        .hover(l.active)
        .press_scale(0.96)
        .cursor(Cursor::Pointer)
        .child(text("Open in browser").font(font(13.0, 500.0)).color(l.fg))
        .child(kbd("⌘↵", l.panel, l))
        .on_press(move |_: &mut State| crate::open_link(&url));
    col()
        .key(format!("reader-page-{}", link.id))
        .w_full()
        .gap(GAP)
        .child(source_line(link, &[], l))
        .child(text(link.title.clone()).font(font(26.0, 600.0).lh(32.0)).color(l.fg).wrap_anywhere().selectable(true))
        .children(whole_picture(link, l))
        .children(about.map(|t| text(t.to_owned()).font(font(16.0, 400.0).lh(26.0)).color(l.fg).wrap_anywhere().selectable(true)))
        .child(open)
}

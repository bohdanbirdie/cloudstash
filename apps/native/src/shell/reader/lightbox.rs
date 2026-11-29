//! A post's pictures shown big over the opened link: ← and → step, Esc or a click closes.

use rune::{El, SurfaceFit, Transition, col, el, oklcha, text};

use crate::State;
use crate::images::{self, Request};
use crate::shell::{DIM, WHOLE, font};

#[derive(Clone, Debug, PartialEq)]
pub struct Lightbox {
    pub pictures: Vec<String>,
    pub at: usize,
}

/// The picture whole, its place in the set, and a dim that closes it.
pub fn view(lb: &Lightbox) -> El {
    let url = lb.pictures.get(lb.at).cloned().unwrap_or_default();
    let count = (lb.pictures.len() > 1).then(|| {
        text(format!("{} of {}", lb.at + 1, lb.pictures.len())).font(font(12.5, 500.0).features("'tnum' 1")).color(oklcha(1.0, 0.0, 0.0, 0.8))
    });
    col()
        .key("x-lightbox")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .padding(32.0)
        .gap(12.0)
        .items_center()
        .fill(oklcha(0.0, 0.0, 0.0, 0.9))
        .transition(Transition::opacity().springs(DIM))
        .role("dialog")
        .label("Picture")
        .child(
            el().key("x-lightbox-picture").w_full().grow(1.0).min_h(0.0).pixels_fit(&images::picture(&Request::whole(&url, WHOLE)), SurfaceFit::Fit),
        )
        .children(count)
        .on_press(|s: &mut State| s.lightbox = None)
}

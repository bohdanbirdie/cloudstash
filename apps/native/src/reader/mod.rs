//! What an opened link reads as. Each kind of page has an adapter, a module here that turns a
//! link's address into something the reader page can lay out: `x` reads X posts, and a link no
//! adapter reads shows as `Reading::Page`, from what the library already holds about it. A new
//! adapter is a module here, a variant of `Reading` and an arm in `read`; `shell::reader` draws
//! each variant.
//!
//! An adapter fetches the first time its link is opened in a run and keeps the result in memory.
//! Nothing is saved.

pub mod x;

use std::sync::Arc;

#[derive(Clone)]
pub enum Reading {
    /// An adapter is fetching it.
    Loading,
    Post(Arc<x::Post>),
    /// The link's own saved facts: no adapter reads it, or the one that does failed.
    Page,
}

/// What `url` reads as now. It returns at once; `on_ready`'s wake says when to ask again.
pub fn read(url: &str) -> Reading {
    if x::post_id(url).is_none() {
        return Reading::Page;
    }
    match x::post(url) {
        x::Load::Loading => Reading::Loading,
        x::Load::Ready(post) => Reading::Post(post),
        x::Load::Failed => Reading::Page,
    }
}

/// Calls `wake` whenever an adapter finishes, so the window draws what it read.
pub fn on_ready(wake: impl Fn() + Send + Sync + 'static) {
    x::on_ready(wake);
}

//! An X post, laid out as x.com lays out a post's page in the app's own type and colours: who
//! wrote it, the text, the media, the link preview and the quoted post. No counts.

use rune::{Color, Cursor, El, Span, SurfaceFit, col, el, icon, oklcha, rich, row, text};

use super::{GAP, Lightbox, source_line};
use crate::State;
use crate::images::{self, Lane, Request};
use crate::livestore::library::LinkItem;
use crate::reader::x::{Card, Post};
use crate::shell::{AVATAR, Look, PLAY, VERIFIED, WHOLE, font};

/// The corners of the post's media, its link preview and its quoted post.
const RADIUS: f32 = 14.0;
/// Between the pictures of a post with several.
const TILE_GAP: f32 = 3.0;
/// Inside a quoted post's frame; its picture's corners follow the frame's, this much smaller.
const QUOTE_PAD: f32 = 10.0;

fn open_url(url: String) -> impl Fn(&mut State) + 'static {
    move |_: &mut State| crate::open_link(&url)
}

fn avatar(url: Option<&str>, size: f32, l: &Look) -> El {
    let disc = el().size(size, size).radius(size / 2.0).clip_rounded(size / 2.0).fill(l.tile);
    match url {
        Some(u) => disc.pixels_fit(&images::picture(&Request::new(u, AVATAR, Lane::Icon)), SurfaceFit::Fill),
        None => disc,
    }
}

/// A hairline inside a picture's edge, over it.
fn ring(radius: f32, l: &Look) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(radius).border(1.0, l.ring)
}

fn play(size: f32) -> El {
    row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).center().child(
        row()
            .size(size, size)
            .center()
            .radius(size / 2.0)
            .fill(oklcha(0.0, 0.0, 0.0, 0.55))
            .border(1.0, oklcha(1.0, 0.0, 0.0, 0.28))
            .child(icon(&PLAY, size * 0.42).color(Color::WHITE)),
    )
}

/// The name, the badges and the handle, as X sets them, which open the profile. The post's own
/// page stacks them and leaves the date to the page's first line; a quoted post sets them on one
/// line with its date, which opens the post.
fn byline(post: &Post, size: f32, quoted: bool, l: &Look) -> El {
    let a = &post.author;
    let name = row()
        .gap(4.0)
        .center_y()
        .min_w(0.0)
        .shrink()
        .cursor(Cursor::Pointer)
        .child(text(a.name.clone()).font(font(size, 700.0)).color(l.fg).truncate().min_w(0.0).shrink())
        .children(a.verified.then(|| icon(&VERIFIED, size).color(l.accent)))
        .children(a.badge.as_deref().map(|b| {
            el().size(size, size).radius(3.0).clip_rounded(3.0).pixels_fit(&images::picture(&Request::new(b, AVATAR, Lane::Icon)), SurfaceFit::Fill)
        }))
        .on_press(open_url(a.profile()));
    let handle = text(format!("@{}", a.handle)).font(font(size - 1.0, 400.0)).color(l.fg3).cursor(Cursor::Pointer).on_press(open_url(a.profile()));
    if !quoted {
        return col().min_w(0.0).shrink().gap(1.0).child(name.w_full()).child(handle);
    }
    let date = text(post.date.clone())
        .font(font(size - 1.0, 400.0).features("'tnum' 1"))
        .color(l.fg3)
        .cursor(Cursor::Pointer)
        .on_press(open_url(post.url.clone()));
    row().min_w(0.0).shrink().gap(4.0).center_y().child(name).child(handle).child(text("·").font(font(size - 1.0, 400.0)).color(l.fg3)).child(date)
}

/// The post's text with its links, @mentions and #tags pressable.
fn body(post: &Post, size: f32, lh: f32, l: &Look) -> El {
    let spans = post.links.iter().map(|(r, _)| Span::new(r.start, r.end).color(l.accent)).collect();
    post.links
        .iter()
        .fold(rich(post.text.clone(), spans), |t, (r, href)| t.link(rune::Link::new(r.clone(), href.clone()).href(href.clone())))
        .font(font(size, 400.0).lh(lh))
        .color(l.fg)
        .wrap_anywhere()
        .selectable(true)
        .on_link(|_: &mut State, href: &str, _: &mut rune::Tx| crate::open_link(href))
}

/// One picture or video, filling its box; a picture opens the lightbox, a video plays in place.
fn media(s: &State, post: &Post, i: usize, l: &Look) -> El {
    let m = &post.media[i];
    let tile = el().fill(l.tile).cursor(Cursor::Pointer);
    let Some(video) = m.video.clone() else {
        let pictures: Vec<String> = post.media.iter().filter(|m| m.video.is_none()).map(|m| m.image.clone()).collect();
        let at = pictures.iter().position(|p| *p == m.image).unwrap_or(0);
        return tile
            .pixels_fit(&images::picture(&Request::whole(&m.image, WHOLE)), SurfaceFit::Fill)
            .on_press(move |s: &mut State| s.lightbox = Some(Lightbox { pictures: pictures.clone(), at }));
    };
    if let Some((_, player)) = s.x_video.as_ref().filter(|(u, _)| *u == video) {
        let player = player.clone();
        return tile.fill(Color::BLACK).video(&player, SurfaceFit::Fit).on_press(
            move |_: &mut State| {
                if player.is_playing() { player.pause() } else { player.play() }
            },
        );
    }
    let gif = m.gif;
    tile.pixels_fit(&images::picture(&Request::whole(&m.image, WHOLE)), SurfaceFit::Fill).child(play(56.0)).on_press(move |s: &mut State| {
        if let Some((_, old)) = &s.x_video {
            old.pause();
        }
        let player = rune::Player::url(video.clone());
        player.set_looping(gif);
        player.set_muted(gif);
        player.play();
        s.x_video = Some((video.clone(), player));
    })
}

/// The post's media as X tiles it, inside the column so nothing scrolls sideways: one at its own
/// shape; two side by side; three with the first as tall as the other two; four in a square.
fn gallery(s: &State, post: &Post, l: &Look) -> Option<El> {
    let tile = |i: usize| media(s, post, i, l).w_full().grow(1.0).min_h(0.0);
    let stack = |a: usize, b: usize| col().h_full().gap(TILE_GAP).child(tile(a)).child(tile(b));
    let (shape, tiles) = match post.media.len() {
        0 => return None,
        1 => (post.media[0].aspect().clamp(0.75, 2.4), tile(0).h_full()),
        2 => (16.0 / 9.0, row().equal_columns(2).gap(TILE_GAP).child(tile(0).h_full()).child(tile(1).h_full())),
        3 => (16.0 / 9.0, row().equal_columns(2).gap(TILE_GAP).child(tile(0).h_full()).child(stack(1, 2))),
        _ => (16.0 / 9.0, row().equal_columns(2).gap(TILE_GAP).child(stack(0, 2)).child(stack(1, 3))),
    };
    Some(
        el().w_full()
            .aspect_ratio(shape)
            .radius(RADIUS)
            .clip_rounded(RADIUS)
            .child(tiles.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
            .child(ring(RADIUS, l)),
    )
}

/// The link preview X shows under a post: the picture, the site and the title.
fn card(card: &Card, l: &Look) -> El {
    col()
        .w_full()
        .radius(RADIUS)
        .clip_rounded(RADIUS)
        .cursor(Cursor::Pointer)
        .hover(l.hover)
        .children(card.image.as_ref().map(|(u, (w, h))| {
            el().w_full()
                .aspect_ratio(if *h == 0 { 1.91 } else { *w as f32 / *h as f32 })
                .fill(l.tile)
                .pixels_fit(&images::picture(&Request::whole(u, WHOLE)), SurfaceFit::Fill)
        }))
        .child(
            col()
                .w_full()
                .px(14.0)
                .py(12.0)
                .gap(2.0)
                .child(text(card.domain.clone()).font(font(13.0, 400.0)).color(l.fg3).truncate().w_full())
                .child(text(card.title.clone()).font(font(15.0, 500.0).lh(20.0)).color(l.fg).wrap()),
        )
        .child(ring(RADIUS, l))
        .on_press(open_url(card.url.clone()))
}

/// A quoted post, smaller and framed; a click opens it on x.com.
fn quote(q: &Post, l: &Look) -> El {
    let head = row().w_full().gap(8.0).center_y().child(avatar(q.author.avatar.as_deref(), 22.0, l)).child(byline(q, 14.0, true, l));
    let picture = q.media.first().map(|m| {
        el().w_full()
            .h(220.0)
            .radius(RADIUS - QUOTE_PAD)
            .clip_rounded(RADIUS - QUOTE_PAD)
            .fill(l.tile)
            .pixels_fit(&images::picture(&Request::whole(&m.image, WHOLE)), SurfaceFit::Fill)
            .children(m.video.is_some().then(|| play(44.0)))
    });
    col()
        .w_full()
        .padding(QUOTE_PAD)
        .gap(8.0)
        .radius(RADIUS)
        .cursor(Cursor::Pointer)
        .hover(l.hover)
        .child(head)
        .children((!q.text.is_empty()).then(|| body(q, 15.0, 21.0, l)))
        .children(picture)
        .child(ring(RADIUS, l))
        .on_press(open_url(q.url.clone()))
}

pub fn view(s: &State, link: &LinkItem, post: &Post, l: &Look) -> El {
    let head = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(avatar(post.author.avatar.as_deref(), 44.0, l).cursor(Cursor::Pointer).on_press(open_url(post.author.profile())))
        .child(byline(post, 15.0, false, l));
    col()
        .key(format!("x-post-{}", link.id))
        .w_full()
        .gap(GAP)
        .child(source_line(link, if post.date.is_empty() { &[] } else { std::slice::from_ref(&post.date) }, l))
        .child(head)
        .children((!post.text.is_empty()).then(|| body(post, 17.0, 26.0, l)))
        .children(post.truncated.then(|| {
            text("Read the whole post on X").font(font(15.0, 500.0)).color(l.accent).cursor(Cursor::Pointer).on_press(open_url(post.url.clone()))
        }))
        .children(gallery(s, post, l))
        .children(post.card.as_ref().filter(|_| post.media.is_empty()).map(|c| card(c, l)))
        .children(post.quote.as_deref().map(|q| quote(q, l)))
}

/// The post's shape while it loads.
pub fn loading(link: &LinkItem, l: &Look) -> El {
    let bar = |w: f32, h: f32| el().w_full().max_w(w).h(h).radius(h / 2.0).fill(l.tile);
    col()
        .key(format!("x-post-{}", link.id))
        .w_full()
        .gap(GAP)
        .child(source_line(link, &[], l))
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(el().size(44.0, 44.0).radius(22.0).fill(l.tile))
                .child(col().w(140.0).gap(8.0).child(bar(140.0, 12.0)).child(bar(96.0, 10.0))),
        )
        .child(col().w_full().gap(10.0).child(bar(520.0, 14.0)).child(bar(460.0, 14.0)).child(bar(300.0, 14.0)))
        .child(el().w_full().aspect_ratio(16.0 / 9.0).radius(RADIUS).fill(l.tile))
}

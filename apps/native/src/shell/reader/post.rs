//! An X post, laid out as x.com lays out a post's page in the app's own type and colours: who
//! wrote it, the text, the media, the link preview and the quoted post. No counts.

use rune::{Cursor, El, Span, SurfaceFit, col, el, icon, rich, row, text};

use super::lightbox::{self, Picture};
use super::{GAP, screen, source_line, video};
use crate::State;
use crate::images::{self, Lane, Request};
use crate::livestore::library::LinkItem;
use crate::reader::x::{Article, Block, Card, Kind, Mark, Post};
use crate::shell::{AVATAR, EXPAND, Look, PLAY, VERIFIED, WHOLE, font};
use crate::theme;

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
            .fill(theme::media().play)
            .border(1.0, theme::media().play_ring)
            .child(icon(&PLAY, size * 0.42).color(theme::media().on)),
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

/// One picture or video, filling its box, whose `corners` are the gallery's where it reaches
/// them. A picture grows onto the stage over the window, leaving its tile empty while it's
/// there, and comes back with these corners. A video plays in place under its controls, a GIF
/// without them, and leaves its first frame behind while it shows over the whole screen.
fn media(s: &State, post: &Post, i: usize, corners: [f32; 4], l: &Look) -> El {
    let m = &post.media[i];
    let tile = el().fill(l.tile).corners(corners).cursor(Cursor::Pointer);
    let still = || images::picture(&Request::whole(&m.image, WHOLE));
    let Some(video) = m.video.clone() else {
        let pictures: Vec<Picture> =
            post.media.iter().filter(|m| m.video.is_none()).map(|m| Picture { url: m.image.clone(), size: m.size }).collect();
        let at = pictures.iter().position(|p| p.url == m.image).unwrap_or(0);
        let picture = lightbox::still(s, format!("x-tile-picture-{i}"), &m.image, corners);
        let tile = tile.children(picture).on_press(move |s: &mut State| lightbox::open(s, pictures.clone(), at));
        return lightbox::menu(tile, &m.image);
    };
    if let Some((_, player)) = s.x_video.as_ref().filter(|(u, _)| *u == video) {
        if s.x_theatre || s.lightbox.is_some() {
            return tile.pixels_fit(&still(), SurfaceFit::Fill);
        }
        let tile = tile.fill(theme::media().letterbox).clip_corners(corners).video(player, SurfaceFit::Fit).hover_group().on_press({
            let player = player.clone();
            move |_: &mut State| video::toggle(&player)
        });
        if m.gif {
            return tile;
        }
        let full = video::button("x-video-size", &EXPAND, "Full screen", "").on_press({
            let player = player.clone();
            move |s: &mut State| screen::open(s, &video, &player)
        });
        return tile.child(video::controls(player, s.x_scrub, |s: &mut State, to| s.x_scrub = to, full, 8.0));
    }
    let gif = m.gif;
    tile.pixels_fit(&still(), SurfaceFit::Fill).child(play(56.0)).on_press(move |s: &mut State| video::start(s, &video, gif))
}

/// The post's media as X tiles it, inside the column so nothing scrolls sideways: one at its own
/// shape; two side by side; three with the first as tall as the other two; four in a square.
fn gallery(s: &State, post: &Post, l: &Look) -> Option<El> {
    // Which of the gallery's corners a tile reaches: top left, top right, bottom right, bottom left.
    let tile = |i: usize, reaches: [bool; 4]| media(s, post, i, reaches.map(|r| if r { RADIUS } else { 0.0 }), l).w_full().grow(1.0).min_h(0.0);
    let (left, right) = ([true, false, false, true], [false, true, true, false]);
    let (tl, tr, br, bl) = ([true, false, false, false], [false, true, false, false], [false, false, true, false], [false, false, false, true]);
    let stack = |a: El, b: El| col().h_full().gap(TILE_GAP).child(a).child(b);
    let pair = || row().equal_columns(2).gap(TILE_GAP);
    let (shape, tiles) = match post.media.len() {
        0 => return None,
        1 => (post.media[0].aspect().clamp(0.75, 2.4), tile(0, [true; 4]).h_full()),
        2 => (16.0 / 9.0, pair().child(tile(0, left).h_full()).child(tile(1, right).h_full())),
        3 => (16.0 / 9.0, pair().child(tile(0, left).h_full()).child(stack(tile(1, tr), tile(2, br)))),
        _ => (16.0 / 9.0, pair().child(stack(tile(0, tl), tile(2, bl))).child(stack(tile(1, tr), tile(3, br)))),
    };
    Some(el().w_full().aspect_ratio(shape).radius(RADIUS).child(tiles.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))).child(ring(RADIUS, l)))
}

/// `tile` showing the one picture at `url`, which a click opens over the window and a right
/// click offers to copy.
fn zooms(s: &State, tile: El, key: &str, url: &str, size: (u32, u32), corners: [f32; 4]) -> El {
    zooms_among(s, tile, key, vec![Picture { url: url.to_owned(), size }], 0, corners)
}

/// `tile` showing `pictures[at]`, which a click opens over the window among the others, to
/// step through them all.
fn zooms_among(s: &State, tile: El, key: &str, pictures: Vec<Picture>, at: usize, corners: [f32; 4]) -> El {
    let url = pictures[at].url.clone();
    let tile = tile
        .key(key.to_owned())
        .cursor(Cursor::ZoomIn)
        .children(lightbox::still(s, format!("{key}-still"), &url, corners))
        .on_press(move |s: &mut State| lightbox::open(s, pictures.clone(), at));
    lightbox::menu(tile, &url)
}

/// The link preview X shows under a post: the picture, the site and the title.
fn card(s: &State, card: &Card, l: &Look) -> El {
    col()
        .w_full()
        .radius(RADIUS)
        .cursor(Cursor::Pointer)
        .hover(l.hover)
        .children(card.image.as_ref().map(|(u, size)| {
            let top = [RADIUS, RADIUS, 0.0, 0.0];
            let tile = el().w_full().aspect_ratio(if size.1 == 0 { 1.91 } else { size.0 as f32 / size.1 as f32 }).corners(top).fill(l.tile);
            zooms(s, tile, "x-card-picture", u, *size, top)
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

/// A block of an article's text, set as its kind and marks say.
fn prose(text: &str, marks: &[(std::ops::Range<usize>, Mark)], size: f32, weight: f32, lh: f32, l: &Look) -> El {
    let spans = marks
        .iter()
        .map(|(r, m)| match m {
            Mark::Bold => Span::new(r.start, r.end).bold(),
            Mark::Italic => Span::new(r.start, r.end).italic(),
            Mark::Link(_) => Span::new(r.start, r.end).color(l.accent),
        })
        .collect();
    marks
        .iter()
        .filter_map(|(r, m)| match m {
            Mark::Link(href) => Some((r, href)),
            _ => None,
        })
        .fold(rich(text.to_owned(), spans), |t, (r, href)| t.link(rune::Link::new(r.clone(), href.clone()).href(href.clone())))
        .font(font(size, weight).lh(lh))
        .color(l.fg)
        .wrap_anywhere()
        .selectable(true)
        .on_link(|_: &mut State, href: &str, _: &mut rune::Tx| crate::open_link(href))
}

/// An X article the post shares, as X lays it out: the cover, the title, then its blocks. Its
/// pictures open over the window together, so the viewer steps through all of them.
fn article(s: &State, a: &Article, l: &Look) -> El {
    let pictures: Vec<Picture> = a
        .cover
        .iter()
        .cloned()
        .chain(a.blocks.iter().filter_map(|b| match b {
            Block::Picture(url, size) => Some((url.clone(), *size)),
            _ => None,
        }))
        .map(|(url, size)| Picture { url, size })
        .collect();
    let picture = |url: &str| {
        let at = pictures.iter().position(|p| p.url == url).unwrap_or(0);
        let size = pictures[at].size;
        let tile = el().w_full().aspect_ratio(if size.1 == 0 { 16.0 / 9.0 } else { size.0 as f32 / size.1 as f32 }).radius(RADIUS).fill(l.tile);
        zooms_among(s, tile, &format!("x-article-picture-{at}"), pictures.clone(), at, [RADIUS; 4]).child(ring(RADIUS, l))
    };
    let blocks = a.blocks.iter().map(|b| match b {
        Block::Picture(url, _) => picture(url),
        Block::Code(code) => col().w_full().padding(14.0).radius(10.0).fill(l.hover).child(
            rich(code.clone(), vec![Span::new(0, code.len()).mono()]).font(font(13.5, 400.0).lh(20.0)).color(l.fg).wrap_anywhere().selectable(true),
        ),
        Block::Text { kind, text: words, marks } => match kind {
            Kind::Heading => prose(words, marks, 21.0, 700.0, 28.0, l).mt(8.0),
            Kind::Subheading => prose(words, marks, 18.0, 650.0, 24.0, l).mt(4.0),
            Kind::Quote => row()
                .w_full()
                .gap(14.0)
                .child(el().w(3.0).h_full().radius(1.5).fill(l.line2))
                .child(prose(words, marks, 17.0, 400.0, 26.0, l).grow(1.0).min_w(0.0)),
            Kind::Bullet | Kind::Numbered(_) => {
                let lead = if let Kind::Numbered(n) = kind { format!("{n}.") } else { "•".to_owned() };
                row()
                    .w_full()
                    .gap(8.0)
                    .child(text(lead).font(font(17.0, 400.0).lh(26.0).features("'tnum' 1")).color(l.fg3).w(22.0))
                    .child(prose(words, marks, 17.0, 400.0, 26.0, l).grow(1.0).min_w(0.0))
            }
            Kind::Paragraph => prose(words, marks, 17.0, 400.0, 26.0, l),
        },
    });
    col()
        .w_full()
        .gap(GAP)
        .children(a.cover.as_ref().map(|(url, _)| picture(url)))
        .child(text(a.title.clone()).font(font(26.0, 700.0).lh(32.0)).color(l.fg).wrap().selectable(true))
        .children(blocks)
}

/// A quoted post, smaller and framed; a click opens it on x.com.
fn quote(s: &State, q: &Post, l: &Look) -> El {
    let head = row().w_full().gap(8.0).center_y().child(avatar(q.author.avatar.as_deref(), 22.0, l)).child(byline(q, 14.0, true, l));
    let picture = q.media.first().map(|m| {
        let radius = RADIUS - QUOTE_PAD;
        if m.video.is_some() {
            return media(s, q, 0, [radius; 4], l).w_full().h(220.0);
        }
        let tile = el().w_full().h(220.0).radius(radius).fill(l.tile);
        zooms(s, tile, "x-quote-picture", &m.image, m.size, [radius; 4])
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
        .children(q.article.as_ref().map(|a| text(a.title.clone()).font(font(15.0, 600.0).lh(21.0)).color(l.fg).wrap()))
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
        .children(post.article.as_ref().map(|a| article(s, a, l)))
        .children(gallery(s, post, l))
        .children(post.card.as_ref().filter(|_| post.media.is_empty()).map(|c| card(s, c, l)))
        .children(post.quote.as_deref().map(|q| quote(s, q, l)))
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

//! The controls over a post's video once it plays: play or pause, a bar to drag through it, the
//! time, the sound and full screen. They show under the pointer and while the video is paused.
//! The video in the post and the video over the whole screen (`screen`) share them.

use std::time::Duration;

use rune::{Cursor, Curve, Drag, Easing, El, Icon, Key, KeyEvent, Phase, Player, PlayerState, Tx, el, icon, row, text};

use super::screen;
use crate::State;
use crate::now_playing::Ask;
use crate::shell::{MUTED, PAUSE, PLAY, SOUND, font};
use crate::theme::media;
use crate::tooltip::{Tip, WithTip};

/// The bar's line and the knob at the played end of it.
const LINE: f32 = 3.0;
const KNOB: f32 = 11.0;
/// A button, and the bar's height under the pointer.
const BUTTON: f32 = 28.0;

/// Minutes and seconds, as 1:05.
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Plays a paused or finished video and pauses a playing one.
pub fn toggle(player: &Player) {
    if player.is_playing() && player.state() != PlayerState::Ended { player.pause() } else { player.play() }
}

/// What the system asks of a video: the keyboard's play and pause key, mostly.
pub fn ask(player: &Player, ask: Ask) {
    match ask {
        Ask::Play => player.play(),
        Ask::Pause => player.pause(),
        Ask::Toggle => toggle(player),
    }
}

/// The keys a video takes while it has the keyboard: Space plays and pauses, ← and → move five
/// seconds and M turns the sound off and on.
pub fn key(player: &Player, e: &KeyEvent) -> bool {
    match &e.key {
        Key::Text(t) if t == " " => toggle(player),
        Key::Text(t) if t == "m" => player.set_muted(!player.muted()),
        Key::Left => player.seek((player.time() - 5.0).max(0.0)),
        Key::Right => player.seek(player.time() + 5.0),
        _ => return false,
    }
    true
}

/// Whether `player` moved on since `seen`, so its controls redraw: it asks for another look
/// about twenty times a second while it plays or seeks, and for none while it rests.
pub fn moved(player: &Player, seen: &mut (f64, u8), tx: &mut Tx) -> bool {
    let state = player.state();
    let playing = player.is_playing() && state != PlayerState::Ended;
    if playing || player.is_seeking() || state == PlayerState::Loading {
        tx.wake_after(Duration::from_millis(50));
    }
    let code = match state {
        PlayerState::Loading => 0,
        PlayerState::Ready => 1,
        PlayerState::Playing => 2,
        PlayerState::Ended => 3,
        _ => 4,
    };
    let now = (player.time(), code << 2 | u8::from(playing) << 1 | u8::from(player.duration().is_some()));
    let changed = (now.0 - seen.0).abs() > 1e-3 || now.1 != seen.1;
    *seen = now;
    changed
}

/// Starts the post's video at `url`, in place of any other, and tells macOS it is the one
/// playing so the keyboard's play key is its. A GIF loops silently and isn't one to pause.
pub fn start(s: &mut State, url: &str, gif: bool) {
    if let Some((_, old)) = &s.x_video {
        old.pause();
    }
    let player = Player::url(url.to_owned());
    player.set_looping(gif);
    player.set_muted(gif);
    player.play();
    s.x_scrub = None;
    s.x_video = Some((url.to_owned(), player));
    s.x_video_link = s.preview.as_ref().map(|p| p.id.clone()).unwrap_or_default();
    s.now_playing.clear();
    let (Some(ui), false) = (s.backend.as_ref().map(|b| b.ui.clone()), gif) else { return };
    let title = crate::shell::previewed(s).map(|(link, _)| link.title.clone()).unwrap_or_default();
    s.now_playing.show(&title, move |asked| {
        ui.update(move |s, _| match (&s.x_video, s.x_theatre) {
            (Some(_), true) => screen::ask(s, asked),
            (Some((_, player)), false) => ask(player, asked),
            (None, _) => {}
        });
    });
}

/// Redraws the post's video controls as it plays. A GIF has none, and neither does a video
/// that is showing over the whole screen. A video whose link is no longer the open one stops
/// and is let go, and the keyboard's play key with it.
pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    if s.x_video.is_some() && !s.x_theatre && !s.preview.as_ref().is_some_and(|p| p.full && p.id == s.x_video_link) {
        if let Some((_, player)) = s.x_video.take() {
            player.pause();
        }
        s.now_playing.clear();
        return true;
    }
    if let Some((_, player)) = &s.x_video {
        // Over the whole screen the other window's copy plays; this one rests.
        let playing = s.x_theatre || (player.is_playing() && player.state() != PlayerState::Ended);
        s.now_playing.playing(playing);
    }
    let Some((_, player)) = s.x_video.as_ref().filter(|(_, p)| !p.looping() && !s.x_theatre) else { return false };
    let player = player.clone();
    moved(&player, &mut s.x_video_seen, tx)
}

/// One of the controls' buttons.
pub fn button(key: &str, glyph: &'static Icon, label: &str, shortcut: &str) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .size(BUTTON, BUTTON)
        .center()
        .radius(8.0)
        .hover(media().hover)
        .press_scale(0.96)
        .cursor(Cursor::Pointer)
        .tip(Tip::new(label).shortcut(shortcut))
        .child(icon(glyph, 14.0).color(media().on))
}

/// The controls along the video's bottom edge, over a shade so they read on any picture.
/// `scrub` is where the bar is being dragged to, which `set_scrub` keeps; `size` is the button
/// that takes the video to the whole screen or back, and `edge` how far in they sit.
pub fn controls<S: 'static>(player: &Player, scrub: Option<f64>, set_scrub: fn(&mut S, Option<f64>), size: El, edge: f32) -> El {
    let duration = player.duration().filter(|d| *d > 0.0);
    let ended = player.state() == PlayerState::Ended;
    let playing = player.is_playing() && !ended;
    let at = scrub.unwrap_or_else(|| if ended { duration.unwrap_or(0.0) } else { player.time() }).clamp(0.0, duration.unwrap_or(f64::MAX));
    let done = duration.map_or(0.0, |d| (at / d) as f32).clamp(0.0, 1.0);
    let time = |t: f64| text(clock(t)).font(font(12.0, 500.0).features("'tnum' 1")).color(media().on);
    let play = button("x-video-play", if playing { &PAUSE } else { &PLAY }, if playing { "Pause" } else { "Play" }, "Space").on_press({
        let player = player.clone();
        move |_: &mut S| toggle(&player)
    });
    let bar = row()
        .key("x-video-bar")
        .role("slider")
        .label("Position")
        .grow(1.0)
        .min_w(0.0)
        .h(BUTTON)
        .center_y()
        .cursor(Cursor::Pointer)
        .child(el().grow(done.max(0.0001)).h(LINE).radius(LINE / 2.0).fill(media().on))
        .child(el().size(KNOB, KNOB).radius(KNOB / 2.0).fill(media().on))
        .child(el().grow((1.0 - done).max(0.0001)).h(LINE).radius(LINE / 2.0).fill(media().track))
        .on_drag({
            let player = player.clone();
            move |s: &mut S, d: &mut Drag, _: &mut Tx| {
                let Some(whole) = player.duration().filter(|d| *d > 0.0) else { return };
                let to = f64::from((d.x / d.w.max(1.0)).clamp(0.0, 1.0)) * whole;
                match d.phase {
                    Phase::Down => {
                        d.data = player.time() as f32;
                        set_scrub(s, Some(to));
                        player.seek_fast(to);
                    }
                    Phase::Move => {
                        set_scrub(s, Some(to));
                        player.seek_fast(to);
                    }
                    Phase::Up => {
                        set_scrub(s, None);
                        player.seek(if d.cancelled() { f64::from(d.data) } else { to });
                    }
                }
            }
        });
    let sound = (player.has_sound() != Some(false)).then(|| {
        let muted = player.muted();
        button("x-video-sound", if muted { &MUTED } else { &SOUND }, if muted { "Turn sound on" } else { "Turn sound off" }, "M").on_press({
            let player = player.clone();
            move |_: &mut S| player.set_muted(!player.muted())
        })
    });
    let fade = Curve::tween(0.15, Easing::EASE_OUT);
    row()
        .key("x-video-controls")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .pt(24.0)
        .pb(edge - 2.0)
        .px(edge)
        .gap(6.0)
        .center_y()
        .gradient(media().shade.alpha(0.0), media().shade)
        .group_opacity(if playing && scrub.is_none() { 0.0 } else { 1.0 }, 1.0)
        .group_motion(fade, fade)
        .instant_changes()
        .on_press(|_: &mut S| {})
        .child(play)
        .child(time(at).ml(2.0))
        .child(bar.mx(6.0))
        .children(duration.map(|d| time(d).mr(2.0)))
        .children(sound)
        .child(size)
}

//! A post's video over the whole screen, in a borderless window of its own that covers the
//! display, menu bar included. The app's window stays as it is underneath, so nothing in it
//! moves or lays out again. The window plays the video itself from where the post's had got
//! to, and hands the place back when it closes: Esc, F or the button.

use rune::{
    App, AppHandle, AppSpec, Cx, DisplayTarget, El, FontSmoothing, Key, KeyEvent, MacWindowOptions, OverlayPlacement, Player, PlayerState,
    SurfaceFit, Transition, Tx, WindowHandle, WindowOptions, WindowSpec, el,
};

use super::video;
use crate::State;
use crate::shell::{DIM, SHRINK};

/// Just over the menu bar, which sits at 24.
const LEVEL: isize = 25;

#[derive(Default)]
pub struct Screen {
    player: Option<Player>,
    /// Where the bar is being dragged to, in seconds.
    scrub: Option<f64>,
    /// The video's time and state as the controls last drew them.
    seen: (f64, u8),
    main: Option<AppHandle<State>>,
}

/// The main window's way to the video's window.
#[derive(Clone)]
pub struct Link {
    ui: AppHandle<Screen>,
    window: WindowHandle,
}

/// The window, hidden until a video goes full screen.
pub fn window(fonts: &'static [&'static [u8]], families: &'static str) -> WindowSpec<Screen> {
    let spec = AppSpec {
        scenes: &[("playing", |s: &mut Screen| s.player = Some(Player::file("missing.mp4")))],
        fonts,
        families: (families, families),
        poll: Some(poll),
        on_key: Some(key),
        ..AppSpec::new("Video", (960.0, 540.0), Screen::default, view)
    };
    let options = WindowOptions {
        visible: false,
        borderless: true,
        transparent: true,
        resizable: false,
        min_size: Some((0.0, 0.0)),
        ..WindowOptions::default()
    };
    WindowSpec::from_app("video", App::new(spec).on_close(closed))
        .font_smoothing(FontSmoothing::Off)
        .configured_options(options.macos(MacWindowOptions::default().level(LEVEL).shadow(false)))
}

/// Connects the two windows once both exist.
pub fn link(ui: AppHandle<Screen>, window: WindowHandle, main: AppHandle<State>) -> Link {
    ui.update(move |s, _| s.main = Some(main));
    Link { ui, window }
}

/// Shows the post's video over the screen the pointer is on, from where it has got to.
pub fn open(s: &mut State, url: &str, player: &Player) {
    let Some(link) = &s.screen else { return };
    let (url, at, muted) = (url.to_owned(), player.time(), player.muted());
    player.pause();
    link.ui.update(move |s, _| {
        let player = Player::url(url);
        player.set_muted(muted);
        player.seek(at);
        player.play();
        s.player = Some(player);
        s.scrub = None;
    });
    link.window.place(DisplayTarget::UnderPointer, OverlayPlacement::FullScreen);
    link.window.open();
    link.window.focus();
    s.x_theatre = true;
}

/// The window closed: the post's video takes over where this one got to, playing or paused and
/// muted or not as it was.
fn closed(s: &mut Screen, _: &mut Tx) {
    let Some(player) = s.player.take() else { return };
    let (at, muted, playing) = (player.time(), player.muted(), player.is_playing() && player.state() != PlayerState::Ended);
    player.pause();
    if let Some(main) = &s.main {
        main.update(move |s, _| {
            s.x_theatre = false;
            if let Some((_, player)) = &s.x_video {
                player.set_muted(muted);
                player.seek(at);
                if playing {
                    player.play();
                }
            }
        });
    }
}

fn poll(s: &mut Screen, _: f64, tx: &mut Tx) -> bool {
    let Some(player) = s.player.clone() else { return false };
    video::moved(&player, &mut s.seen, tx)
}

/// The window's keys, whatever in it has the keyboard: Esc and F leave, and the rest are the
/// post's video's.
fn key(s: &mut Screen, e: &KeyEvent, tx: &mut Tx) -> bool {
    match &e.key {
        Key::Escape => tx.close_window(),
        Key::Text(t) if t == "f" => tx.close_window(),
        _ => return s.player.as_ref().is_some_and(|player| video::key(player, e)),
    }
    true
}

/// What the system asks of the video while this window plays it.
pub fn ask(s: &State, asked: crate::now_playing::Ask) {
    if let Some(link) = &s.screen {
        link.ui.update(move |s, _| {
            if let Some(player) = &s.player {
                video::ask(player, asked);
            }
        });
    }
}

/// Leaves full screen from the main window, for when it has the keyboard.
pub fn leave(s: &State) {
    if let Some(link) = &s.screen {
        link.ui.update(|_, tx| tx.close_window());
    }
}

/// The video on black: a click plays and pauses it.
fn view(s: &Screen, cx: &mut Cx<Screen>) -> El {
    crate::tooltip::install(cx);
    let whole = || el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let Some(player) = &s.player else { return el().key("screen-empty") };
    let press = player.clone();
    let leave = video::button("x-video-size", &SHRINK, "Leave full screen", "Esc").on_press_tx(|_: &mut Screen, tx: &mut Tx| tx.close_window());
    whole()
        .key("screen")
        .role("dialog")
        .label("Video")
        .fill(crate::theme::media().letterbox)
        .transition(Transition::opacity().springs(DIM))
        .hover_group()
        .on_press(move |_: &mut Screen| video::toggle(&press))
        .child(
            whole()
                .key("screen-video")
                .transition(Transition::scale(0.97).combined(Transition::opacity()).springs(DIM))
                .video(player, SurfaceFit::Fit),
        )
        .child(video::controls(player, s.scrub, |s: &mut Screen, to| s.scrub = to, leave, 20.0))
}

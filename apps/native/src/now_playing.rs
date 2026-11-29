//! The video that is playing, as macOS knows it: while one is, Cloudstash is the system's "now
//! playing" app, so the keyboard's play and pause key, Control Centre and headphones reach it
//! and nothing else. When the video is let go the app steps back and the key is another
//! app's again. The system decides who gets the key; the app never listens for it itself.

use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};

/// What the system asks of the video.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Play,
    Pause,
    Toggle,
}

#[derive(Default)]
pub struct NowPlaying {
    controls: Option<MediaControls>,
    playing: Option<bool>,
}

impl NowPlaying {
    /// Tells the system a video called `title` is the app's, and sends what it asks to `on`.
    pub fn show(&mut self, title: &str, on: impl Fn(Ask) + Send + 'static) {
        self.clear();
        let Ok(mut controls) = MediaControls::new(PlatformConfig { display_name: "Cloudstash", dbus_name: "cloudstash", hwnd: None }) else { return };
        let attached = controls.attach(move |event| match event {
            MediaControlEvent::Play => on(Ask::Play),
            MediaControlEvent::Pause | MediaControlEvent::Stop => on(Ask::Pause),
            MediaControlEvent::Toggle => on(Ask::Toggle),
            _ => {}
        });
        if attached.is_err() {
            return;
        }
        let _ = controls.set_metadata(MediaMetadata { title: Some(title), ..MediaMetadata::default() });
        self.controls = Some(controls);
    }

    /// Whether the video is playing now, told to the system when it changes.
    pub fn playing(&mut self, playing: bool) {
        let Some(controls) = &mut self.controls else { return };
        if self.playing != Some(playing) {
            self.playing = Some(playing);
            let _ = controls.set_playback(if playing { MediaPlayback::Playing { progress: None } } else { MediaPlayback::Paused { progress: None } });
        }
    }

    /// The video is gone: the app is no longer the one playing.
    pub fn clear(&mut self) {
        if let Some(mut controls) = self.controls.take() {
            let _ = controls.set_playback(MediaPlayback::Stopped);
            let _ = controls.detach();
        }
        self.playing = None;
    }
}

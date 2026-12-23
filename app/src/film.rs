//! Animated pictures. A `Film` is decoded by a thread frame by frame while it plays; a paused picture rests
//! on the frame it shows. The pictures of the cards play all day, so they keep their frames and are decoded
//! only once; for the others only the frame on screen and the next one are in memory. A `Small` one also
//! keeps its frames.
use crate::motion::{self, key};
use async_channel::{Receiver, Sender};
use gpui::{
    App, Context, Entity, IntoElement, ObjectFit, Pixels, Render, RenderImage, Styled, StyledImage, Task, Window, div,
    img, prelude::*, px,
};
use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, Frame};
use std::cell::Cell;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, LazyLock};
use std::thread;
use std::time::{Duration, Instant};

/// Most pictures change every 50 ms. Those on screen together do it at the same moment, so they share
/// one frame of the window.
const BEAT: u64 = 50_000;

/// The largest a film is shown, in pixels of the screen; larger files are made as small.
static SIDE: AtomicU32 = AtomicU32::new(256);

pub fn set_scale(scale: f32) {
    SIDE.store((110. * scale).round() as u32, Relaxed);
}

type Shown = (Arc<RenderImage>, Duration);

#[derive(Default)]
pub struct Film {
    /// Of the corners.
    pub radius: Cell<Pixels>,
    /// How much of the picture is painted; the element around it applies it.
    pub opacity: Cell<f32>,
    path: PathBuf,
    /// Another film: while it shows the same file, this one shows its frames instead of its own.
    twin: Option<Entity<Film>>,
    twinned: bool,
    still: Option<Arc<RenderImage>>,
    /// The pictures before this one, while newer ones fade in over them, each with its round. With quick
    /// changes there are several.
    old: Vec<(Arc<RenderImage>, usize)>,
    round: usize,
    /// The picture is still on its way in.
    fades: bool,
    moving: Option<Arc<RenderImage>>,
    playing: bool,
    /// The frames to come, kept while paused so the picture goes on from where it stopped.
    frames: Option<Receiver<(usize, Shown)>>,
    keeps: bool,
    /// The frames so far; all of them once `whole`.
    kept: Vec<Shown>,
    whole: bool,
    /// The one of them on the screen.
    at: usize,
    loading: Option<Task<()>>,
    playback: Option<Task<()>>,
}

impl Film {
    pub fn new(path: PathBuf, cx: &mut Context<Self>) -> Self {
        let mut film = Self { keeps: false, ..Self::empty(cx) };
        film.show(path, cx);
        film
    }

    /// One that keeps its frames.
    pub fn empty(cx: &mut Context<Self>) -> Self {
        cx.on_release(|film, cx| {
            film.forget(cx);
            film.uncover(0, cx);
            for picture in [film.still.take(), film.moving.take()].into_iter().flatten() {
                cx.drop_image(picture, None);
            }
        })
        .detach();
        Self { radius: Cell::new(px(12.)), opacity: Cell::new(1.), keeps: true, ..Self::default() }
    }

    /// What comes next fades in over `last`.
    fn cover(&mut self, last: Arc<RenderImage>) {
        self.old.push((last, self.round));
        self.round += 1;
        self.fades = true;
    }

    /// Lets go of the pictures below the last `count` ones.
    fn uncover(&mut self, count: usize, cx: &mut App) {
        for (picture, _) in self.old.drain(..self.old.len() - count) {
            cx.drop_image(picture, None);
        }
    }

    /// Stops and lets go of the frames.
    fn forget(&mut self, cx: &mut App) {
        (self.frames, self.playback, self.whole) = (None, None, false);
        for (picture, _) in self.kept.drain(..) {
            cx.drop_image(picture, None);
        }
    }

    /// A film that shows the frames of `twin` whenever both show the same file.
    pub fn beside(twin: Entity<Film>, cx: &mut Context<Self>) -> Self {
        Self { twin: Some(twin), ..Self::empty(cx) }
    }

    /// The frame on the screen.
    pub fn frame(&self, cx: &App) -> Option<Arc<RenderImage>> {
        let twin = self.twin.as_ref().filter(|_| self.twinned).map(|t| t.read(cx));
        twin.and_then(|t| t.frame(cx)).or_else(|| self.moving.clone()).or_else(|| self.still.clone())
    }

    fn meets_twin(&self, cx: &App) -> bool {
        self.twin.as_ref().map(|t| t.read(cx)).is_some_and(|t| t.path == self.path && t.still.is_some())
    }

    pub fn shows(&self, path: &Path) -> bool {
        self.path == path
    }

    /// Nothing but its frame has to be painted.
    pub fn is_steady(&self) -> bool {
        !self.fades
    }

    /// Can the file be seen already?
    pub fn ready(&self, path: &Path) -> bool {
        self.path == path && self.still.is_some() && self.loading.is_none()
    }

    /// Goes on with the frames of the twin or its own, once the twin has changed or is about to.
    pub fn pair(&mut self, together: bool, cx: &mut Context<Self>) {
        let together = together && self.still.is_some() && self.meets_twin(cx);
        if self.twinned == together {
            return;
        }
        let last = self.frame(cx);
        self.twinned = together;
        if let Some(last) = last {
            self.cover(last);
        }
        self.moving = None;
        self.forget(cx);
        self.start(cx);
    }

    /// Begins with the frame another film has arrived at, without a fade.
    pub fn take(&mut self, other: &Entity<Film>, cx: &mut Context<Self>) {
        let (path, frame) = (other.read(cx).path.clone(), other.read(cx).frame(cx));
        if frame.is_none() {
            return;
        }
        self.path = path;
        self.uncover(0, cx);
        replace(&mut self.moving, None, cx);
        replace(&mut self.still, frame, cx);
        (self.twinned, self.fades) = (false, false);
        self.loading = None;
        self.forget(cx);
        self.start(cx);
    }

    /// Changes the picture. The old one stays until the new one is ready.
    pub fn show(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.path == path {
            return;
        }
        self.path = path.clone();
        self.forget(cx);
        self.loading = Some(cx.spawn(async move |film, cx| {
            let still = cx.background_spawn(async move { first_frame(&path) }).await;
            film.update(cx, |film, cx| {
                if let Some(still) = still {
                    // The picture fades from the frame it had arrived at.
                    match film.frame(cx) {
                        Some(last) => film.cover(last),
                        None => film.fades = true,
                    }
                    replace(&mut film.still, Some(still), cx);
                    film.twinned = film.meets_twin(cx);
                }
                replace(&mut film.moving, None, cx);
                film.start(cx);
                film.loading = None;
                cx.notify();
            })
            .ok();
        }));
    }

    pub fn play(&mut self, on: bool, cx: &mut Context<Self>) {
        let on = on && !cx.reduce_motion();
        if self.playing == on {
            return;
        }
        self.playing = on;
        if on {
            self.start(cx);
        } else {
            self.playback = None;
        }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if !self.playing || self.twinned || self.still.is_none() {
            return;
        }
        let frames = || self.frames.get_or_insert_with(|| decode(self.path.clone())).clone();
        let mut frames = (!self.whole).then(frames);
        self.playback = Some(cx.spawn(async move |film, cx| {
            let mut due = beat(Instant::now());
            loop {
                let next = match &frames {
                    Some(new) => {
                        let Ok((index, new)) = new.recv().await else { return };
                        film.update(cx, |film, _| film.keep(index, new))
                    }
                    None => film.update(cx, |film, _| film.next()),
                };
                let Ok((picture, delay)) = next else { return };
                cx.background_executor().timer(due.saturating_duration_since(Instant::now())).await;
                let now = Instant::now();
                due = if now > due + delay { beat(now) } else { due + delay };
                let shown = film.update(cx, |film, cx| {
                    replace(&mut film.moving, Some(picture), cx);
                    cx.notify();
                    film.whole
                });
                match shown {
                    // The thread has nothing more to do.
                    Ok(whole) if whole => frames = None,
                    Ok(_) => {}
                    Err(_) => return,
                }
            }
        }));
    }

    /// Takes the next frame from the thread, which begins anew after the last one.
    fn keep(&mut self, index: usize, new: Shown) -> Shown {
        if !self.keeps {
            return new;
        }
        if index == 0 && !self.kept.is_empty() {
            (self.whole, self.at, self.frames) = (true, 0, None);
            return self.kept[0].clone();
        }
        self.kept.push(new.clone());
        new
    }

    fn next(&mut self) -> Shown {
        self.at = (self.at + 1) % self.kept.len();
        self.kept[self.at].clone()
    }

    pub fn is_playing(&self) -> bool {
        self.playing && self.playback.is_some()
    }
}

/// Frees the GPU copy of the old picture, which GPUI keeps until told otherwise.
fn replace(slot: &mut Option<Arc<RenderImage>>, new: Option<Arc<RenderImage>>, cx: &mut App) {
    if let Some(old) = std::mem::replace(slot, new) {
        cx.drop_image(old, None);
    }
}

impl Render for Film {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // How far each has come in, the lowest first.
        let mut come = Vec::new();
        if self.fades {
            let rounds = self.old.iter().map(|(_, round)| *round).chain([self.round]);
            let fade = |round| motion::enter(key(("film", round), "fade"), motion::LONG, window, cx);
            come.extend(rounds.map(fade));
            let whole = come.iter().rposition(|t| *t >= 1.).unwrap_or(0);
            come.drain(..whole);
            self.uncover(self.old.len() - whole, cx);
            self.fades = come != [1.];
        }
        if !self.old.is_empty() {
            come[0] = 1.;
        }
        let shares = shares(&come, self.opacity.get());
        let radius = self.radius.get();
        let layer = |picture| img(picture).absolute().size_full().object_fit(ObjectFit::Cover).rounded(radius);
        let all = self.old.iter().map(|(picture, _)| picture.clone()).chain(self.frame(cx)).collect::<Vec<_>>();
        let share = |i: usize| shares.get(i).copied().unwrap_or(1.);
        div()
            .relative()
            .size_full()
            .children(all.into_iter().enumerate().map(|(i, picture)| layer(picture).opacity(share(i))))
    }
}

/// The opacity of each of some pictures on top of each other, the lowest first, when they have `come` in
/// this far. All are painted with `opacity` on top, so a full lower picture would shine through a dimmed
/// upper one until the end.
fn shares(come: &[f32], opacity: f32) -> Vec<f32> {
    let (mut left, mut through) = (1., 1.);
    let mut shares = Vec::with_capacity(come.len());
    for t in come.iter().rev() {
        let share = if left <= 0. { 0. } else { left * t / through };
        shares.push(share);
        left *= 1. - t;
        through *= 1. - share * opacity;
    }
    shares.reverse();
    shares
}

/// The next moment at which pictures change.
fn beat(time: Instant) -> Instant {
    static FIRST: LazyLock<Instant> = LazyLock::new(Instant::now);
    let since = time.saturating_duration_since(*FIRST).as_micros() as u64;
    *FIRST + Duration::from_micros(since.div_ceil(BEAT) * BEAT)
}

/// A picture of a few pixels with all its frames.
pub struct Small {
    pub opacity: Cell<f32>,
    frames: Vec<Shown>,
    at: usize,
    playing: bool,
    _loading: Task<()>,
    playback: Option<Task<()>>,
}

impl Small {
    pub fn new(path: PathBuf, side: u32, cx: &mut Context<Self>) -> Self {
        cx.on_release(|small, cx| {
            for (picture, _) in small.frames.drain(..) {
                cx.drop_image(picture, None);
            }
        })
        .detach();
        let loading = cx.spawn(async move |small, cx| {
            let frames = cx.background_spawn(async move { frames(&path, side, usize::MAX) }).await;
            small
                .update(cx, |small, cx| {
                    small.frames = frames;
                    small.start(cx);
                    cx.notify();
                })
                .ok();
        });
        Self { opacity: Cell::new(1.), frames: Vec::new(), at: 0, playing: false, _loading: loading, playback: None }
    }

    pub fn play(&mut self, on: bool, cx: &mut Context<Self>) {
        let on = on && !cx.reduce_motion();
        if std::mem::replace(&mut self.playing, on) != on {
            self.start(cx);
        }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        self.playback = (self.playing && self.frames.len() > 1).then(|| {
            cx.spawn(async move |small, cx| {
                let mut due = beat(Instant::now());
                loop {
                    cx.background_executor().timer(beat(due).saturating_duration_since(Instant::now())).await;
                    let next = small.update(cx, |small, cx| {
                        small.at = (small.at + 1) % small.frames.len();
                        cx.notify();
                        small.frames[small.at].1
                    });
                    let Ok(delay) = next else { return };
                    let now = Instant::now();
                    due = if now > due + delay { beat(now) } else { due + delay };
                }
            })
        });
    }
}

impl Small {
    pub fn frame(&self) -> Option<Arc<RenderImage>> {
        self.frames.get(self.at).map(|(picture, _)| picture.clone())
    }
}

impl Render for Small {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picture = self.frame();
        div().size_full().opacity(self.opacity.get()).children(picture.map(small))
    }
}

/// Of the corners of a small picture.
pub const ROUND: f32 = 9.;

/// How a small picture lies in its place.
pub fn small(picture: Arc<RenderImage>) -> gpui::Img {
    img(picture).size_full().object_fit(ObjectFit::Cover).rounded(px(ROUND))
}

/// The first frames of a file, made as small as they are shown.
pub fn frames(path: &Path, side: u32, count: usize) -> Vec<Shown> {
    let Ok(bytes) = std::fs::read(path) else { return Vec::new() };
    let Ok(film) = GifDecoder::new(Cursor::new(bytes)) else { return Vec::new() };
    let frames = film.into_frames().take(count).map_while(Result::ok);
    frames
        .map(|frame| {
            let delay = frame.delay();
            let small = image::imageops::thumbnail(frame.buffer(), side, side);
            picture(Frame::from_parts(small, 0, 0, delay))
        })
        .collect()
}

/// A picture that does not move, made as small as it is shown.
pub fn still(path: &Path, side: u32) -> Option<Arc<RenderImage>> {
    let picture = image::open(path).ok()?.resize(side, side, image::imageops::FilterType::Triangle);
    Some(picture_of(picture.into_rgba8()))
}

fn picture_of(mut pixels: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2); // GPUI wants BGRA
    }
    Arc::new(RenderImage::new([Frame::new(pixels)]))
}

fn picture(frame: Frame) -> Shown {
    let delay = Duration::from(frame.delay()).max(Duration::from_millis(20));
    let mut pixels = frame.into_buffer();
    let side = SIDE.load(Relaxed);
    if pixels.width() > side {
        pixels = image::imageops::resize(&pixels, side, side, image::imageops::FilterType::Triangle);
    }
    (picture_of(pixels), delay)
}

fn first_frame(path: &Path) -> Option<Arc<RenderImage>> {
    let bytes = std::fs::read(path).ok()?;
    let frame = GifDecoder::new(Cursor::new(bytes)).ok()?.into_frames().next()?.ok()?;
    Some(picture(frame).0)
}

/// Plays the file in a loop. The thread waits while two frames are ready and ends with the receiver.
fn decode(path: PathBuf) -> Receiver<(usize, Shown)> {
    let (frames, receiver) = async_channel::bounded(1);
    thread::spawn(move || {
        let Ok(bytes) = std::fs::read(path) else { return };
        while round(&bytes, &frames).is_some_and(|count| count > 1) {}
    });
    receiver
}

/// Returns the number of frames, or `None` once nobody is watching or the file is broken.
fn round(bytes: &[u8], frames: &Sender<(usize, Shown)>) -> Option<usize> {
    let mut count = 0;
    for frame in GifDecoder::new(Cursor::new(bytes)).ok()?.into_frames() {
        frames.send_blocking((count, picture(frame.ok()?))).ok()?;
        count += 1;
    }
    Some(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dimmed_picture_changes_without_a_ghost() {
        assert_eq!((shares(&[1., 0.], 0.5), shares(&[1., 1.], 0.5)), (vec![1., 0.], vec![0., 1.]));
        assert_eq!(shares(&[1., 0.7], 1.)[0], 1., "a full picture covers the old one by itself");
        assert_eq!(shares(&[0.4], 0.5), [0.4], "the first one comes out of nothing");
        // What shines through from behind all of them stays the same all the way.
        for come in [&[1., 0.][..], &[1., 0.6], &[1., 0.8, 0.3], &[1., 0.9, 0.5, 0.1]] {
            let behind = shares(come, 0.5).iter().map(|share| 1. - 0.5 * share).product::<f32>();
            assert!((behind - 0.5).abs() < 1e-6, "{come:?}");
        }
    }
}

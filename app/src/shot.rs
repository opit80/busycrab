//! `--shot <folder> [--size 960x680] [--script <file>]`: plays a script against the real window,
//! saves pictures and exits. It is only in builds with the `shot` feature and never activates its
//! window. Input goes straight into the window, never through Windows.
//!
//! One command per line, sizes and places in logical pixels, times in milliseconds:
//! `open <page>` · `wait <ms>` · `move <x> <y>` · `click <x> <y>` · `down`/`up <x> <y>` ·
//! `along <x> <y> <x> <y> <ms> [<ms>]` · `scroll <x> <y> <dy>` ·
//! `key <keystroke>` · `type <text>` · `size <w> <h>` · `panel <file>` · `stats <file>` · `effects on|off` ·
//! `pace <times slower>` · `cost <name>` · `still <name> [x y w h]` · `film <name> <frames> <step> [x y w h] [columns]`
//!
//! `film` draws one contact sheet, read row by row. The motion runs slower by `SLOW` meanwhile, from the
//! command before `film` on, so a `step` of 16 really shows what is 16 ms apart. During the film after an
//! `along` the pointer goes that way with the button down, and lets go at the second time.
use crate::Page;
use crate::model::{parse_panel, parse_stats};
use crate::motion;
use crate::service::Event;
use crate::view::Busycrab;
use gpui::{
    App, AsyncWindowContext, Bounds, Entity, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, Point, ScrollDelta, ScrollEvent, Window, WindowBounds, WindowOptions, point, px, size,
};
use image::{RgbaImage, imageops};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const SLOW: u32 = 12;

/// Every page at rest; the troubleshooter needs a few seconds.
const PAGES: &str = "wait 1500\nopen card\nwait 1000\nstill card\nopen animations\nwait 1000\nstill animations\n\
    open stats\nwait 1500\nstill stats\nopen settings\nwait 9000\nstill settings";

pub struct Shot {
    folder: PathBuf,
    size: (f32, f32),
    script: String,
    /// The left button, between `down` and `up`.
    down: std::cell::Cell<bool>,
    /// What the hand does during the next film.
    along: std::cell::RefCell<Vec<f32>>,
}

impl Shot {
    pub fn new(folder: &str, size: Option<&String>, script: Option<&String>) -> Self {
        let size = size.and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
        let script = script.and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_else(|| PAGES.into());
        Self {
            folder: folder.into(),
            size: size.unwrap_or((960., 680.)),
            script,
            down: Default::default(),
            along: Default::default(),
        }
    }

    pub fn options(&self, options: WindowOptions, cx: &App) -> WindowOptions {
        let bounds = Bounds::centered(None, size(px(self.size.0), px(self.size.1)), cx);
        WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), focus: false, ..options }
    }

    /// The window as it is now, or a part of it.
    fn picture(&self, part: &[f32], cx: &mut AsyncWindowContext) -> Option<RgbaImage> {
        cx.update(|window, cx| {
            // By the clock, also while the screen sleeps and asks for no frames.
            window.refresh();
            window.draw(cx).clear(cx);
            let image = match window.render_to_image() {
                Ok(image) => image,
                Err(error) => {
                    std::fs::write(self.folder.join("error.txt"), error.to_string()).ok();
                    return None;
                }
            };
            let [x, y, w, h] = *part else { return Some(image) };
            let scale = window.scale_factor();
            let [x, y, w, h] = [x, y, w, h].map(|v| (v * scale) as u32);
            Some(imageops::crop_imm(&image, x, y, w, h).to_image())
        })
        .ok()
        .flatten()
    }

    /// The pointer on its way through a film, `time` milliseconds after its start.
    fn hand(&self, along: &[f32], time: f32, cx: &mut AsyncWindowContext) {
        let [x, y, to_x, to_y, takes, ref rest @ ..] = *along else { return };
        let t = (time / takes).min(1.);
        let t = t * t * (3. - 2. * t);
        let position = point(px(x + (to_x - x) * t), px(y + (to_y - y) * t));
        let up = rest.first().is_some_and(|up| time >= *up);
        let event = if up && self.down.replace(false) {
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            })
        } else if self.down.get() {
            let pressed_button = Some(MouseButton::Left);
            PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button, modifiers: Modifiers::none() })
        } else {
            return;
        };
        cx.update(|window, cx| window.dispatch_event(event, cx)).ok();
    }

    async fn film(&self, name: &str, numbers: &[f32], cx: &mut AsyncWindowContext) {
        let [frames, step, rest @ ..] = numbers else { return };
        let (part, columns) = rest.split_at(rest.len().min(4));
        let columns = columns.first().map_or(4, |c| *c as u32);
        let start = Instant::now();
        let mut pictures = Vec::new();
        let along = self.along.take();
        for i in 0..*frames as u32 {
            let due = Duration::from_secs_f32(step * i as f32 * SLOW as f32 / 1000.);
            cx.background_executor().timer(due.saturating_sub(start.elapsed())).await;
            self.hand(&along, step * i as f32, cx);
            pictures.extend(self.picture(part, cx));
        }
        let different = pictures.windows(2).filter(|p: &&[RgbaImage]| p[0] != p[1]).count();
        // A film with hardly any change was held up; take it again.
        let line = format!("{name}: {different} changes in {frames} frames\n");
        let log = std::fs::OpenOptions::new().create(true).append(true).open(self.folder.join("film.log"));
        log.and_then(|mut log| std::io::Write::write_all(&mut log, line.as_bytes())).ok();
        let Some((w, h)) = pictures.first().map(|p| (p.width() / 2, p.height() / 2)) else { return };
        let rows = (pictures.len() as u32).div_ceil(columns);
        let mut sheet = RgbaImage::from_pixel(columns * (w + 6), rows * (h + 6), image::Rgba([70, 90, 130, 255]));
        for (i, picture) in pictures.iter().enumerate() {
            let small = imageops::resize(picture, w, h, imageops::FilterType::Triangle);
            let i = i as u32;
            imageops::replace(&mut sheet, &small, (i % columns * (w + 6)).into(), (i / columns * (h + 6)).into());
        }
        sheet.save(self.folder.join(format!("{name}.png"))).ok();
        motion::set_pace(1);
    }

    async fn run(&self, view: &Entity<Busycrab>, line: &str, films: bool, cx: &mut AsyncWindowContext) {
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        let numbers = |text: &str| text.split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<f32>>();
        let at = numbers(rest);
        let place = || point(px(at.first().copied().unwrap_or(0.)), px(at.get(1).copied().unwrap_or(0.)));
        if films {
            motion::set_pace(SLOW);
        }
        let send = |event: PlatformInput, cx: &mut AsyncWindowContext| {
            cx.update(|window, cx| window.dispatch_event(event, cx)).ok();
        };
        let left = MouseButton::Left;
        let pressed_button = self.down.get().then_some(left);
        let hover = |position| {
            PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button, modifiers: Modifiers::none() })
        };
        let press = |position: Point<_>| {
            PlatformInput::MouseDown(MouseDownEvent { button: left, position, click_count: 1, ..Default::default() })
        };
        let release = |position: Point<_>| {
            PlatformInput::MouseUp(MouseUpEvent { button: left, position, click_count: 1, ..Default::default() })
        };
        match command {
            "wait" => {
                cx.background_executor().timer(Duration::from_millis(at.first().map_or(0, |ms| *ms as u64))).await
            }
            "pace" => motion::set_pace(at.first().map_or(1, |n| *n as u32)),
            "open" => {
                let page = Page::parse(rest).unwrap_or_default();
                cx.update(|window, cx| view.update(cx, |view, cx| view.open(page, window, cx))).ok();
            }
            "move" => send(hover(place()), cx),
            "down" => {
                self.down.set(true);
                send(press(place()), cx);
            }
            "up" => {
                self.down.set(false);
                send(release(place()), cx);
            }
            "along" => *self.along.borrow_mut() = at,
            "click" => {
                for event in [hover(place()), press(place()), release(place())] {
                    send(event, cx);
                }
            }
            "scroll" => {
                let delta = ScrollDelta::Pixels(point(px(0.), px(at.get(2).copied().unwrap_or(0.))));
                send(PlatformInput::Scroll(ScrollEvent { position: place(), delta, ..Default::default() }), cx);
            }
            "key" => {
                let Ok(key) = Keystroke::parse(rest.to_owned().leak()) else { return };
                cx.update(|window, cx| window.dispatch_keystroke(key, cx)).ok();
            }
            "type" => {
                for c in rest.chars() {
                    let key = Keystroke { key: c.to_string(), key_char: Some(c.to_string()), ..Default::default() };
                    cx.update(|window, cx| window.dispatch_keystroke(key, cx)).ok();
                }
            }
            "size" => {
                cx.update(|window, _| window.resize(size(px(at[0]), px(at[1])))).ok();
            }
            "panel" | "stats" => {
                let Ok(json) = std::fs::read_to_string(rest) else { return };
                let event = if command == "panel" {
                    parse_panel(&json).map(|p| Event::Panel(p.into()))
                } else {
                    parse_stats(&json).map(|s| Event::Stats(s.into()))
                };
                let Some(event) = event else { return };
                cx.update(|window, cx| view.update(cx, |view, cx| view.receive(event, window, cx))).ok();
            }
            "cost" => {
                let start = Instant::now();
                for _ in 0..100 {
                    let draw = |window: &mut Window, cx: &mut App| {
                        window.refresh();
                        window.draw(cx).clear(cx);
                    };
                    cx.update(draw).ok();
                }
                let line = format!(
                    "{rest}: {:.2} ms for a frame with everything in it\n",
                    start.elapsed().as_secs_f32() * 10.
                );
                std::fs::write(self.folder.join(format!("{rest}.txt")), line).ok();
            }
            "effects" => {
                cx.update(|_, cx| cx.set_reduce_motion(rest == "off")).ok();
            }
            "still" => {
                let (name, part) = rest.split_once(' ').unwrap_or((rest, ""));
                if let Some(picture) = self.picture(&numbers(part), cx) {
                    picture.save(self.folder.join(format!("{name}.png"))).ok();
                }
            }
            "film" => {
                let (name, part) = rest.split_once(' ').unwrap_or((rest, ""));
                self.film(name, &numbers(part), cx).await;
            }
            _ => {}
        }
    }

    pub fn take(self, view: Entity<Busycrab>, window: &mut Window, cx: &mut App) {
        std::fs::create_dir_all(&self.folder).ok();
        window
            .spawn(cx, async move |cx| {
                let lines: Vec<_> = self.script.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                for (i, line) in lines.iter().enumerate() {
                    let films = lines.get(i + 1).is_some_and(|next| next.starts_with("film"));
                    self.run(&view, line, films, cx).await;
                }
                cx.update(|_, cx| cx.quit()).ok();
            })
            .detach();
    }
}

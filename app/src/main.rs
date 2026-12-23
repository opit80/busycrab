#![cfg_attr(not(test), windows_subsystem = "windows")]

mod arrange;
#[cfg(test)]
mod arrange_tests;
mod blocks;
mod draft;
mod film;
mod idle;
mod instance;
mod layout;
mod model;
mod motion;
mod pages;
mod paths;
mod replica;
mod screen;
mod service;
#[cfg(feature = "shot")]
mod shot;
mod side;
mod states;
#[cfg(test)]
mod states_tests;
#[cfg(test)]
mod tests;
mod ui;
mod view;

use gpui::{App, AppContext, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use instance::Instance;
use service::Service;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Card,
    Animations,
    Stats,
    Settings,
}

impl Page {
    pub const ALL: [Self; 4] = [Self::Card, Self::Animations, Self::Stats, Self::Settings];

    pub fn name(self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Animations => "animations",
            Self::Stats => "stats",
            Self::Settings => "settings",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |flag: &str| args.iter().skip_while(|a| *a != flag).nth(1);
    let page = after("--page").and_then(|p| Page::parse(p));

    let Some(instance) = Instance::acquire(&paths::pipe_name(&paths::home()), page) else { return };
    let (events, inbox) = async_channel::unbounded();
    instance.listen(events.clone());
    let service = Service::start(events);
    service.send("app");

    let last = service.clone();
    #[cfg(feature = "shot")]
    let shot = after("--shot").map(|dir| shot::Shot::new(dir, after("--size"), after("--script")));
    gpui_platform::application().run(move |cx| {
        start(cx);
        let options = window_options(cx);
        #[cfg(feature = "shot")]
        let options = match &shot {
            Some(shot) => shot.options(options, cx),
            None => options,
        };
        let window = cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| view::Busycrab::new(service, inbox, page, window, cx));
            #[cfg(feature = "shot")]
            if let Some(shot) = shot {
                shot.take(view.clone(), window, cx);
            }
            cx.new(|cx| gpui_component::Root::new(view, window, cx))
        });
        if window.is_err() {
            cx.quit();
        }
    });
    // From here on a new start opens a new window, even while the last texts are still on their way.
    drop(instance);
    last.finish(Duration::from_secs(60));
}

/// Global set-up, shared with the tests.
fn start(cx: &mut App) {
    gpui_component::init(cx);
    ui::theme(cx);
    cx.bind_keys(
        ["ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4"]
            .into_iter()
            .enumerate()
            .map(|(index, keys)| KeyBinding::new(keys, view::Go(index), None)),
    );
}

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1060.), px(700.)), cx))),
        window_min_size: Some(size(px(720.), px(480.))),
        titlebar: Some(TitlebarOptions { title: Some("Busycrab".into()), ..Default::default() }),
        app_id: Some("Busycrab".into()),
        ..Default::default()
    }
}

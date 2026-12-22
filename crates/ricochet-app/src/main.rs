//! Ricochet: a fast, native API client. Requests are files; teams share them through GitHub.

mod actions;
mod app;
mod assets;
mod state;
mod text_input;
mod theme;
mod view;

use std::path::PathBuf;

use gpui::{
    prelude::*, px, size, App, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let open = std::env::args().nth(1).map(PathBuf::from);

    Application::new()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            text_input::bind_keys(cx);
            actions::bind_keys(cx);
            cx.on_action(|_: &actions::Quit, cx| cx.quit());

            let bounds = Bounds::centered(None, size(px(1320.), px(840.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Ricochet".into()),
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(900.), px(560.))),
                    app_id: Some("dev.ricochet.app".into()),
                    ..Default::default()
                },
                |window, cx| cx.new(|cx| app::Ricochet::new(open.clone(), window, cx)),
            )
            .expect("couldn't open the window");
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
        });
}

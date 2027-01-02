//! Explicit private mock authentication agent UI. No real credential field.
mod view;
use bd_gui::ui::App;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args == ["--help"] || args == ["-h"] {
        println!(
            "bd-polkit --fixture | --headless-check\nPrivate mock authentication prompt. No host D-Bus, PAM or authorization."
        );
        return;
    }
    let headless = args == ["--headless-check"];
    if !headless && args != ["--fixture"] {
        eprintln!("Explicit --fixture required. Real authentication is not enabled.");
        std::process::exit(2);
    }
    let Ok(fixture) = bd_polkit::fixture::Fixture::new() else {
        eprintln!("Private mock polkit fixture unavailable");
        std::process::exit(1);
    };
    if !fixture.begin() {
        eprintln!("Could not start private request");
        std::process::exit(1);
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while fixture.model.snapshot().prompt.is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    if fixture.model.snapshot().prompt.is_none() {
        eprintln!("Private request did not arrive");
        std::process::exit(1);
    }
    let passed = std::rc::Rc::new(std::cell::Cell::new(false));
    let done = passed.clone();
    bd_gui::runtime::RuntimeApp::new()
        .with_headless(headless)
        .with_theme_sync(false)
        .run(move |cx: &mut App| {
            let Ok(spec) = bd_gui::AppWindowSpec::standard("org.babydragon.polkit.fixture") else {
                cx.quit();
                return;
            };
            let spec = spec.with_title("Baby Dragon Authentication · Development fixture");
            let opening = bd_gui::runtime::open_window(cx, &spec, move |_, cx| {
                view::Authentication::new(fixture, cx)
            });
            cx.spawn(async move |cx| match opening.await {
                Ok(_) => {
                    cx.update(|cx| cx.activate(true));
                    if headless {
                        cx.background_executor()
                            .timer(Duration::from_millis(250))
                            .await;
                        done.set(true);
                        cx.update(|cx| cx.quit())
                    }
                }
                Err(_) => cx.update(|cx| cx.quit()),
            })
            .detach();
        });
    if headless && !passed.get() {
        std::process::exit(1);
    }
    if headless {
        println!("PASS private D-Bus authentication fixture rendered headless");
    }
}

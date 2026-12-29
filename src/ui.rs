//! The PC window and the tray icon. Closing the window frees its web view; the service keeps running.
use std::{path::Path, process::Command, sync::Arc};

use tao::{
    dpi::LogicalSize,
    event::{Event, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget},
    window::{Theme, Window, WindowBuilder},
};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use crate::lang::t;
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

/// The only outside page the window may open: where the user makes the password Deck asks for.
const APP_PASSWORDS: &str = "https://myaccount.google.com/apppasswords";

#[derive(Debug)]
pub enum Ask { Show, Quit, Lang }

pub fn run(dir: &Path, port: u16, hidden: bool, start: impl FnOnce(EventLoopProxy<Ask>)) -> ! {
    let events = EventLoopBuilder::<Ask>::with_user_event().build();
    start(events.create_proxy());

    let show = MenuItem::new(t("Mở Deck"), true, None);
    let quit = MenuItem::new(t("Thoát"), true, None);
    let menu = Menu::with_items(&[&show, &quit]).expect("tray menu");
    let (rgba, size) = icon();
    let tray = TrayIconBuilder::new()
        .with_tooltip("Deck")
        .with_icon(tray_icon::Icon::from_rgba(rgba, size, size).expect("tray icon"))
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .expect("tray icon");
    let ask = events.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            _ = ask.send_event(Ask::Show);
        }
    }));
    let ask = events.create_proxy();
    let quits = quit.id().clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        _ = ask.send_event(if e.id == quits { Ask::Quit } else { Ask::Show });
    })));

    let base = format!("http://localhost:{port}/");
    let mut data = WebContext::new(Some(dir.join("webview")));
    let mut open: Option<(WebView, Window)> = None;
    events.run(move |event, target, flow| {
        let _keep = &tray;
        *flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) if !hidden => open = window(target, &mut data, &base),
            Event::UserEvent(Ask::Show) => match &open {
                Some((_, w)) => {
                    w.set_minimized(false);
                    w.set_focus();
                }
                None => open = window(target, &mut data, &base),
            },
            Event::UserEvent(Ask::Lang) => { show.set_text(t("Mở Deck")); quit.set_text(t("Thoát")); }
            Event::UserEvent(Ask::Quit) => *flow = ControlFlow::Exit,
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => open = None,
            _ => {}
        }
    })
}

/// Falls back to the browser on a PC without the WebView2 runtime.
fn window(target: &EventLoopWindowTarget<Ask>, data: &mut WebContext, base: &str) -> Option<(WebView, Window)> {
    let page = format!("{base}pc.html");
    let (rgba, size) = icon();
    let made = WindowBuilder::new()
        .with_title("Deck")
        .with_window_icon(tao::window::Icon::from_rgba(rgba, size, size).ok())
        .with_theme(Some(Theme::Dark))
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(980.0, 620.0))
        .build(target)
        .map_err(|e| e.to_string())
        .and_then(|w| {
            let (inside, outside) = (base.to_owned(), base.to_owned());
            let view = WebViewBuilder::new_with_web_context(data)
                .with_background_color((10, 19, 21, 255))
                // Otherwise F5, Ctrl + P and friends act on the page instead of being recorded as hotkeys.
                .with_browser_accelerator_keys(false)
                .with_navigation_handler(move |url| url.starts_with(&inside))
                .with_new_window_req_handler(move |url, _| {
                    if url.starts_with(&outside) || url == APP_PASSWORDS { browse(&url); }
                    NewWindowResponse::Deny
                })
                .with_url(&page)
                .build(&w)
                .map_err(|e| e.to_string())?;
            Ok((view, w))
        });
    made.inspect_err(|e| {
        eprintln!("Không mở được cửa sổ: {e}");
        browse(&page);
    }).ok()
}

fn browse(url: &str) {
    _ = Command::new("explorer").arg(url).spawn();
}

/// Four rounded tiles, one red like the muted mic.
fn icon() -> (Vec<u8>, u32) {
    const SIZE: i32 = 64;
    let mut rgba = vec![0; (SIZE * SIZE * 4) as usize];
    for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as i32 % SIZE, i as i32 / SIZE);
        // Distance from the centre of the nearest 28 px tile, less its straight edges, against a corner radius of 8.
        let off = |v: i32| ((v % 34 - 14).abs() - 6).max(0);
        if off(x).pow(2) + off(y).pow(2) <= 64 {
            px.copy_from_slice(if x < 32 && y < 32 { &[235, 72, 62, 255] } else { &[226, 238, 236, 255] });
        }
    }
    (rgba, SIZE as u32)
}

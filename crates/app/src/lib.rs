//! L'interface de BanaNats, dessinée directement par la carte graphique.

pub mod backend;
mod cache;
mod config;
mod format;
mod live;
mod model;
mod payload;
pub mod prefs;
pub mod services;
mod shell;
mod theme;
mod views;
mod widgets;

pub use shell::App;

/// Le point d'entrée dans un navigateur.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    use wasm_bindgen::JsCast;

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window().and_then(|window| window.document()).expect("page accessible");
        let canvas = document.get_element_by_id("bananats").expect("zone de dessin");
        let canvas = canvas.dyn_into::<web_sys::HtmlCanvasElement>().expect("zone de dessin");
        let create: eframe::AppCreator<'_> = Box::new(|context| {
            Ok(Box::new(App::new(&context.egui_ctx, backend::Backend, prefs::Storage::Browser)))
        });
        let started = eframe::WebRunner::new().start(canvas, eframe::WebOptions::default(), create).await;
        let Some(notice) = document.get_element_by_id("attente") else { return };
        match started {
            Ok(()) => notice.remove(),
            Err(_) => notice.set_text_content(Some(
                "Ce navigateur ne permet pas d'afficher BanaNats (WebGL est nécessaire).",
            )),
        }
    });
}

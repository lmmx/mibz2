//! The film in the browser: a frame's number goes in, its SVG comes out.
#![cfg(target_arch = "wasm32")]

use fframes_editor_controller::prelude::*;
use mibz2_film::{Film, FilmMedia, trace::Trace};

impl_wasm_bridge_for!(Film, FilmMedia);

lazy_static! {
    static ref MEDIA: FilmMedia = FilmMedia::prepare().expect("the film's fonts");
}

#[wasm_bindgen]
pub fn create_wasm_bridge() -> WasmBridge {
    console_error_panic_hook::set_once();
    WasmBridge::new(Film::new(Trace::load()), &MEDIA)
}

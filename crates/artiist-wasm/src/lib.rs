//! WASM bindings for Artiist
//!
//! This crate provides WebAssembly bindings for the artiist-core library.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn greet() -> String {
    "Hello from Artiist WASM!".to_string()
}

//! Writes the Swift side of `devtally-ffi`. Kept in the workspace so its version always matches.

fn main() {
    uniffi::uniffi_bindgen_swift()
}

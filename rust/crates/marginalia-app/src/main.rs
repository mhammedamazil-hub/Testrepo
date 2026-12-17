mod app;
mod state;
mod views;

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    let _rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to initialize Tokio runtime");
    #[cfg(not(target_arch = "wasm32"))]
    let _guard = _rt.enter();

    dioxus::launch(app::App);
}

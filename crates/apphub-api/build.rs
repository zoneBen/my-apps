use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"),
    );
    let dist_dir = manifest_dir.join("..").join("..").join("web").join("dist");
    let index = dist_dir.join("index.html");

    println!("cargo:rerun-if-changed={}", dist_dir.display());

    // Allow `cargo build/test` before the frontend has been built (e.g. in
    // backend-only CI jobs or a fresh clone). Packaging/CI always builds the
    // real `web/dist` first, which replaces this placeholder.
    if !index.exists() {
        if let Err(err) = std::fs::create_dir_all(&dist_dir) {
            println!("cargo:warning=failed to create web/dist placeholder: {err}");
            return;
        }
        let placeholder = "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\">\
<title>AppHub</title></head><body><div id=\"app\">AppHub frontend is not built yet.</div>\
</body></html>";
        if let Err(err) = std::fs::write(&index, placeholder) {
            println!("cargo:warning=failed to write web/dist placeholder: {err}");
        } else {
            println!(
                "cargo:warning=web/dist/index.html was missing; wrote a placeholder. \
                 Run `pnpm --dir web build` to embed the real frontend."
            );
        }
    }
}

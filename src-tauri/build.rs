fn main() {
    // Sürüm numarası buradan gelir; değişince program dosyasının özellikleri de yenilensin.
    println!("cargo:rerun-if-changed=../package.json");
    tauri_build::build()
}

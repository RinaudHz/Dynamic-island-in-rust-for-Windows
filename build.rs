fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "Dynamic Island (Rust)");
        res.set("FileDescription", "Central rápida translúcida para Windows em Rust");
        res.compile().expect("Failed to compile Windows icon resource");
    }
}

fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "Dynamic island");
        res.set("FileDescription", "Dynamic island");
        res.compile().expect("Failed to compile Windows icon resource");
    }
}

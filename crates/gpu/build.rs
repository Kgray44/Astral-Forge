fn main() {
    println!("cargo:rerun-if-changed=native");
    if std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-msvc") {
        cc::Build::new()
            .cpp(true)
            .std("c++17")
            .flag("/EHsc")
            .flag("/utf-8")
            .files([
                "native/windows.cpp",
                "native/nvidia.cpp",
                "native/other.cpp",
                "native/intel_fixture.cpp",
                "native/process_fixture.cpp",
            ])
            .compile("graphics");
        for lib in ["dxgi", "gdi32", "user32", "setupapi", "version"] {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
}

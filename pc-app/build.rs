use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/ebutyou.rc");
    println!("cargo:rerun-if-changed=assets/ebutyou.ico");
    println!("cargo:rerun-if-changed=web/index.html");
    println!("cargo:rerun-if-changed=web/style.css");
    println!("cargo:rerun-if-changed=web/app.js");

    if cfg!(target_os = "windows") && Path::new("assets/ebutyou.rc").exists() {
        let out_dir = match std::env::var("OUT_DIR") {
            Ok(v) => v,
            Err(_) => return,
        };
        let obj = format!("{out_dir}/ebutyou_res.o");
        let windres = if Path::new("E:/personal_tool/.rust-env/mingw64/bin/windres.exe").exists() {
            "E:/personal_tool/.rust-env/mingw64/bin/windres.exe"
        } else {
            "windres"
        };
        let status = Command::new(windres)
            .args(["assets/ebutyou.rc", "-O", "coff", "-o", &obj])
            .status();
        if let Ok(st) = status {
            if st.success() {
                println!("cargo:rustc-link-arg={obj}");
            } else {
                println!("cargo:warning=windres failed with status {st}");
            }
        }
    }
}

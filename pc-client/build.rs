use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/ajwanplay.rc");
    println!("cargo:rerun-if-changed=assets/ajwanplay.ico");
    println!("cargo:rerun-if-env-changed=AJWAN_BUILD_ID");

    let build_id = std::env::var("AJWAN_BUILD_ID").unwrap_or_else(|_| {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("b{secs}")
    });
    println!("cargo:rustc-env=AJWAN_BUILD_ID={build_id}");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res_obj = out_dir.join("ajwanplay_res.o");

    let status = Command::new("windres")
        .args(["assets/ajwanplay.rc", "-O", "coff", "-o"])
        .arg(&res_obj)
        .status();

    if let Ok(st) = status {
        if st.success() {
            println!("cargo:rustc-link-arg={}", res_obj.display());
        }
    }
}

//! Embed the existing multi-resolution icon in the MSVC executable for Windows Explorer.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    if env::var("TARGET").is_ok_and(|t| t.ends_with("-windows-msvc")) {
        let icon = PathBuf::from("assets/icon.ico");
        println!("cargo:rerun-if-changed={}", icon.display());
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        let rc = out.join("icon.rc");
        let res = out.join("icon.res");
        fs::write(&rc, "1 ICON \"icon.ico\"\n").unwrap();
        let mut compiler = PathBuf::from("rc.exe");
        // Cargo launched outside a Developer Shell may not have the Windows SDK on PATH.
        if let Some(base) = env::var_os("ProgramFiles(x86)") {
            let bin = PathBuf::from(base).join("Windows Kits/10/bin");
            if let Some(found) = fs::read_dir(bin)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path().join("x64/rc.exe"))
                .filter(|p| p.is_file())
                .max()
            {
                compiler = found;
            }
        }
        let status = Command::new(compiler)
            .current_dir(icon.parent().unwrap())
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg(&rc)
            .status();
        match status {
            Ok(s) if s.success() => println!("cargo:rustc-link-arg={}", res.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound =>
                println!("cargo:warning=Windows SDK rc.exe unavailable. Only the runtime window icon will be set."),
            _ => panic!("Failed to compile the Windows icon resource"),
        }
    }
}

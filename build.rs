use std::{env,fs,path::PathBuf,process::Command};

fn sdk_rc() -> Option<PathBuf> {
    let root=PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
    let mut dirs:Vec<_>=fs::read_dir(root).ok()?.filter_map(Result::ok).map(|e|e.path()).filter(|p|p.is_dir()).collect();
    dirs.sort();dirs.reverse();
    let arch=if env::var("PROCESSOR_ARCHITECTURE").unwrap_or_default().eq_ignore_ascii_case("ARM64"){"arm64"}else{"x64"};
    dirs.iter().map(|p|p.join(arch).join("rc.exe")).find(|p|p.is_file())
}

fn main() {
    println!("cargo:rerun-if-changed=assets/cursor-director.ico");
    println!("cargo:rerun-if-changed=build.rs");
    slint_build::compile("ui/settings.slint").expect("compile Slint UI");
    if env::var("CARGO_CFG_TARGET_OS").ok().as_deref()!=Some("windows"){return;}
    let dir=PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    fs::copy("assets/cursor-director.ico",dir.join("cursor-director.ico")).expect("copy cursor-director.ico");
    let rc=dir.join("cursor-director.rc");
    fs::write(&rc,"101 ICON \"cursor-director.ico\"\n").expect("write icon resource");
    let msvc=env::var("CARGO_CFG_TARGET_ENV").ok().as_deref()==Some("msvc");
    if msvc {
        let output=dir.join("cursor-director.res");
        let rc_exe=env::var_os("RC").map(PathBuf::from).or_else(sdk_rc).unwrap_or_else(||PathBuf::from("rc.exe"));
        let status=Command::new(rc_exe).current_dir(&dir).arg("/nologo").arg("/fo").arg(&output).arg(&rc).status().expect("Windows SDK resource compiler rc.exe is required");
        assert!(status.success(),"Icon resource compilation failed");
        println!("cargo:rustc-link-arg-bin=cursor-director={}",output.display());
    } else {
        let output=dir.join("cursor-director-icon.o");
        let compiler=env::var_os("WINDRES").unwrap_or_else(|| {
            if env::var("HOST").ok().as_deref() == env::var("TARGET").ok().as_deref() {
                "windres".into()
            } else {
                let target = env::var("TARGET").unwrap_or_default();
                format!("{}-w64-mingw32-windres", target.split('-').next().unwrap_or("x86_64")).into()
            }
        });
        let status=Command::new(compiler).current_dir(&dir).arg("-i").arg(&rc).arg("-O").arg("coff").arg("-o").arg(&output).status().expect("windres is required for GNU Windows builds");
        assert!(status.success(),"Icon resource compilation failed");
        println!("cargo:rustc-link-arg-bin=cursor-director={}",output.display());
    }
}

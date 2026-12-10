//! victory.exe exports `D3D12SDKVersion` and `D3D12SDKPath` (main.rs): Windows'
//! Direct3D 12 reads them from the process's executable to load Microsoft's
//! newer runtime from `D3D12\` beside it. An executable exports nothing by
//! itself, so the linker is told to.
//!
//! Direct3D 12 reads `D3D12SDKVersion` when `d3d12.dll` is loaded. Imported the
//! usual way, it is loaded before `main` runs, so the version `main` sets from
//! the `D3D12` folder (or Windows' own, without one) came too late and every
//! start asked for 614. Loaded on its first use instead, it reads that version.
//!
//! `/EXPORT:` and `/DELAYLOAD:` are MSVC's. A GNU linker takes the same two
//! names from a module definition file, and exporting them there also keeps
//! them from `--gc-sections`; without it the executable's export directory is
//! empty, Windows never sees a version, and every start asks its own Direct3D
//! 12 for shader model 6.6 — which Windows 10's stops at 6.5, so the game is
//! refused before a frame is drawn. `d3d12.dll` is imported the usual way
//! there: loaded before `main`, it reads the 614 the static starts with, which
//! is the version the `D3D12` folder holds.
/// The executable's name and icon as Windows shows them (Explorer, Task
/// Manager, AMD Software's game list): a VERSIONINFO naming the game and, when
/// there is one, an icon made beside the repository from the game's own logo
/// (`VICTORY_EXE_ICON=<.ico>`, else `..\VIctoryData\branding\game.ico`). No
/// artwork is kept in the repository. Compiled with the Windows SDK's
/// `rc.exe` (`RC=<path>`, else the newest under Windows Kits); without one,
/// the executable is left as it was.
fn branding(out: &std::path::Path) {
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let icon = std::env::var_os("VICTORY_EXE_ICON").map(std::path::PathBuf::from).unwrap_or_else(|| {
        manifest.join("..").join("..").join("..").join("VIctoryData").join("branding").join("game.ico")
    });
    println!("cargo:rerun-if-env-changed=VICTORY_EXE_ICON");
    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-changed={}", icon.display());
    let rc = std::env::var_os("RC").map(std::path::PathBuf::from).or_else(|| {
        let kits = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(kits)
            .ok()?
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        found.sort();
        found.pop()
    });
    let Some(rc) = rc else {
        println!("cargo:warning=no rc.exe: victory.exe keeps no name or icon of the game");
        return;
    };
    let name = "the title";
    let mut script = String::new();
    if icon.is_file() {
        script += &format!("1 ICON \"{}\"\n", icon.display().to_string().replace('\\', "\\\\"));
    }
    script += &format!(
        "1 VERSIONINFO\nFILEVERSION 1,0,0,0\nPRODUCTVERSION 1,0,0,0\nFILEOS 0x40004\nFILETYPE 0x1\n\
         BEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904b0\"\n  BEGIN\n\
           VALUE \"FileDescription\", \"{name}\"\n   VALUE \"ProductName\", \"{name}\"\n\
           VALUE \"InternalName\", \"victory\"\n   VALUE \"OriginalFilename\", \"victory.exe\"\n\
           VALUE \"FileVersion\", \"1.0.0.0\"\n   VALUE \"ProductVersion\", \"1.0.0.0\"\n  END\n END\n\
         BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x409, 1200\n END\nEND\n"
    );
    let rc_file = out.join("victory-branding.rc");
    let res = out.join("victory-branding.res");
    std::fs::write(&rc_file, script).expect("the .rc is written into OUT_DIR");
    match std::process::Command::new(&rc).arg("/nologo").arg("/fo").arg(&res).arg(&rc_file).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        other => println!("cargo:warning=rc.exe failed ({other:?}): victory.exe keeps no name or icon of the game"),
    }
}

fn main() {
    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => {
            let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
            branding(std::path::Path::new(&out));
            println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKVersion,DATA");
            println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKPath,DATA");
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:d3d12.dll");
            println!("cargo:rustc-link-arg-bins=delayimp.lib");
        }
        _ => {
            let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
            let def = std::path::Path::new(&out).join("victory-exports.def");
            std::fs::write(&def, "EXPORTS\nD3D12SDKVersion DATA\nD3D12SDKPath DATA\n")
                .expect("the .def is written into OUT_DIR");
            println!("cargo:rustc-link-arg-bins={}", def.display());
        }
    }
}
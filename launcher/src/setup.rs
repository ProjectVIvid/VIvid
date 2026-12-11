// First-run setup: what this PC has (graphics cards, memory, processor, Windows, free space), plain warnings
// about anything below what the game needs (they never stop anyone from playing), and the files the port needs
// from Microsoft and NVIDIA, fetched from their own servers when the player asks.
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const NO_WINDOW: u32 = 0x0800_0000;

/// The game's own executable: a folder is the game folder only when it has this file.
pub const GAME_EXE: &str = "game_scarlett_master.exe";

/// Whether `dir` is the game folder.
pub fn is_game_folder(dir: &Path) -> bool {
    !dir.as_os_str().is_empty() && dir.join(GAME_EXE).is_file()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

#[derive(Clone, Debug)]
pub struct Gpu {
    pub name: String,
    pub vendor: Vendor,
    pub vram_gb: f32,
}

/// How long warming the shaders and pipelines takes on this PC, in minutes, as a range rounded to 5.
/// Measured on a Ryzen 7 7700 (8 cores, 16 threads): about 23 minutes from nothing (shaders 10.5, pipelines
/// 12.5). Both are spread over every thread, so other CPUs scale by their cores, a second thread on a
/// core counted as a quarter of one; the upper end leaves room for slower cores.
pub fn warm_minutes(sys: &System) -> (u32, u32) {
    let cores = sys.cores.max(1) as f32;
    let threads = sys.threads.max(sys.cores).max(1) as f32;
    let power = cores + 0.25 * (threads - cores);
    let est = 23.0 * 10.0 / power;
    let five = |m: f32| ((m / 5.0).round() * 5.0).max(5.0) as u32;
    let (lo, hi) = (five(est), five(est * 1.35));
    (lo, hi.max(lo + 5))
}

/// What the PC has. Fields are 0 or empty where Windows did not say.
#[derive(Clone, Debug, Default)]
pub struct System {
    pub windows: String,
    pub build: u32,
    pub ram_gb: f32,
    pub cpu: String,
    pub cores: u32,
    pub threads: u32,
    pub gpus: Vec<Gpu>,
    /// free space on the drive the caches go to (%LOCALAPPDATA%)
    pub free_gb: f32,
}

impl System {
    /// The card the game will run on: the one with the most memory among the real ones.
    pub fn gpu(&self) -> Option<&Gpu> {
        self.gpus.iter().filter(|g| g.vendor != Vendor::Other).max_by(|a, b| a.vram_gb.total_cmp(&b.vram_gb)).or_else(|| self.gpus.first())
    }

    pub fn windows_10(&self) -> bool {
        self.build > 0 && self.build < 22000
    }

    /// One line for the setup page and the main screen.
    pub fn summary(&self) -> String {
        let gpu = self.gpu().map_or("graphics card not found".to_string(), |g| {
            if g.vram_gb > 0.0 { format!("{} ({:.0} GB)", short_gpu(&g.name), g.vram_gb) } else { short_gpu(&g.name) }
        });
        let win = if self.build == 0 { String::new() } else if self.windows_10() { " · Windows 10".into() } else { " · Windows 11".into() };
        format!("{gpu} · {:.0} GB RAM · {} threads{win}", self.ram_gb.round(), self.threads)
    }
}

pub fn short_gpu(name: &str) -> String {
    name.replace("NVIDIA ", "").replace("GeForce ", "").replace("AMD ", "").replace("(TM)", "").replace("(R)", "").trim().to_string()
}

fn vendor_of(name: &str) -> Vendor {
    let n = name.to_uppercase();
    if n.contains("NVIDIA") || n.contains("GEFORCE") || n.contains("RTX") || n.contains("QUADRO") {
        Vendor::Nvidia
    } else if n.contains("RADEON") || n.starts_with("AMD") {
        Vendor::Amd
    } else if n.contains("INTEL") || n.contains(" ARC") {
        Vendor::Intel
    } else {
        Vendor::Other
    }
}

/// Asks Windows once (about a second, in one hidden PowerShell): the cards come from the display drivers'
/// registry entries, which give their real memory (WMI stops at 4 GB).
pub fn detect() -> System {
    let ps = r#"
$ErrorActionPreference = 'SilentlyContinue'
$os = Get-CimInstance Win32_OperatingSystem
"win|$($os.Caption)|$($os.BuildNumber)"
"ram|$([math]::Round($os.TotalVisibleMemorySize / 1MB, 1))"
$c = Get-CimInstance Win32_Processor | Select-Object -First 1
"cpu|$($c.Name.Trim())|$($c.NumberOfCores)|$($c.NumberOfLogicalProcessors)"
Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}' | ForEach-Object {
  $p = Get-ItemProperty $_.PSPath
  if ($p.DriverDesc) {
    $m = $p.'HardwareInformation.qwMemorySize'
    if (-not $m) { $m = $p.'HardwareInformation.MemorySize'; if ($m -is [byte[]]) { $m = [BitConverter]::ToUInt32($m, 0) } }
    "gpu|$($p.DriverDesc)|$([math]::Round([double]$m / 1GB, 1))"
  }
}
$d = Get-PSDrive -Name $env:LOCALAPPDATA.Substring(0, 1)
"disk|$([math]::Round($d.Free / 1GB))"
"#;
    let text = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps])
        .creation_flags(NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let num = |s: Option<&str>| s.and_then(|v| v.trim().replace(',', ".").parse::<f32>().ok()).unwrap_or(0.0);
    let mut sys = System::default();
    for line in text.lines() {
        let f: Vec<&str> = line.trim().split('|').collect();
        match f.first().copied() {
            Some("win") => {
                sys.windows = f.get(1).unwrap_or(&"").replace("Microsoft ", "");
                sys.build = num(f.get(2).copied()) as u32;
            }
            Some("ram") => sys.ram_gb = num(f.get(1).copied()),
            Some("cpu") => {
                sys.cpu = f.get(1).unwrap_or(&"").to_string();
                sys.cores = num(f.get(2).copied()) as u32;
                sys.threads = num(f.get(3).copied()) as u32;
            }
            Some("gpu") => {
                let name = f.get(1).unwrap_or(&"").trim().to_string();
                if !name.is_empty() && !sys.gpus.iter().any(|g| g.name == name) {
                    sys.gpus.push(Gpu { vendor: vendor_of(&name), vram_gb: num(f.get(2).copied()), name });
                }
            }
            Some("disk") => sys.free_gb = num(f.get(1).copied()),
            _ => {}
        }
    }
    sys
}

/// Detection in the background; `None` until it is done.
pub type SharedSystem = Arc<Mutex<Option<System>>>;

pub fn detect_in_background(ctx: eframe::egui::Context) -> SharedSystem {
    let out: SharedSystem = Arc::default();
    let o = out.clone();
    std::thread::spawn(move || {
        let s = detect();
        *o.lock().unwrap() = Some(s);
        ctx.request_repaint();
    });
    out
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    /// worth knowing
    Note,
    /// it will run, but worse than it should
    Low,
    /// it will most likely not run
    Unsupported,
}

/// Plain sentences about anything below what the game needs. None of them stops the player.
pub fn warnings(sys: &System) -> Vec<(Level, String)> {
    let mut w = Vec::new();
    match sys.gpu() {
        None => w.push((Level::Unsupported, "No graphics card was found. The game needs a DirectX 12 card with mesh shaders.".into())),
        Some(g) => {
            let up = g.name.to_uppercase();
            match g.vendor {
                Vendor::Nvidia if !up.contains("RTX") => w.push((
                    Level::Unsupported,
                    format!("{} is not an RTX card. GTX and older cards are not supported yet: the game will most likely not start.", short_gpu(&g.name)),
                )),
                Vendor::Amd => {
                    // RDNA 2 and newer (RX 6000, 7000, 9000) have the mesh shaders the game needs
                    let series = up.split("RX").nth(1).and_then(|r| r.trim_start().chars().next()).and_then(|c| c.to_digit(10));
                    if !series.is_some_and(|s| s >= 6) {
                        w.push((Level::Unsupported, format!("{} is older than the Radeon RX 6000 series, which lacks features the game needs: it will most likely not start.", short_gpu(&g.name))));
                    } else {
                        w.push((Level::Note, "Radeon cards are tested on one card (RX 6750 XT): expect rough edges.".into()));
                    }
                }
                Vendor::Intel => w.push((Level::Unsupported, format!("{}: Intel graphics are not supported. The game will most likely not start.", short_gpu(&g.name)))),
                Vendor::Other => w.push((Level::Unsupported, format!("{} was not recognised as an NVIDIA or AMD card.", short_gpu(&g.name)))),
                _ => {}
            }
            if g.vram_gb > 0.0 && g.vram_gb < 5.5 {
                w.push((Level::Unsupported, format!("{:.0} GB of graphics memory is far below the 8 GB the game is tuned for: expect crashes and missing textures.", g.vram_gb)));
            } else if g.vram_gb > 0.0 && g.vram_gb < 7.5 {
                w.push((Level::Low, format!("{:.0} GB of graphics memory: 8 GB or more is recommended. Expect blurry or missing textures.", g.vram_gb)));
            }
        }
    }
    if sys.ram_gb > 0.0 && sys.ram_gb < 15.0 {
        w.push((Level::Unsupported, format!("{:.0} GB of RAM: the game uses 19 GB or more and will run out of memory. 32 GB is recommended.", sys.ram_gb.round())));
    } else if sys.ram_gb > 0.0 && sys.ram_gb < 23.0 {
        let amd = sys.gpu().is_some_and(|g| g.vendor == Vendor::Amd);
        let why = if amd { "the Radeon settings are made for 24 GB or more" } else { "ray tracing is left off below 20 GB" };
        w.push((Level::Low, format!("{:.0} GB of RAM: 32 GB is recommended ({why}). Close other programs while playing.", sys.ram_gb.round())));
    }
    if sys.threads > 0 && sys.threads < 12 {
        w.push((Level::Low, format!("{} processor threads: 12 or more is recommended. Expect a lower frame rate.", sys.threads)));
    }
    if sys.build > 0 && sys.build < 19045 {
        w.push((Level::Low, "This Windows is older than Windows 10 22H2: update Windows first if the game does not start.".into()));
    }
    if sys.free_gb > 0.0 && sys.free_gb < 30.0 {
        w.push((Level::Low, format!("Only {:.0} GB free on the system drive: the shader caches need up to about 25 GB.", sys.free_gb)));
    }
    w.sort_by(|a, b| b.0.cmp(&a.0));
    w
}

/// A file the port needs that is not in the release (it belongs to Microsoft or NVIDIA).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dep {
    /// Microsoft's Visual C++ runtime, which vivid.exe is built against
    VcRuntime,
    /// Microsoft's newer Direct3D 12 (Windows 10 stops at shader model 6.5)
    D3d12,
    /// NVIDIA's DLSS and frame generation files
    Dlss,
}

impl Dep {
    pub fn name(self) -> &'static str {
        match self {
            Dep::VcRuntime => "Microsoft Visual C++ runtime",
            Dep::D3d12 => "Microsoft Direct3D 12 update (Windows 10)",
            Dep::Dlss => "NVIDIA DLSS files",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Dep::VcRuntime => "from Microsoft, about 25 MB; Windows asks to allow the installer",
            Dep::D3d12 => "from Microsoft (nuget.org), about 22 MB",
            Dep::Dlss => "from NVIDIA's GitHub, about 70 MB; without them the game uses its own upscaling",
        }
    }

    /// Whether this PC needs it at all.
    pub fn applies(self, sys: &System) -> bool {
        match self {
            Dep::VcRuntime => true,
            Dep::D3d12 => sys.windows_10(),
            Dep::Dlss => sys.gpu().is_some_and(|g| g.vendor == Vendor::Nvidia),
        }
    }

    /// Whether it is already there.
    pub fn present(self, root: &Path) -> bool {
        match self {
            Dep::VcRuntime => {
                let sys32 = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32");
                sys32.join("vcruntime140_1.dll").is_file() && sys32.join("msvcp140.dll").is_file()
            }
            Dep::D3d12 => root.join(r"target\release\D3D12\D3D12Core.dll").is_file(),
            Dep::Dlss => crate::card::has_dlss_files(root),
        }
    }

    /// Fetches and installs it, from its owner's servers. Blocks; Err says what went wrong.
    fn fetch(self, root: &Path) -> Result<(), String> {
        let script = |name: &str| -> Result<(), String> {
            let st = Command::new("powershell.exe")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(root.join("scripts").join(name))
                .current_dir(root)
                .creation_flags(NO_WINDOW)
                .status()
                .map_err(|e| e.to_string())?;
            if st.success() { Ok(()) } else { Err(format!("{name} stopped with code {}", st.code().unwrap_or(-1))) }
        };
        match self {
            Dep::VcRuntime => {
                let exe = std::env::temp_dir().join("vc_redist.x64.exe");
                let got = Command::new("curl.exe")
                    .args(["-s", "-L", "-o"])
                    .arg(&exe)
                    .arg("https://aka.ms/vs/17/release/vc_redist.x64.exe")
                    .creation_flags(NO_WINDOW)
                    .status()
                    .is_ok_and(|s| s.success());
                if !got || std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0) < 1_000_000 {
                    return Err("the download from Microsoft failed".into());
                }
                // The installer asks Windows for permission itself; 3010 = installed, restart later; 1638 = a newer one is there.
                let ps = format!(
                    "$p = Start-Process -FilePath '{}' -ArgumentList '/install','/passive','/norestart' -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
                    exe.display().to_string().replace('\'', "''")
                );
                let st = Command::new("powershell.exe").args(["-NoProfile", "-Command", &ps]).creation_flags(NO_WINDOW).status().map_err(|e| e.to_string())?;
                let _ = std::fs::remove_file(&exe);
                match st.code() {
                    Some(0 | 3010 | 1638) => Ok(()),
                    Some(1223) | Some(1) => Err("the installer was not allowed to run".into()),
                    c => Err(format!("the installer stopped with code {}", c.unwrap_or(-1))),
                }
            }
            Dep::D3d12 => script("get-d3d12.ps1"),
            Dep::Dlss => script("get-nvidia-sdks.ps1"),
        }
    }
}

pub const ALL: [Dep; 3] = [Dep::VcRuntime, Dep::D3d12, Dep::Dlss];

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Waiting,
    Working,
    Done,
    Failed(String),
}

/// The fetching of the missing files, one after another.
#[derive(Default)]
pub struct Fetch {
    pub running: bool,
    pub states: Vec<(Dep, State)>,
}

pub type SharedFetch = Arc<Mutex<Fetch>>;

/// Fetches every file in `deps` in turn, in the background.
pub fn fetch_all(root: PathBuf, deps: Vec<Dep>, out: SharedFetch, ctx: eframe::egui::Context) {
    {
        let mut f = out.lock().unwrap();
        if f.running {
            return;
        }
        f.running = true;
        f.states = deps.iter().map(|d| (*d, State::Waiting)).collect();
    }
    std::thread::spawn(move || {
        for (i, d) in deps.iter().enumerate() {
            out.lock().unwrap().states[i].1 = State::Working;
            ctx.request_repaint();
            let r = d.fetch(&root);
            out.lock().unwrap().states[i].1 = match r {
                Ok(()) if d.present(&root) => State::Done,
                Ok(()) => State::Failed("it finished, but the files are not there".into()),
                Err(e) => State::Failed(e),
            };
            ctx.request_repaint();
        }
        out.lock().unwrap().running = false;
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn warm_time_scales_with_the_cpu() {
        let pc = |cores, threads| super::System { cores, threads, ..Default::default() };
        assert_eq!(super::warm_minutes(&pc(8, 16)), (25, 30)); // the measured Ryzen 7 7700
        assert_eq!(super::warm_minutes(&pc(6, 12)), (30, 40));
        assert_eq!(super::warm_minutes(&pc(16, 32)), (10, 15));
        assert_eq!(super::warm_minutes(&pc(4, 4)), (60, 80));
    }

    use super::*;

    fn pc(gpu: &str, vram: f32, ram: f32) -> System {
        System { build: 26100, ram_gb: ram, threads: 16, free_gb: 200.0, gpus: vec![Gpu { name: gpu.into(), vendor: vendor_of(gpu), vram_gb: vram }], ..Default::default() }
    }

    #[test]
    fn recommended_pcs_get_no_warnings() {
        assert!(warnings(&pc("NVIDIA GeForce RTX 4070", 12.0, 32.0)).is_empty());
        assert!(warnings(&pc("AMD Radeon RX 6750 XT", 12.0, 32.0)).iter().all(|w| w.0 == Level::Note));
    }

    #[test]
    fn weak_pcs_are_warned_but_not_stopped() {
        let w = warnings(&pc("NVIDIA GeForce GTX 1060 6GB", 6.0, 16.0));
        assert_eq!(w[0].0, Level::Unsupported);
        assert!(w.iter().any(|x| x.1.contains("RAM")));
        assert!(warnings(&pc("AMD Radeon RX 580", 8.0, 32.0)).iter().any(|x| x.0 == Level::Unsupported));
        assert!(warnings(&pc("Intel(R) UHD Graphics 770", 0.5, 32.0)).iter().any(|x| x.0 == Level::Unsupported));
    }

    #[test]
    fn the_real_card_is_picked_over_virtual_ones() {
        let mut s = pc("Parsec Virtual Display Adapter", 0.0, 32.0);
        s.gpus.push(Gpu { name: "AMD Radeon RX 6750 XT".into(), vendor: Vendor::Amd, vram_gb: 12.0 });
        assert_eq!(s.gpu().unwrap().vendor, Vendor::Amd);
    }

    #[test]
    fn only_the_game_exe_makes_a_game_folder() {
        assert!(!is_game_folder(Path::new("")));
        assert!(!is_game_folder(&std::env::temp_dir()));
    }
}

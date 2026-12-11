// Settings pages, laid out like the original launcher's: launcher pages on the left, the game's page
// (location, integrity, move, launch arguments, runtime) on the right.
use super::*;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const HOME: &str = r"E:\XCL\launcher";
/// No default: the game folder is picked with BROWSE (kept in launcher.cfg).
const DEFAULT_GAME: &str = "";

/// Seconds the game has been run through the launcher.
pub static PLAYTIME: AtomicU64 = AtomicU64::new(0);

/// Portable mode: the launcher sits in (or one folder below) an unzipped release, a folder with
/// `target\release\vivid.exe` and `scripts\play-nvidia.ps1`. Everything then lives there and in
/// %LOCALAPPDATA%\VIvid, and nothing of the LNX PC's own layout (E:\XCL) is used.
pub fn portable() -> Option<&'static Path> {
    static ROOT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        // Its own folder or up to 4 above it: a source build runs it from launcher\target\release.
        let found = dir.ancestors().take(5).find(|d| {
            d.join(r"target\release\vivid.exe").exists() && d.join(r"scripts\play-nvidia.ps1").exists()
        });
        found.map(Path::to_path_buf)
    })
    .as_deref()
}

fn home(file: &str) -> PathBuf {
    match portable() {
        Some(_) => {
            let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
            let dir = local.join("VIvid");
            let _ = std::fs::create_dir_all(&dir);
            let at = dir.join(file);
            // Settings kept by the launcher before it was named VIvid (%LOCALAPPDATA%\LNX-VI) are taken over once.
            let old = local.join("LNX-VI").join(file);
            if !at.exists() && old.exists() {
                let _ = std::fs::copy(&old, &at);
            }
            at
        }
        None => Path::new(HOME).join(file),
    }
}

#[derive(Clone, Default)]
pub struct Config {
    pub game_dir: String,
    pub launch_args: String,
    /// NAME=VALUE pairs for this PC only (paths: saves, shader cache), set in the scripts' environment; kept in
    /// launcher.cfg as `env = ...` and not shown in SETTINGS
    pub env: String,
    pub name: String,
    pub auto_update: bool,
    /// Show the PowerShell window with the run's log while the game runs (off: it runs hidden; the log file is written either way)
    pub show_console: bool,
    /// The first-run setup was finished (or skipped) on this PC
    pub setup_done: bool,
    /// SETTINGS > GAME: FPS limit, frame generation, upscaling, ray tracing, console mode
    pub game: crate::game_settings::GameSettings,
    /// The build ([`build_id`]) the setup was last finished for: a new one (an install or an update) opens
    /// the setup again when its shaders and pipelines need warming ([`warm_check`])
    pub build_seen: String,
    /// SAVES: back up the game's saves while playing and when it closes
    pub auto_backup: bool,
}

/// What the port says of its shaders and pipelines (`vivid warm-check`): `None` while it is asked,
/// else whether they need warming and why. They do only when this build translates shaders differently
/// from the last warm-up, or the card or its graphics driver changed, or nothing was warmed yet: an
/// update that leaves the translator alone needs none.
pub type WarmCheck = Arc<Mutex<Option<(bool, String)>>>;

/// Asks the port in the background (with the install's own paths, `env`).
pub fn warm_check(env: &str, out: WarmCheck, ctx: egui::Context) {
    *out.lock().unwrap() = None;
    let env = env.to_string();
    std::thread::spawn(move || {
        let answer = (|| {
            let root = portable()?;
            let mut cmd = Command::new(root.join(r"target\release\vivid.exe"));
            cmd.arg("warm-check").current_dir(root).creation_flags(0x0800_0000);
            for w in env.split_whitespace() {
                if let Some((k, v)) = w.split_once('=') {
                    cmd.env(k, v);
                }
            }
            let o = cmd.output().ok()?;
            let text = String::from_utf8_lossy(&o.stdout);
            let line = text.lines().rev().find(|l| l.starts_with("needed") || l.starts_with("not needed"))?.trim().to_string();
            Some(match line.strip_prefix("needed: ") {
                Some(why) => (true, why.to_string()),
                None => (false, String::new()),
            })
        })();
        // a port that cannot say (an older build): offered, as before
        *out.lock().unwrap() = Some(answer.unwrap_or((true, "this build of the port cannot tell".into())));
        ctx.request_repaint();
    });
}

/// What identifies this install's game build: the release, and the port's size and time (a rebuilt
/// or updated port translates shaders differently and wants a new warm-up).
pub fn build_id() -> String {
    let Some(root) = portable() else { return crate::update::RELEASE.to_string() };
    let m = std::fs::metadata(root.join(r"target\release\vivid.exe")).ok();
    let len = m.as_ref().map_or(0, std::fs::Metadata::len);
    let secs = m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    format!("{}-{len}-{secs}", crate::update::RELEASE)
}

impl Config {
    pub fn load() -> Config {
        let mut c = Config { game_dir: DEFAULT_GAME.into(), launch_args: String::new(), env: String::new(), name: "Player".into(), auto_update: portable().is_none(), show_console: false, setup_done: false, game: Default::default(), build_seen: String::new(), auto_backup: true };
        if let Ok(t) = std::fs::read_to_string(home("launcher.cfg")) {
            for line in t.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "game_dir" => c.game_dir = v.trim().into(),
                        "launch_args" => c.launch_args = v.trim().into(),
                        "env" => c.env = v.trim().into(),
                        "name" => c.name = v.trim().into(),
                        "auto_update" => c.auto_update = v.trim() != "0",
                        "show_console" => c.show_console = v.trim() == "1",
                        "setup_done" => c.setup_done = v.trim() == "1",
                        "fps_limit" => c.game.fps = v.trim().into(),
                        "frame_gen" => c.game.frame_gen = v.trim().into(),
                        "upscaling" => c.game.upscaling = v.trim().into(),
                        "ray_tracing" => c.game.ray_tracing = v.trim().into(),
                        "console" => c.game.console = v.trim().into(),
                        "build_seen" => c.build_seen = v.trim().into(),
                        "auto_backup" => c.auto_backup = v.trim() != "0",
                        _ => {}
                    }
                }
            }
        }
        if let Ok(t) = std::fs::read_to_string(home("playtime.txt")) {
            PLAYTIME.store(t.trim().parse().unwrap_or(0), Ordering::Relaxed);
        }
        c
    }

    pub fn save(&self) {
        let t = format!(
            "game_dir = {}\nlaunch_args = {}\nenv = {}\nname = {}\nauto_update = {}\nshow_console = {}\nsetup_done = {}\nfps_limit = {}\nframe_gen = {}\nupscaling = {}\nray_tracing = {}\nconsole = {}\nbuild_seen = {}\nauto_backup = {}\n",
            self.game_dir, self.launch_args, self.env, self.name, u8::from(self.auto_update), u8::from(self.show_console), u8::from(self.setup_done), self.game.fps, self.game.frame_gen, self.game.upscaling, self.game.ray_tracing, self.game.console, self.build_seen, u8::from(self.auto_backup)
        );
        let _ = std::fs::write(home("launcher.cfg"), t);
    }
}

/// Counts the time a launched script runs, and keeps the total.
/// How the last run started from the launcher ended: its exit code, and whether one has ended since PLAY.
pub static LAST_EXIT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
pub static RUN_ENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The run is a warm-up (-WarmAll), and how far it is, in percent (above 100: not known yet).
/// A warm-up ended well since the last look (the app asks [`warm_check`] again).
pub static WARM_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static WARMING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static WARM_PCT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// How far a warm-up is, from the last progress line in the tail of its log: the shaders translated
/// (file N of M, by bytes), every pipeline made (N of M), then the pipeline library (N of M in the
/// library), weighted roughly as long as each takes. `None` before the first such line.
pub fn warm_progress(tail: &str) -> Option<u32> {
    // (phase start %, phase share %)
    for line in tail.lines().rev() {
        let line = line.trim_end();
        let pct = |n: f64, m: f64| if m > 0.0 { (n / m).clamp(0.0, 1.0) } else { 0.0 };
        let nums = |s: &str| -> Vec<f64> { s.split(|c: char| !c.is_ascii_digit()).filter(|w| !w.is_empty()).filter_map(|w| w.parse().ok()).collect() };
        if let Some(at) = line.find(" in the library, ") {
            let n = nums(&line[..at]);
            if n.len() >= 2 {
                return Some((85.0 + 15.0 * pct(n[n.len() - 2], n[n.len() - 1])) as u32);
            }
        }
        if let Some(at) = line.find("% of bytes)") {
            // "... file 27 of 34 (79 %, 84 % of bytes), 66 s"
            let n = nums(&line[..at]);
            if let Some(b) = n.last() {
                return Some((35.0 * (b / 100.0).clamp(0.0, 1.0)) as u32);
            }
        }
        // "1500 of 72061, 210 s" (every known pipeline made)
        if let Some(body) = line.rsplit(": ").next().or(Some(line)) {
            let w: Vec<&str> = body.split_whitespace().collect();
            if w.len() == 5 && w[1] == "of" && w[2].ends_with(',') && w[4] == "s" {
                if let (Ok(a), Ok(b)) = (w[0].parse::<f64>(), w[2].trim_end_matches(',').parse::<f64>()) {
                    return Some((35.0 + 50.0 * pct(a, b)) as u32);
                }
            }
        }
    }
    None
}

/// While a warm-up runs: reads the end of its log each second into [`WARM_PCT`].
fn watch_warm(since: std::time::SystemTime) {
    std::thread::spawn(move || {
        let logs = if portable().is_some() { crate::card::victory_home().join("logs") } else { PathBuf::from(r"E:\XCL\logs") };
        while RUNNING.load(Ordering::Relaxed) && WARMING.load(Ordering::Relaxed) {
            let newest = std::fs::read_dir(&logs).ok().and_then(|d| {
                d.flatten()
                    .filter(|e| e.file_name().to_string_lossy().ends_with(".log"))
                    .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
                    .filter(|(t, _)| *t >= since)
                    .max_by_key(|(t, _)| *t)
            });
            if let Some(mut f) = newest.and_then(|(_, path)| std::fs::File::open(path).ok()) {
                let len = f.metadata().map_or(0, |m| m.len());
                let _ = f.seek(SeekFrom::Start(len.saturating_sub(64 * 1024)));
                let mut buf = Vec::new();
                let _ = f.read_to_end(&mut buf);
                if let Some(p) = warm_progress(&String::from_utf8_lossy(&buf)) {
                    // never backwards (a phase's first line can read lower than the last one of the phase before)
                    let old = WARM_PCT.load(Ordering::Relaxed);
                    let p = if old <= 100 { p.max(old) } else { p };
                    WARM_PCT.store(p.min(100), Ordering::Relaxed);
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

/// Like [`track`], for a warm-up: the button shows its progress, and a warm-up that ended well marks
/// the port asked again whether anything is left to warm.
pub fn track_warm(child: std::process::Child) {
    WARM_PCT.store(u32::MAX, Ordering::Relaxed);
    WARMING.store(true, Ordering::Relaxed);
    let since = std::time::SystemTime::now() - std::time::Duration::from_secs(5);
    track(child);
    watch_warm(since);
}

pub fn track(mut child: std::process::Child) {
    RUN_ENDED.store(false, Ordering::Relaxed);
    RUNNING.store(true, Ordering::Relaxed);
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        LAST_EXIT.store(i64::from(code), Ordering::Relaxed);
        if WARMING.swap(false, Ordering::Relaxed) && code == 0 {
            WARM_DONE.store(true, Ordering::Relaxed);
        }
        RUNNING.store(false, Ordering::Relaxed);
        RUN_ENDED.store(true, Ordering::Relaxed);
        let total = PLAYTIME.fetch_add(t0.elapsed().as_secs(), Ordering::Relaxed) + t0.elapsed().as_secs();
        let _ = std::fs::write(home("playtime.txt"), total.to_string());
    });
}

#[derive(Default)]
pub struct Job {
    pub running: bool,
    pub done: u64,
    pub total: u64,
    pub message: String,
    pub new_dir: Option<String>,
}

pub type SharedJob = Arc<Mutex<Job>>;

fn say(job: &SharedJob, ctx: &egui::Context, msg: impl Into<String>) {
    job.lock().unwrap().message = msg.into();
    ctx.request_repaint();
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&p, out),
            Ok(_) => out.push(p),
            Err(_) => {}
        }
    }
}

/// A quick signature: the first and last 64 KB of the file.
fn signature(path: &Path, size: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let Ok(mut f) = std::fs::File::open(path) else { return 0 };
    let mut buf = vec![0u8; 65536];
    let mut eat = |f: &mut std::fs::File, h: &mut u64| {
        if let Ok(n) = f.read(&mut buf) {
            for b in &buf[..n] {
                *h ^= u64::from(*b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    };
    eat(&mut f, &mut h);
    if size > 131_072 && f.seek(SeekFrom::Start(size - 65536)).is_ok() {
        eat(&mut f, &mut h);
    }
    h
}

/// The game files as they are on the LNX reference PC: `path<TAB>size<TAB>sha256`, one per line.
/// Made with `launcher --make-reference`; a folder that differs in any way (other version, a fake,
/// a changed or extra file) does not pass VERIFY.
#[cfg(not(feature = "public"))]
const REFERENCE: &str = include_str!("../reference.txt");
/// Public builds carry no reference (it stays on the LNX PC): VERIFY says it is not available.
#[cfg(feature = "public")]
const REFERENCE: &str = "";
const WHOLE_BELOW: u64 = 256 << 20;

/// SHA-256 of the whole file under 256 MB; above that, of its size and 16 slices of 1 MB spread
/// evenly through it (the big packs are 8-72 GB: reading them whole would take many minutes).
fn strong_hash(path: &Path, size: u64) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let mut buf = vec![0u8; 1 << 20];
    if size < WHOLE_BELOW {
        loop {
            match f.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => h.update(&buf[..n]),
            }
        }
    } else {
        h.update(size.to_le_bytes());
        for i in 0..16u64 {
            let at = (size - buf.len() as u64) * i / 15;
            if f.seek(SeekFrom::Start(at)).is_ok() && f.read_exact(&mut buf).is_ok() {
                h.update(&buf);
            }
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn files_of(dir: &Path) -> Vec<(String, PathBuf, u64)> {
    let mut files = Vec::new();
    walk(dir, &mut files);
    let mut out: Vec<_> = files
        .into_iter()
        .filter_map(|p| {
            let size = std::fs::metadata(&p).ok()?.len();
            Some((p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace('\\', "/"), p, size))
        })
        .collect();
    out.sort();
    out
}

pub fn make_reference(dir: &Path) {
    let mut t = String::new();
    for (rel, p, size) in files_of(dir) {
        t.push_str(&format!("{rel}\t{size}\t{}\n", strong_hash(&p, size)));
    }
    let _ = std::fs::write(home("reference.txt"), t);
}

type Entry = (String, u64, u64, u64);

fn scan(dir: &Path, job: &SharedJob, ctx: &egui::Context) -> Vec<Entry> {
    say(job, ctx, "Counting files…");
    let mut files = Vec::new();
    walk(dir, &mut files);
    {
        let mut j = job.lock().unwrap();
        j.total = files.len() as u64;
        j.done = 0;
    }
    let mut out = Vec::with_capacity(files.len());
    for (i, p) in files.iter().enumerate() {
        let Ok(md) = std::fs::metadata(p) else { continue };
        let mtime = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let rel = p.strip_prefix(dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
        out.push((rel, md.len(), mtime, signature(p, md.len())));
        if i % 64 == 0 {
            job.lock().unwrap().done = i as u64;
            ctx.request_repaint();
        }
    }
    out
}

fn write_snapshot(dir: &Path, entries: &[Entry]) {
    let mut t = format!("dir\t{}\n", dir.display());
    for (p, s, m, h) in entries {
        t.push_str(&format!("{p}\t{s}\t{m}\t{h:x}\n"));
    }
    let _ = std::fs::write(home("snapshot.txt"), t);
}

/// Compares the game folder with the LNX reference: every file must be there with the same size and
/// hash, and nothing may be added.
pub fn verify_job(dir: PathBuf, job: SharedJob, ctx: egui::Context) {
    std::thread::spawn(move || {
        job.lock().unwrap().running = true;
        if REFERENCE.is_empty() {
            say(&job, &ctx, "Not available in this build. The game exe is found if the folder holds game_scarlett_master.exe.");
            job.lock().unwrap().running = false;
            return;
        }
        if !dir.is_dir() {
            say(&job, &ctx, "The game folder was not found. Set it with BROWSE.");
            job.lock().unwrap().running = false;
            return;
        }
        let mut want: HashMap<&str, (u64, &str)> = HashMap::new();
        for line in REFERENCE.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() == 3 {
                want.insert(f[0], (f[1].parse().unwrap_or(0), f[2]));
            }
        }
        say(&job, &ctx, "Checking every file against the reference copy…");
        let now = files_of(&dir);
        {
            let mut j = job.lock().unwrap();
            j.total = now.len() as u64;
            j.done = 0;
        }
        let mut log = String::new();
        let (mut bad, mut extra) = (0, 0);
        for (i, (rel, p, size)) in now.iter().enumerate() {
            match want.remove(rel.as_str()) {
                None => {
                    extra += 1;
                    log.push_str(&format!("NOT IN REFERENCE {rel}\n"));
                }
                Some((ws, wh)) => {
                    if ws != *size || strong_hash(p, *size) != wh {
                        bad += 1;
                        log.push_str(&format!("DIFFERENT        {rel} (size {size}, reference {ws})\n"));
                    }
                }
            }
            job.lock().unwrap().done = i as u64 + 1;
            ctx.request_repaint();
        }
        for rel in want.keys() {
            log.push_str(&format!("MISSING          {rel}\n"));
        }
        let missing = want.len();
        let msg = if bad + extra + missing == 0 {
            format!("All {} files match the reference copy. This copy is supported.", now.len())
        } else {
            let _ = std::fs::write(home("integrity.log"), &log);
            format!("Not supported: {bad} different, {missing} missing, {extra} not in the reference. Details in integrity.log.")
        };
        say(&job, &ctx, msg);
        job.lock().unwrap().running = false;
        ctx.request_repaint();
    });
}

fn copy_tree(src: &Path, dst: &Path, job: &SharedJob, ctx: &egui::Context) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let t = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&e.path(), &t, job, ctx)?;
        } else {
            let n = std::fs::copy(e.path(), &t)?;
            job.lock().unwrap().done += n;
            ctx.request_repaint();
        }
    }
    Ok(())
}

/// Rewrites the old game path in the launch scripts (originals kept in script_backups).
fn patch_scripts(old: &str, new: &str) -> usize {
    let backups = home("script_backups");
    let _ = std::fs::create_dir_all(&backups);
    let mut n = 0;
    if portable().is_some() {
        return 0;
    }
    let Ok(rd) = std::fs::read_dir(XCL) else { return 0 };
    for e in rd.flatten() {
        let p = e.path();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext != "ps1" && ext != "bat" {
            continue;
        }
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let Ok(text) = String::from_utf8(bytes.clone()) else { continue };
        if !text.contains(old) {
            continue;
        }
        let _ = std::fs::write(backups.join(p.file_name().unwrap()), &bytes);
        if std::fs::write(&p, text.replace(old, new)).is_ok() {
            n += 1;
        }
    }
    n
}

/// Moves the game folder: a rename on the same drive, else a copy that is checked before the original goes.
pub fn move_job(src: PathBuf, dest_parent: PathBuf, job: SharedJob, ctx: egui::Context) {
    std::thread::spawn(move || {
        job.lock().unwrap().running = true;
        let Some(name) = src.file_name() else {
            say(&job, &ctx, "Nothing to move.");
            job.lock().unwrap().running = false;
            return;
        };
        let target = dest_parent.join(name);
        if target.exists() {
            say(&job, &ctx, "That folder already exists at the destination.");
            job.lock().unwrap().running = false;
            return;
        }
        say(&job, &ctx, "Moving…");
        let mut ok = std::fs::rename(&src, &target).is_ok();
        if !ok {
            let mut files = Vec::new();
            walk(&src, &mut files);
            let total: u64 = files.iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum();
            {
                let mut j = job.lock().unwrap();
                j.total = total;
                j.done = 0;
            }
            say(&job, &ctx, "Copying to the new drive…");
            match copy_tree(&src, &target, &job, &ctx) {
                Ok(()) if job.lock().unwrap().done == total => {
                    ok = std::fs::remove_dir_all(&src).is_ok();
                    if !ok {
                        say(&job, &ctx, "Copied, but the old folder could not be removed. Delete it by hand.");
                        ok = true;
                    }
                }
                Ok(()) => say(&job, &ctx, "The copy came out a different size; the original was kept."),
                Err(e) => say(&job, &ctx, format!("Copy failed: {e}. The original was kept.")),
            }
        }
        if ok {
            let n = patch_scripts(&src.to_string_lossy(), &target.to_string_lossy());
            let mut j = job.lock().unwrap();
            j.new_dir = Some(target.to_string_lossy().into_owned());
            j.message = format!("Moved. {n} launch scripts now point at the new place (originals in script_backups).");
        }
        job.lock().unwrap().running = false;
        ctx.request_repaint();
    });
}

/// An outlined capsule button, right edge at `right`. Returns its left edge and whether it was clicked.
pub fn ghost(ui: &mut egui::Ui, right: f32, cy: f32, text: &str, enabled: bool) -> (f32, bool) {
    let col = if enabled { Color32::WHITE } else { Color32::from_rgb(105, 105, 110) };
    let g = ui.painter().layout_no_wrap(tracked(text), bold(9.5), col);
    let w = g.size().x + 40.0;
    let rect = egui::Rect::from_min_max(egui::pos2(right - w, cy - 15.0), egui::pos2(right, cy + 15.0));
    let resp = ui.interact(rect, egui::Id::new((text, cy as i32)), egui::Sense::click());
    let hot = resp.hovered() && enabled;
    let p = ui.painter();
    if hot {
        p.rect_filled(rect, CornerRadius::same(15), Color32::from_white_alpha(28));
    }
    p.rect_stroke(rect, CornerRadius::same(15), Stroke::new(1.4, col), egui::StrokeKind::Inside);
    p.text(rect.center(), egui::Align2::CENTER_CENTER, tracked(text), bold(9.5), col);
    (rect.min.x, resp.clicked() && enabled)
}

/// A checkbox like the original's: an orange square with a tick. Returns true when clicked.
pub fn tick(ui: &mut egui::Ui, right: f32, cy: f32, on: bool, enabled: bool) -> bool {
    let rect = egui::Rect::from_center_size(egui::pos2(right - 8.0, cy), Vec2::splat(16.0));
    let resp = ui.interact(rect.expand(6.0), egui::Id::new(("tick", cy as i32)), egui::Sense::click());
    let p = ui.painter();
    if on {
        p.rect_filled(rect, CornerRadius::same(2), ORANGE);
        let k = Stroke::new(2.0, Color32::BLACK);
        let c = rect.center();
        p.line_segment([c + Vec2::new(-4.0, 0.0), c + Vec2::new(-1.0, 3.5)], k);
        p.line_segment([c + Vec2::new(-1.0, 3.5), c + Vec2::new(4.5, -3.5)], k);
    } else {
        p.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.4, Color32::from_rgb(190, 190, 195)), egui::StrokeKind::Inside);
    }
    resp.clicked() && enabled
}

/// The port folder auto update keeps current (a clone of LNX-victory).
pub const PORT_DIR: &str = r"E:\XCL\wt-one";

/// Auto update: fetches LNX-victory main; when it is ahead, pulls it (fast-forward only, never over
/// local changes) and rebuilds the port. Skips the build while the game runs (its exe is in use).
pub fn update_job(out: Arc<Mutex<String>>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let set = |m: String| {
            *out.lock().unwrap() = m;
            ctx.request_repaint();
        };
        let run = |prog: &str, args: &[&str]| Command::new(prog).args(args).current_dir(PORT_DIR).creation_flags(0x0800_0000).output();
        let text = |o: &std::process::Output| String::from_utf8_lossy(&o.stdout).trim().to_string();
        if portable().is_some() {
            return set("Looks for a newer version at every start; UPDATE below installs it".into());
        }
        set("Checking VIvid for updates…".into());
        let branch = run("git", &["branch", "--show-current"]).map(|o| text(&o)).unwrap_or_default();
        if branch.is_empty() {
            return set("The port folder is not on a branch: no update".into());
        }
        if !matches!(run("git", &["fetch", "--quiet", "lnx", &branch]), Ok(o) if o.status.success()) {
            return set("Could not reach VIvid on GitHub (offline?)".into());
        }
        let n: u32 = run("git", &["rev-list", "--count", "HEAD..FETCH_HEAD"]).map(|o| text(&o).parse().unwrap_or(0)).unwrap_or(0);
        if n == 0 {
            return set(format!("Up to date with VIvid {branch}"));
        }
        let dirty = run("git", &["status", "--porcelain", "--untracked-files=no"]).map(|o| !text(&o).is_empty()).unwrap_or(true);
        if dirty {
            return set(format!("{n} new commits on VIvid {branch}. Not pulled: the port folder has local changes"));
        }
        set(format!("Pulling {n} new commits from VIvid…"));
        if !matches!(run("git", &["merge", "--ff-only", "FETCH_HEAD"]), Ok(o) if o.status.success()) {
            return set("Pull failed (history moved?). Nothing was changed".into());
        }
        let running = Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq vivid.exe", "/NH"])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("vivid.exe"))
            .unwrap_or(false);
        if running {
            return set(format!("Pulled {n} commits. The rebuild waits: the game is running. Restart the launcher after playing"));
        }
        set(format!("Pulled {n} commits. Rebuilding the port (a few minutes)…"));
        match run("cargo", &["build", "--release"]) {
            Ok(o) if o.status.success() => set(format!("Updated: {n} new commits pulled and the port rebuilt")),
            _ => set("Pulled, but the rebuild failed. Run cargo build --release in the port folder to see why".into()),
        }
    });
}

pub fn short(path: &str, n: usize) -> String {
    if path.chars().count() <= n {
        path.to_string()
    } else {
        let tail: String = path.chars().rev().take(n - 1).collect::<Vec<_>>().into_iter().rev().collect();
        format!("…{tail}")
    }
}

/// A row of one-click choices, right-aligned at `right` and centred on `cy`. Gives the one clicked.
pub fn chips(ui: &mut egui::Ui, id: &str, right: f32, cy: f32, labels: &[&str], on: usize, enabled: bool) -> Option<usize> {
    let font = FontId::proportional(11.0);
    let widths: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), Color32::WHITE).size().x + 22.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 6.0 * (labels.len() as f32 - 1.0);
    let mut x = right - total;
    let mut hit = None;
    for (i, (l, w)) in labels.iter().zip(&widths).enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(x, cy - 13.0), Vec2::new(*w, 26.0));
        let resp = ui.interact(r, egui::Id::new((id, i)), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
        let sel = i == on;
        let (fill, ink, edge) = if !enabled {
            (Color32::from_rgb(26, 26, 30), Color32::from_rgb(95, 95, 102), Color32::from_rgb(52, 52, 58))
        } else if sel {
            (Color32::from_rgb(255, 92, 170), Color32::WHITE, Color32::from_rgb(255, 92, 170))
        } else if resp.hovered() {
            (Color32::from_rgb(52, 50, 60), Color32::WHITE, Color32::from_rgb(130, 126, 140))
        } else {
            (Color32::from_rgba_unmultiplied(18, 16, 24, 225), Color32::from_rgb(215, 212, 222), Color32::from_rgb(88, 86, 98))
        };
        ui.painter().rect_filled(r, CornerRadius::same(13), fill);
        ui.painter().rect_stroke(r, CornerRadius::same(13), Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *l, font.clone(), ink);
        if enabled && resp.clicked() {
            hit = Some(i);
        }
        x += w + 6.0;
    }
    hit
}

impl App {
    /// One row: title and description on the left; the caller draws the control on the right.
    pub(crate) fn row(&self, ui: &egui::Ui, x0: f32, x1: f32, y: f32, title: &str, desc: &str) {
        let p = ui.painter();
        p.text(egui::pos2(x0, y + 14.0), egui::Align2::LEFT_CENTER, title, FontId::proportional(12.5), Color32::WHITE);
        p.text(egui::pos2(x0, y + 30.0), egui::Align2::LEFT_CENTER, desc, FontId::proportional(10.0), Color32::from_rgb(150, 150, 158));
        p.line_segment([egui::pos2(x0, y + 43.0), egui::pos2(x1, y + 43.0)], Stroke::new(1.0, Color32::from_rgb(52, 52, 56)));
    }

    /// SETTINGS: GAME (what the game runs with) and LAUNCHER (the folder, files, updates, setup).
    pub fn settings_content(&mut self, ui: &mut egui::Ui, full: egui::Rect, side: f32) {
        let (x0, x1) = (full.min.x + side + 56.0, full.max.x - 56.0);
        let ctx = ui.ctx().clone();
        let running = self.job.lock().unwrap().running;
        // a finished move gives the new folder
        let moved = self.job.lock().unwrap().new_dir.take();
        if let Some(d) = moved {
            self.cfg.game_dir = d;
            self.cfg.save();
            self.load_art(&ctx);
        }

        // the two pages, as small tabs
        let mut tx = x0;
        for (i, label) in ["GAME", "LAUNCHER"].into_iter().enumerate() {
            let on = self.settings_page == i;
            let g = ui.painter().layout_no_wrap(tracked(label), bold(11.5), Color32::WHITE);
            let r = egui::Rect::from_min_size(egui::pos2(tx, 82.0), g.size() + Vec2::new(0.0, 8.0));
            if ui.interact(r.expand(6.0), egui::Id::new(("settings-page", i)), egui::Sense::click()).clicked() {
                self.settings_page = i;
            }
            ui.painter().galley(egui::pos2(tx, 82.0), g, if on { Color32::WHITE } else { Color32::from_rgb(150, 146, 160) });
            if on {
                ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(tx, r.max.y + 1.0), Vec2::new(r.width(), 2.0)), 1.0, Color32::from_rgb(255, 92, 170));
            }
            tx = r.max.x + 26.0;
        }
        let step = 44.0;
        let mut y = 112.0;

        if self.settings_page == 0 {
            let card = self.card();
            // the settings picked for the card
            let name = self.profiles[self.chosen].name.clone();
            self.row(ui, x0, x1, y, "Settings for this card", &short(&name, 64));
            if ghost(ui, x1, y + 22.0, "CHANGE", self.profiles.len() > 1).1 {
                self.chosen = (self.chosen + 1) % self.profiles.len();
            }
            y += step;
            let mut changed = false;
            let mut pick = |ui: &mut egui::Ui, me: &Self, y: f32, title: &str, desc: &str, id: &str, list: &[crate::game_settings::Choice], value: &str, enabled: bool| -> Option<String> {
                me.row(ui, x0, x1, y, title, desc);
                let labels: Vec<&str> = list.iter().map(|c| c.label).collect();
                chips(ui, id, x1, y + 22.0, &labels, crate::game_settings::index(list, value), enabled).map(|i| list[i].key.to_string())
            };
            use crate::game_settings as gs;
            if let Some(v) = pick(ui, self, y, "FPS limit", "30 holds every frame the same time: smoothest", "fps", &gs::FPS, &self.cfg.game.fps.clone(), true) {
                self.cfg.game.fps = v;
                changed = true;
            }
            y += step;
            let fg_desc = if card.frame_gen { "Doubles the frames shown (NVIDIA RTX 40 and 50)" } else { "Needs an NVIDIA RTX 40 or 50 card" };
            if let Some(v) = pick(ui, self, y, "Frame generation", fg_desc, "fg", &gs::TRI, &self.cfg.game.frame_gen.clone(), card.frame_gen) {
                self.cfg.game.frame_gen = v;
                changed = true;
            }
            y += step;
            let up_desc = if card.nvidia { "NVIDIA DLSS: Quality is sharpest" } else { "NVIDIA only: Radeon uses the game's own" };
            if let Some(v) = pick(ui, self, y, "Upscaling", up_desc, "up", &gs::UPSCALING, &self.cfg.game.upscaling.clone(), card.nvidia) {
                self.cfg.game.upscaling = v;
                changed = true;
            }
            y += step;
            let rt_desc = if card.nvidia { "Lighting and shadows; slower, 20 GB RAM+" } else { "NVIDIA only for now" };
            if let Some(v) = pick(ui, self, y, "Ray tracing", rt_desc, "rt", &gs::TRI, &self.cfg.game.ray_tracing.clone(), card.nvidia) {
                self.cfg.game.ray_tracing = v;
                changed = true;
            }
            y += step;
            if let Some(v) = pick(ui, self, y, "Console mode", "Series X is sharper but heavier", "console", &gs::CONSOLE, &self.cfg.game.console.clone(), true) {
                self.cfg.game.console = v;
                changed = true;
            }
            y += step;
            if changed {
                self.cfg.save();
            }
            // launch arguments
            self.row(ui, x0, x1, y, "Launch arguments", "For testing: -WarmAll, VICTORY_...=1. These win");
            let r = egui::Rect::from_min_max(egui::pos2(x1 - 260.0, y + 6.0), egui::pos2(x1, y + 38.0));
            let edited = ui
                .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                    ui.add_sized(r.size(), egui::TextEdit::singleline(&mut self.cfg.launch_args).hint_text("e.g. -WarmAll").vertical_align(egui::Align::Center)).changed()
                })
                .inner;
            if edited {
                self.cfg.save();
            }
            ui.painter().text(
                egui::pos2(x0, full.max.y - 50.0),
                egui::Align2::LEFT_CENTER,
                "Changes apply the next time you press PLAY.",
                FontId::proportional(10.0),
                Color32::from_rgb(130, 128, 138),
            );
            return;
        }

        let dir = self.cfg.game_dir.clone();
        let have_game = crate::setup::is_game_folder(Path::new(&dir));
        // the game folder
        self.row(ui, x0, x1, y, "Game folder", &if dir.is_empty() { "Not picked yet".to_string() } else { short(&dir, 70) });
        let (left, browse) = ghost(ui, x1, y + 22.0, "BROWSE", !running);
        if ghost(ui, left - 10.0, y + 22.0, "OPEN", have_game).1 {
            let _ = Command::new("explorer.exe").arg(&dir).spawn();
        }
        if browse {
            self.pick_game_folder(&ctx);
        }
        y += step;

        // verify
        self.row(ui, x0, x1, y, "Verify game files", "Check every file against the reference copy (exact same version, nothing changed)");
        if ghost(ui, x1, y + 22.0, "VERIFY", !running && have_game).1 {
            verify_job(PathBuf::from(&dir), self.job.clone(), ctx.clone());
        }
        y += step;

        // move
        if let Some(dest) = self.confirm_move.clone() {
            self.row(ui, x0, x1, y, "Move game files", &format!("Move to {} ? The originals are kept.", short(&dest.to_string_lossy(), 46)));
            let (left, yes) = ghost(ui, x1, y + 22.0, "CONFIRM", !running);
            let (_, no) = ghost(ui, left - 10.0, y + 22.0, "CANCEL", true);
            if yes {
                self.confirm_move = None;
                move_job(PathBuf::from(&dir), dest, self.job.clone(), ctx.clone());
            } else if no {
                self.confirm_move = None;
            }
        } else {
            self.row(ui, x0, x1, y, "Move game files", "Copy the game to another folder or drive and use it from there");
            if ghost(ui, x1, y + 22.0, "MOVE", !running && have_game).1 {
                let start = Path::new(&dir).parent().map(Path::to_path_buf).unwrap_or_default();
                if let Some(d) = rfd::FileDialog::new().set_directory(start).pick_folder() {
                    self.confirm_move = Some(d);
                }
            }
        }
        y += step;

        // the debug console
        self.row(ui, x0, x1, y, "Show the log window", "A window with the live log while playing (the log file is written either way)");
        if tick(ui, x1, y + 22.0, self.cfg.show_console, true) {
            self.cfg.show_console = !self.cfg.show_console;
            self.cfg.save();
        }
        y += step;

        // logs and the shader cache
        self.row(ui, x0, x1, y, "Logs and shader cache", "Open the run logs, or build every shader ahead (about 20 minutes)");
        let (left, warm) = ghost(ui, x1, y + 22.0, "WARM CACHE", true);
        if ghost(ui, left - 10.0, y + 22.0, "OPEN LOGS", true).1 {
            let logs = if portable().is_some() { crate::card::victory_home().join("logs") } else { PathBuf::from(r"E:\XCL\logs") };
            let _ = std::fs::create_dir_all(&logs);
            let _ = Command::new("explorer.exe").arg(logs).spawn();
        }
        if warm {
            let p = self.profiles[self.chosen].clone();
            if p.warm.is_empty() {
                self.status = "These settings have no warm-up".into();
            } else {
                self.run_script(&p.warm, &p.warm_args);
            }
        }
        y += step;

        // updates
        if let Some(root) = portable().map(Path::to_path_buf) {
            let st = self.port_update.lock().unwrap().clone();
            let line = if st.line.is_empty() { format!("This is {}. CHECK looks for a newer one", crate::update::RELEASE) } else { st.line.clone() };
            self.row(ui, x0, x1, y, "Update VIvid", &line);
            let label = if st.newer.is_some() { "UPDATE" } else { "CHECK" };
            if ghost(ui, x1, y + 22.0, label, !st.busy && !running).1 {
                if st.newer.is_some() {
                    crate::update::start(root, self.port_update.clone(), ctx.clone());
                } else {
                    crate::update::check(root, self.port_update.clone(), ctx.clone());
                }
            }
        } else {
            let upd = self.update.lock().unwrap().clone();
            let desc = if upd.is_empty() { "Pull the latest VIvid and rebuild the port at every start".to_string() } else { upd };
            self.row(ui, x0, x1, y, "Update automatically", &desc);
            if tick(ui, x1, y + 22.0, self.cfg.auto_update, true) {
                self.cfg.auto_update = !self.cfg.auto_update;
                self.cfg.save();
                if self.cfg.auto_update {
                    update_job(self.update.clone(), ctx.clone());
                }
            }
        }
        y += step;

        // setup again
        let secs = PLAYTIME.load(Ordering::Relaxed);
        self.row(ui, x0, x1, y, "Setup", &format!("Check this PC again and get any missing files · played {}h {}m", secs / 3600, secs % 3600 / 60));
        if ghost(ui, x1, y + 22.0, "RUN SETUP", !running).1 {
            self.setup = true;
        }

        // the small print
        ui.painter().text(
            egui::pos2(x0, full.max.y - 50.0),
            egui::Align2::LEFT_CENTER,
            "VIvid ships no game files and is not affiliated with the game's publisher, Microsoft, NVIDIA or AMD. No online play.",
            FontId::proportional(10.0),
            Color32::from_rgb(130, 128, 138),
        );
        // job status
        let (msg, done, total) = {
            let j = self.job.lock().unwrap();
            (j.message.clone(), j.done, j.total)
        };
        if !msg.is_empty() {
            ui.painter().text(egui::pos2(x0, full.max.y - 26.0), egui::Align2::LEFT_CENTER, msg, FontId::proportional(11.0), Color32::from_rgb(235, 225, 240));
        }
        if running && total > 0 {
            let bar = egui::Rect::from_min_max(egui::pos2(x0, full.max.y - 40.0), egui::pos2(x1, full.max.y - 34.0));
            gradient_bar(ui.painter(), bar, done as f32 / total as f32);
        }
        if running {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}

#[cfg(test)]
mod tests {
    /// The warm-up's progress from its log's last progress line, phase by phase, never above 100.
    #[test]
    fn warm_progress_follows_the_phases() {
        assert_eq!(super::warm_progress("# preload: starting\n"), None);
        let t = "# preload: 25000 shaders in the cache, file 812 of 2410 (33 %, 40 % of bytes), 173 s\n";
        assert_eq!(super::warm_progress(t), Some(14));
        let t = format!("{t}# preload: 36000 of 72061, 900 s\n");
        assert_eq!(super::warm_progress(&t), Some(59));
        let t = format!("{t}# preload: pipeline 12 abc: refused\n# preload: 8072 of 8072 in the library, 400 s\n");
        assert_eq!(super::warm_progress(&t), Some(100));
    }
}

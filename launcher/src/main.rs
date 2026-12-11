// Local launcher (not part of any repo). Layout: dark library sidebar, big PLAY, GAMES / SETTINGS.
// Profiles come from profiles.txt next to the exe, one per line: name | script | args | warm script | warm args
// Drop assets\background.png in to add art; nothing is drawn there until then.
#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Stroke, TextureHandle, Vec2};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
mod card;
mod game_settings;
mod saves;
mod settings;
mod setup;
mod update;
mod vivid_icon;
use settings::*;

/// The game's name, from its own MicrosoftGame.Config, once the game folder (the one with the game's exe) is
/// picked. Until then the launcher is VIvid's alone: no name, picture or icon of any game is shown.
fn game_title(dir: &Path) -> Option<String> {
    if !setup::is_game_folder(dir) {
        return None;
    }
    let cfg = std::fs::read_to_string(dir.join("MicrosoftGame.Config")).unwrap_or_default();
    Some(cfg.split("DefaultDisplayName=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("Your game").to_string())
}

const XCL: &str = r"E:\XCL";
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The emulator the run scripts start. Without it (or without the script) PLAY reads UNAVAILABLE.
const EMULATOR: &str = r"E:\XCL\wt-one\target\release\vivid.exe";

/// Foxhound's own build (its profile does not need the one above).
const FOX_EMULATOR: &str = r"E:\XCL\wt-fox\target\release\vivid.exe";

#[derive(Clone)]
struct Profile {
    name: String,
    script: String,
    args: String,
    warm: String,
    warm_args: String,
}

/// Profiles of a portable (release) launcher: the port's own `scripts\play-nvidia.ps1` with the
/// settings tested on an 8 GB RTX card; the game's exe is added from the chosen game folder.
fn portable_profiles() -> Vec<Profile> {
    // WARM CACHE: the same switches with -WarmAll (every known pipeline built ahead, then it exits)
    let p = |n: &str, a: &str| Profile {
        name: n.into(),
        script: r"scripts\play-nvidia.ps1".into(),
        args: a.into(),
        warm: r"scripts\play-nvidia.ps1".into(),
        warm_args: format!("{} -WarmAll", a.replace(" -Preload", "")),
    };
    // First the settings picked for this card (RTX 20 to 50); then fixed ones to try by hand, all with the look
    // fixes and ray tracing on (switches given with -More: play-nvidia.ps1 clears VICTORY_* left in the window).
    let more = format!("-More {},{}", card::LOOK, card::RT);
    let mut out = Vec::new();
    if let Some(pr) = card::detect().as_ref().and_then(card::preset) {
        out.push(p(&pr.label, &pr.args));
    } else if card::detect().is_none() {
        // No NVIDIA card (no nvidia-smi): the profile script picks the AMD settings itself on a Radeon. play-nvidia.ps1's AMD profile sets everything
        // (no DLSS, the title's own FidelityFX upscaling, ray tracing off); no LOOK/RT -More, which would turn
        // the NVIDIA-tested ray tracing on. First, so it is the one chosen when the launcher opens.
        out.push(p("Auto for this card: Series S, no RT, no frame gen", "-SeriesS -Preload"));
    }
    for (n, a) in [
        ("Series S, DLSS Ultra Performance, RT, frame gen (8 GB cards)", "-SeriesS -Dlss ultraperformance -FrameGen -Preload"),
        ("Series S, DLSS Quality, RT, frame gen", "-SeriesS -Dlss quality -FrameGen -Preload"),
        ("Series S, DLSS Balanced, RT, frame gen (faster)", "-SeriesS -Dlss balanced -FrameGen -Preload"),
        ("Series S, DLSS Performance, RT, no frame gen (RTX 20/30)", "-SeriesS -Dlss performance -Preload"),
        ("Series X, DLSS Balanced, RT, frame gen (12 GB+ cards)", "-Dlss balanced -FrameGen -Preload"),
    ] {
        out.push(p(n, &format!("{a} {more}")));
    }
    out
}

/// The folder scripts are found in and run from: the release folder, or E:\XCL on the LNX PC.
fn script_root() -> PathBuf {
    settings::portable().map_or_else(|| PathBuf::from(XCL), Path::to_path_buf)
}

/// The game's exe in its folder: only the game's own exe makes a folder the game's.
fn game_exe(dir: &Path) -> Option<PathBuf> {
    setup::is_game_folder(dir).then(|| dir.join(setup::GAME_EXE))
}

fn default_profiles() -> Vec<Profile> {
    let p = |n: &str, s: &str, a: &str, w: &str, wa: &str| Profile {
        name: n.into(),
        script: s.into(),
        args: a.into(),
        warm: w.into(),
        warm_args: wa.into(),
    };
    vec![
        p("LNX one (RT, preload)", "play-one.ps1", "", "", ""),
        p("LNX one, hardware RT", "play-one.ps1", "-HwRt", "", ""),
        p("LNX one, no frame gen", "play-one.ps1", "-NoFG", "", ""),
        p("Foxhound + LNX menu", "run_fox_swap.ps1", "", "prep_fox.ps1", ""),
        p("Series S", "run_series_s.ps1", "", "warm_cache.ps1", ""),
        p("VI-BR-PORT", "run_br_play.ps1", "", "warm_br.ps1", ""),
    ]
}

/// Every port built on this PC: a folder under E:\XCL with `target\release\vivid.exe` and a `scripts` folder
/// (its own launcher). Each is offered as a profile that starts it through `play-port.ps1`, after the
/// hand-made profiles. A folder whose exe one of those already starts is still listed: the list is cheap.
fn detected_ports() -> Vec<Profile> {
    let Ok(dirs) = std::fs::read_dir(XCL) else { return Vec::new() };
    let mut out: Vec<Profile> = dirs
        .flatten()
        .map(|d| d.path())
        .filter(|d| d.join(r"target\release\vivid.exe").exists() && d.join("scripts").is_dir())
        .filter(|d| !d.to_string_lossy().contains(' '))
        .map(|d| {
            let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Profile { name: format!("Port: {name}"), script: "play-port.ps1".into(), args: format!("-Repo {}", d.display()), warm: String::new(), warm_args: String::new() }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn load_profiles(dir: &Path) -> Vec<Profile> {
    if settings::portable().is_some() {
        return portable_profiles();
    }
    let mut all = load_listed_profiles(dir);
    all.extend(detected_ports());
    all
}

fn load_listed_profiles(dir: &Path) -> Vec<Profile> {
    let Ok(text) = std::fs::read_to_string(dir.join("profiles.txt")) else {
        return default_profiles();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('|').map(str::trim).collect();
        if f.len() >= 2 {
            let g = |i: usize| f.get(i).copied().unwrap_or("").to_string();
            out.push(Profile { name: g(0), script: g(1), args: g(2), warm: g(3), warm_args: g(4) });
        }
    }
    if out.is_empty() { default_profiles() } else { out }
}

/// A texture made at the exact size it is drawn (in screen pixels): resized once with Lanczos on premultiplied
/// colour, so small icons stay sharp instead of shimmering from a large image squeezed by the GPU.
/// `sharpen` adds a light unsharp mask (for art that had to be enlarged).
fn crisp(ctx: &egui::Context, name: &str, bytes: &[u8], width_pts: f32, sharpen: bool) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let tw = (width_pts * ctx.pixels_per_point()).round().max(1.0) as u32;
    let th = ((tw as f32) * img.height() as f32 / img.width() as f32).round().max(1.0) as u32;
    let mut pre = img;
    for px in pre.pixels_mut() {
        let a = u32::from(px.0[3]);
        for c in 0..3 {
            px.0[c] = ((u32::from(px.0[c]) * a + 127) / 255) as u8;
        }
    }
    let mut out = image::imageops::resize(&pre, tw, th, image::imageops::FilterType::Lanczos3);
    if sharpen {
        out = image::imageops::unsharpen(&out, 1.1, 2);
    }
    let ci = egui::ColorImage::from_rgba_premultiplied([tw as usize, th as usize], out.as_raw());
    Some(ctx.load_texture(name, ci, egui::TextureOptions::LINEAR))
}

/// PNG bytes cropped to the box that holds visible pixels (alpha above a small threshold).
fn trim_transparent(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[3] > 8 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x1 < x0 || y1 < y0 {
        return None;
    }
    let crop = image::imageops::crop_imm(&img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    let mut out = Vec::new();
    crop.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    Some(out)
}

/// The logo with its white page made see-through (flood from the border), and nothing
/// kept that is not joined to the middle (drops the small registered mark).
fn logo_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let white = |x: usize, y: usize| {
        let p = img.get_pixel(x as u32, y as u32).0;
        p[0] > 235 && p[1] > 235 && p[2] > 235
    };
    let mut bg = vec![false; w * h];
    let mut stack = Vec::new();
    for x in 0..w {
        stack.push((x, 0));
        stack.push((x, h - 1));
    }
    for y in 0..h {
        stack.push((0, y));
        stack.push((w - 1, y));
    }
    while let Some((x, y)) = stack.pop() {
        if bg[y * w + x] || !white(x, y) {
            continue;
        }
        bg[y * w + x] = true;
        if x > 0 { stack.push((x - 1, y)); }
        if y > 0 { stack.push((x, y - 1)); }
        if x + 1 < w { stack.push((x + 1, y)); }
        if y + 1 < h { stack.push((x, y + 1)); }
    }
    let mut keep = vec![false; w * h];
    let mut stack = vec![(w / 2, h / 2)];
    while let Some((x, y)) = stack.pop() {
        if keep[y * w + x] || bg[y * w + x] {
            continue;
        }
        keep[y * w + x] = true;
        if x > 0 { stack.push((x - 1, y)); }
        if y > 0 { stack.push((x, y - 1)); }
        if x + 1 < w { stack.push((x + 1, y)); }
        if y + 1 < h { stack.push((x, y + 1)); }
    }
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if keep[y * w + x] {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x1 < x0 {
        return None;
    }
    let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut px = Vec::with_capacity(cw * ch * 4);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let p = img.get_pixel(x as u32, y as u32).0;
            let a = if keep[y * w + x] { 255 } else { 0 };
            px.extend_from_slice(&[p[0], p[1], p[2], a]);
        }
    }
    Some(egui::ColorImage::from_rgba_unmultiplied([cw, ch], &px))
}

#[derive(PartialEq)]
enum Tab {
    Play,
    Saves,
    Settings,
}

struct App {
    /// VIvid's mark, drawn in code
    mark: TextureHandle,
    /// the game's art, only once the game folder is picked
    background: Option<TextureHandle>,
    /// the game's name, only once the game folder is picked
    title: Option<String>,
    profiles: Vec<Profile>,
    chosen: usize,
    tab: Tab,
    status: String,
    menu: bool,
    /// Where the profile list's openers were drawn this frame: a press there toggles the list instead of closing it.
    opener: [egui::Rect; 2],
    cfg: Config,
    job: SharedJob,
    confirm_move: Option<PathBuf>,
    update: std::sync::Arc<std::sync::Mutex<String>>,
    /// the note for the card's own settings (portable mode)
    card_note: Option<String>,
    /// UPDATE in SETTINGS
    port_update: update::Shared,
    /// what this PC has, once detected
    sys: setup::SharedSystem,
    /// the files being fetched
    fetch: setup::SharedFetch,
    /// the first-run setup is shown
    setup: bool,
    /// the setup was opened because this is a new build (an install or an update)
    fresh_build: bool,
    /// SETUP step 4: warm the shaders and pipelines when the setup is finished
    warm_on_finish: bool,
    /// the port's answer: do the shaders and pipelines need warming
    warm_check: settings::WarmCheck,
    /// the sidebar folded to a strip of icons
    collapsed: bool,
    /// the game's small logo for the library, only once its folder is picked
    game_icon: Option<TextureHandle>,    /// SETTINGS: 0 GAME, 1 LAUNCHER
    settings_page: usize,
    /// SAVES: the backups, kept current by a background round
    saves: saves::Shared,
    /// SAVES: the backup RESTORE was pressed on, waiting for CONFIRM
    confirm_restore: Option<PathBuf>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from(r"E:\XCL\launcher"));
        let home = PathBuf::from(r"E:\XCL\launcher");
        let ctx = &cc.egui_ctx;
        let mark = ctx.load_texture("vivid-mark", egui::ColorImage::from_rgba_unmultiplied([160, 160], &vivid_icon::bars(160)), egui::TextureOptions::LINEAR);
        let profiles = if exe_dir.join("profiles.txt").exists() { load_profiles(&exe_dir) } else { load_profiles(&home) };
        let mut fonts = egui::FontDefinitions::default();
        for (key, file) in [("arial", "arial.ttf"), ("arialbd", "arialbd.ttf")] {
            if let Ok(b) = std::fs::read(format!(r"C:\Windows\Fonts\{file}")) {
                fonts.font_data.insert(key.into(), std::sync::Arc::new(egui::FontData::from_owned(b)));
            }
        }
        let base = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
        let mut bold = base.clone();
        if fonts.font_data.contains_key("arial") {
            fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "arial".into());
        }
        if fonts.font_data.contains_key("arialbd") {
            bold.insert(0, "arialbd".into());
        }
        fonts.families.insert(egui::FontFamily::Name("bold".into()), bold);
        cc.egui_ctx.set_fonts(fonts);
        let mut style = (*cc.egui_ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.window_fill = Color32::BLACK;
        style.visuals.panel_fill = Color32::BLACK;
        cc.egui_ctx.set_global_style(style);
        let cfg = Config::load();
        let update = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        if cfg.auto_update {
            update_job(update.clone(), cc.egui_ctx.clone());
        }
        // a release install looks for a newer release at start (nothing is downloaded until UPDATE is pressed)
        let port_update = update::Shared::default();
        if let Some(root) = settings::portable() {
            update::check(root.to_path_buf(), port_update.clone(), cc.egui_ctx.clone());
            update::start_menu(PathBuf::from(&cfg.game_dir));
        }
        let build = settings::build_id();
        // a new build opens the setup only once the port says it needs warming (see `ui`)
        let fresh_build = settings::portable().is_some() && cfg.setup_done && cfg.build_seen != build;
        let warm_on_finish = true;
        let warm_check: settings::WarmCheck = Default::default();
        if settings::portable().is_some() {
            settings::warm_check(&cfg.env, warm_check.clone(), cc.egui_ctx.clone());
        }
        let setup = settings::portable().is_some() && (!cfg.setup_done || !setup::is_game_folder(Path::new(&cfg.game_dir)));
        let tab = match std::env::var("LAUNCHER_TAB").as_deref() {
            Ok("saves") => Tab::Saves,
            Ok(_) => Tab::Settings,
            Err(_) => Tab::Play,
        };
        saves::AUTO.store(cfg.auto_backup, std::sync::atomic::Ordering::Relaxed);
        let saves: saves::Shared = Default::default();
        saves::start(cfg.env.clone(), saves.clone(), cc.egui_ctx.clone());
        let mut app = App {
            mark,
            background: None,
            title: None,
            profiles,
            chosen: 0,
            tab,
            status: String::new(),
            menu: std::env::var_os("LAUNCHER_MENU").is_some(),
            opener: [egui::Rect::NOTHING; 2],
            cfg,
            job: Default::default(),
            confirm_move: None,
            update,
            card_note: card::detect().as_ref().and_then(card::preset).map(|p| p.note),
            port_update,
            sys: setup::detect_in_background(cc.egui_ctx.clone()),
            fetch: Default::default(),
            setup,
            fresh_build,
            warm_on_finish,
            warm_check,
            collapsed: std::env::var_os("LAUNCHER_COLLAPSED").is_some(),
            game_icon: None,
            settings_page: 0,
            saves,
            confirm_restore: None,
        };
        app.load_art(&cc.egui_ctx);
        app
    }

    /// The game's name, art and window icon, read from the game folder; none until that folder is the game's.
    fn load_art(&mut self, ctx: &egui::Context) {
        let dir = PathBuf::from(&self.cfg.game_dir);
        self.title = game_title(&dir);
        self.game_icon = if self.title.is_some() {
            std::fs::read(dir.join("xbs_logo_150.png")).ok().and_then(|b| crisp(ctx, "gameicon", &b, 26.0, false))
        } else {
            None
        };
        // the art is only ~600 px wide, so it is enlarged once with Lanczos
        self.background = if self.title.is_some() {
            std::fs::read(dir.join("xbs_splash.png")).ok().and_then(|b| crisp(ctx, "background", &b, 1600.0 / ctx.pixels_per_point(), false))
        } else {
            None
        };

    }

    /// What the card can do, for which game settings apply (NVIDIA from nvidia-smi or the PC check).
    fn card(&self) -> game_settings::Card {
        if let Some(c) = card::detect() {
            return game_settings::Card::from_name(&c.name, true);
        }
        let sys = self.sys.lock().unwrap().clone();
        match sys.as_ref().and_then(|s| s.gpu().cloned()) {
            Some(g) => game_settings::Card::from_name(&g.name, g.vendor == setup::Vendor::Nvidia),
            None => game_settings::Card::default(),
        }
    }

    /// The files this PC still needs, once the PC is known.
    fn missing(&self) -> Vec<setup::Dep> {
        let Some(root) = settings::portable() else { return Vec::new() };
        let sys = self.sys.lock().unwrap().clone();
        let Some(sys) = sys else { return Vec::new() };
        setup::ALL.into_iter().filter(|d| d.applies(&sys) && !d.present(root)).collect()
    }

    fn run_script(&mut self, script: &str, args: &str) {
        let path = script_root().join(script);
        if !path.exists() {
            self.status = format!("Missing: {}", path.display());
            return;
        }
        let exe = if settings::portable().is_some() {
            match game_exe(Path::new(&self.cfg.game_dir)) {
                Some(e) => Some(e),
                None => {
                    // no game folder: the setup asks for it
                    self.status = "Pick your game folder first.".into();
                    self.setup = true;
                    return;
                }
            }
        } else {
            None
        };
        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&path);
        if let Some(e) = &exe {
            cmd.arg("-Exe").arg(e);
        }
        // Launch arguments (SETTINGS): "-Name" words go to the script after the profile's (-WarmAll, -NoFG, ...);
        // NAME=VALUE pairs are set in its environment, and a VICTORY_ switch also goes into -More, since
        // play-nvidia.ps1 clears the VICTORY_ switches it finds in its environment (paths it keeps).
        const KEPT: [&str; 10] = ["VICTORY_MENU_PAD", "VICTORY_HOME", "VICTORY_ADAPTER", "VICTORY_CONFIG", "VICTORY_GAME_DIR", "VICTORY_CACHE_DIR", "VICTORY_DATA_DIR", "VICTORY_STREAMLINE_DIR", "VICTORY_FIDELITYFX_DIR", "VICTORY_LOG"];
        let mut words: Vec<String> = args.split_whitespace().map(str::to_string).collect();
        let mut extra_more = Vec::new();
        // SETTINGS > GAME, before the launch arguments, which win
        game_settings::apply(&self.cfg.game, self.card(), &mut words, &mut extra_more);
        for w in self.cfg.env.split_whitespace() {
            if let Some((k, v)) = w.split_once('=') {
                cmd.env(k, v);
            }
        }
        for w in self.cfg.launch_args.split_whitespace() {
            if let Some((k, v)) = w.split_once('=') {
                cmd.env(k, v);
                if k.starts_with("VICTORY_") && !KEPT.contains(&k) {
                    extra_more.push(w.to_string());
                }
            } else if w.starts_with('-') && !words.iter().any(|a| a.eq_ignore_ascii_case(w)) {
                words.push(w.to_string());
            }
        }
        if !extra_more.is_empty() {
            // into the profile's -More list (later pairs win there), or a -More of their own
            match words.iter().position(|a| a.eq_ignore_ascii_case("-More")) {
                Some(i) if i + 1 < words.len() => words[i + 1] = format!("{},{}", words[i + 1], extra_more.join(",")),
                _ => {
                    words.push("-More".into());
                    words.push(extra_more.join(","));
                }
            }
        }
        // -WarmAll builds every pipeline and exits; -Preload beside it is not needed
        if words.iter().any(|a| a.eq_ignore_ascii_case("-WarmAll")) {
            words.retain(|a| !a.eq_ignore_ascii_case("-Preload"));
        }
        for a in &words {
            cmd.arg(a);
        }
        let args = words.join(" ");
        let warming = words.iter().any(|a| a.eq_ignore_ascii_case("-WarmAll"));
        // hidden unless SETTINGS > Show debug console is on; the script has no prompts, and its log file is written either way
        let flags = if self.cfg.show_console { CREATE_NEW_CONSOLE } else { CREATE_NO_WINDOW };
        cmd.current_dir(script_root()).creation_flags(flags);
        self.status = match cmd.spawn() {
            Ok(c) if warming => {
                settings::track_warm(c);
                "Warming the shaders and pipelines: the button shows how far. You can leave it running.".to_string()
            }
            Ok(c) => {
                track(c);
                { let _ = &args; "Starting the game: its window opens in about a minute.".to_string() }
            }
            Err(e) => format!("Could not start {script}: {e}"),
        };
    }
}

impl App {
    /// Asks for the game folder and keeps it when it is the game's (it has the game's exe). True when one was kept.
    fn pick_game_folder(&mut self, ctx: &egui::Context) -> bool {
        let start = PathBuf::from(&self.cfg.game_dir);
        let mut dialog = rfd::FileDialog::new().set_title("Pick your game folder (the one with game_scarlett_master.exe)");
        if start.is_dir() {
            dialog = dialog.set_directory(&start);
        }
        let Some(d) = dialog.pick_folder() else {
            self.status = "No folder picked.".into();
            return false;
        };
        if !setup::is_game_folder(&d) {
            self.status = format!("{} has no {} in it. Pick the folder that has.", d.display(), setup::GAME_EXE);
            return false;
        }
        self.cfg.game_dir = d.to_string_lossy().into_owned();
        self.cfg.save();
        self.status = "Game folder kept.".into();
        self.load_art(ctx);
        true
    }

    /// COPY LOG: the help report to the clipboard and a file on the Desktop.
    fn copy_report(&mut self, ctx: &egui::Context) {
        let p = &self.profiles[self.chosen];
        let ended = settings::RUN_ENDED.load(std::sync::atomic::Ordering::Relaxed);
        let code = ended.then(|| settings::LAST_EXIT.load(std::sync::atomic::Ordering::Relaxed));
        let (text, file) = card::report(&p.name, &p.args, code);
        ctx.copy_text(text);
        self.status = match file {
            Some(f) => {
                let _ = Command::new("explorer.exe").arg("/select,").arg(&f).spawn();
                format!("Report copied, and saved as {}. Attach that file to an issue on the VIvid page.", f.display())
            }
            None => "Report copied to the clipboard: paste it in a text file and attach it to an issue on the VIvid page.".into(),
        };
    }
}

/// Text wrapped to the column left of the progress panel (270 px), its top at `at`; gives the height it took + 6.
fn wrapped(ui: &egui::Ui, at: egui::Pos2, text: impl Into<String>, font: FontId, color: Color32) -> f32 {
    let g = ui.painter().layout(text.into(), font, color, 270.0);
    let h = g.size().y;
    // a dark backing, as the progress panel has, so the text reads on light art
    ui.painter().rect_filled(egui::Rect::from_min_size(at, g.size()).expand2(Vec2::new(7.0, 4.0)), CornerRadius::same(5), Color32::from_black_alpha(225));
    ui.painter().galley(at, g, color);
    h + 12.0
}

/// Which way a [`shade`] fades to clear: from its dark edge (left, top or bottom).
enum Fade {
    Right,
    Down,
    Up,
}

/// A dark fade over `rect`, `alpha` at its dark edge, clear at the other.
fn shade(p: &egui::Painter, rect: egui::Rect, fade: Fade, alpha: u8) {
    let (a, z) = (Color32::from_black_alpha(alpha), Color32::TRANSPARENT);
    let mut m = egui::Mesh::default();
    let (c0, c1, c2, c3) = match fade {
        Fade::Right => (a, z, z, a),
        Fade::Down => (a, a, z, z),
        Fade::Up => (z, z, a, a),
    };
    m.colored_vertex(rect.left_top(), c0);
    m.colored_vertex(rect.right_top(), c1);
    m.colored_vertex(rect.right_bottom(), c2);
    m.colored_vertex(rect.left_bottom(), c3);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}

/// Letter-spaced capitals, as the launcher sets its menu and buttons.
fn tracked(s: &str) -> String {
    s.chars().map(|c| c.to_string()).collect::<Vec<_>>().join("\u{200a}")
}

/// The launcher's PLAY slab: dark rim, pale gradient, white top edge, soft drop shadow, bold capitals.
fn pill(ui: &mut egui::Ui, text: &str, size: f32) -> egui::Response {
    pill_state(ui, text, size, true)
}

fn pill_state(ui: &mut egui::Ui, text: &str, size: f32, enabled: bool) -> egui::Response {
    pill_sized(ui, text, size, enabled, 205.0)
}

fn pill_sized(ui: &mut egui::Ui, text: &str, size: f32, enabled: bool, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 50.0), egui::Sense::click());
    let hot = resp.hovered() && enabled;
    let p = ui.painter();
    let rim = if enabled { Color32::from_rgb(244, 244, 246) } else { Color32::from_rgb(120, 120, 124) };
    p.rect_filled(rect.translate(Vec2::new(0.0, 2.0)).expand(1.0), CornerRadius::same(8), Color32::from_black_alpha(90));
    p.rect_filled(rect, CornerRadius::same(7), rim);
    let line = rect.shrink(2.5);
    p.rect_filled(line, CornerRadius::same(5), Color32::from_rgb(22, 22, 24));
    let face = line.shrink(1.3);
    let (top, bot) = if !enabled {
        (Color32::from_rgb(150, 150, 152), Color32::from_rgb(118, 118, 121))
    } else if hot {
        (Color32::from_rgb(255, 255, 255), Color32::from_rgb(222, 222, 224))
    } else {
        (Color32::from_rgb(248, 248, 249), Color32::from_rgb(206, 206, 209))
    };
    // the face, as rounded strips from light to a little darker
    let n = 24;
    for i in 0..n {
        let t = i as f32 / (n - 1) as f32;
        let c = Color32::from_rgb(
            (f32::from(top.r()) * (1.0 - t) + f32::from(bot.r()) * t) as u8,
            (f32::from(top.g()) * (1.0 - t) + f32::from(bot.g()) * t) as u8,
            (f32::from(top.b()) * (1.0 - t) + f32::from(bot.b()) * t) as u8,
        );
        let y0 = face.min.y + face.height() * i as f32 / n as f32;
        let y1 = face.min.y + face.height() * (i + 1) as f32 / n as f32 + 0.6;
        let inset = if i < 2 || i > n - 3 { 1.5 } else { 0.0 };
        p.rect_filled(egui::Rect::from_min_max(egui::pos2(face.min.x + inset, y0), egui::pos2(face.max.x - inset, y1.min(face.max.y))), 0.0, c);
    }
    let ink = if enabled { Color32::from_rgb(24, 24, 26) } else { Color32::from_rgb(70, 70, 74) };
    p.text(rect.center(), egui::Align2::CENTER_CENTER, tracked(text), bold(size), ink);
    resp
}

const ORANGE: Color32 = Color32::from_rgb(252, 175, 23);

impl App {
    /// Window controls (minimize, maximize, close at the top right), a drag strip and resize edges.
    fn controls(&mut self, ui: &mut egui::Ui, w: f32) {
        let ctx = ui.ctx().clone();
        let h = ui.max_rect().height();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        // the drag strip goes down first, so the buttons above it win the click
        let drag = ui.interact(egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(w, 34.0)), egui::Id::new("drag"), egui::Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        // minimize, maximize, close: thin white glyphs at the top right, no frames (as in the original)
        let ink = Color32::from_rgb(235, 235, 238);
        for (i, id) in ["min", "max", "close"].into_iter().enumerate() {
            let c = egui::pos2(w - 97.0 + 38.5 * i as f32, 21.0);
            let r = ui.interact(egui::Rect::from_center_size(c, Vec2::new(34.0, 28.0)), egui::Id::new(id), egui::Sense::click());
            let col = if r.hovered() { Color32::WHITE } else { ink };
            let st = Stroke::new(if r.hovered() { 1.8 } else { 1.4 }, col);
            let p = ui.painter();
            match i {
                0 => {
                    p.line_segment([c + Vec2::new(-5.5, 0.0), c + Vec2::new(5.5, 0.0)], st);
                }
                1 => {
                    p.rect_stroke(egui::Rect::from_center_size(c, Vec2::splat(10.0)), CornerRadius::same(1), st, egui::StrokeKind::Inside);
                }
                _ => {
                    p.line_segment([c + Vec2::new(-5.0, -5.0), c + Vec2::new(5.0, 5.0)], st);
                    p.line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(5.0, -5.0)], st);
                }
            }
            if r.clicked() {
                ctx.send_viewport_cmd(match i {
                    0 => egui::ViewportCommand::Minimized(true),
                    1 => egui::ViewportCommand::Maximized(!maximized),
                    _ => egui::ViewportCommand::Close,
                });
            }
        }
        // resize from the edges and corners
        if !maximized {
            if let Some(p) = ctx.pointer_hover_pos() {
                use egui::viewport::ResizeDirection as D;
                let m = 6.0;
                let (l, r, t, b) = (p.x < m, p.x > w - m, p.y < m, p.y > h - m);
                let dir = match (l, r, t, b) {
                    (true, _, true, _) => Some(D::NorthWest),
                    (_, true, true, _) => Some(D::NorthEast),
                    (true, _, _, true) => Some(D::SouthWest),
                    (_, true, _, true) => Some(D::SouthEast),
                    (true, ..) => Some(D::West),
                    (_, true, ..) => Some(D::East),
                    (_, _, true, _) => Some(D::North),
                    (_, _, _, true) => Some(D::South),
                    _ => None,
                };
                if let Some(d) = dir {
                    ctx.set_cursor_icon(match d {
                        D::West | D::East => egui::CursorIcon::ResizeHorizontal,
                        D::North | D::South => egui::CursorIcon::ResizeVertical,
                        D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
                        _ => egui::CursorIcon::ResizeNeSw,
                    });
                    if ctx.input(|i| i.pointer.primary_pressed()) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
                    }
                }
            }
        }
    }
}

/// Where the build stands on a self-assessed progress scale. Read from progress.txt.
#[derive(Clone)]
struct Progress {
    milestone: String,
    updated: String,
    note: String,
    story: f32,
    rendering: f32,
    fps: f32,
    stability: f32,
}

/// The progress ladder: each step is worth these points; past Playable four tracks fill 50 to 100.
const LADDER: [(&str, f32); 7] = [
    ("Groundwork", 0.0),
    ("Exe runs", 10.0),
    ("First frame", 20.0),
    ("Main menu", 30.0),
    ("In the world", 40.0),
    ("Playable", 50.0),
    ("Complete", 100.0),
];

impl Progress {
    fn load(dirs: &[PathBuf]) -> Progress {
        let mut p = Progress {
            milestone: "In the world".into(),
            updated: String::new(),
            note: String::new(),
            story: 0.0,
            rendering: 0.0,
            fps: 0.0,
            stability: 0.0,
        };
        // a progress.txt beside the exe (or in the LNX folder) wins; else the one built in, so a release zip without
        // the file still shows where the build stands
        let text = dirs
            .iter()
            .find_map(|d| std::fs::read_to_string(d.join("progress.txt")).ok())
            .unwrap_or_else(|| include_str!("../progress.txt").to_string());
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let frac = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0);
            match k {
                "milestone" => p.milestone = v.into(),
                "updated" => p.updated = v.into(),
                "note" => p.note = v.into(),
                "story" => p.story = frac,
                "rendering" => p.rendering = frac,
                "performance_fps" => p.fps = v.parse().unwrap_or(0.0),
                "stability" => p.stability = frac,
                _ => {}
            }
        }
        p
    }

    fn base(&self) -> f32 {
        LADDER.iter().find(|(n, _)| n.eq_ignore_ascii_case(&self.milestone)).map(|(_, v)| *v).unwrap_or(0.0)
    }

    fn playable(&self) -> bool {
        self.base() >= 50.0
    }

    fn percent(&self) -> f32 {
        if self.base() >= 100.0 {
            return 100.0;
        }
        let mut v = self.base();
        if self.playable() {
            v += self.story * 17.5 + self.rendering * 12.5 + (self.fps / 30.0).clamp(0.0, 1.0) * 10.0 + self.stability * 10.0;
        }
        v.min(100.0)
    }
}

/// The sunset of the title: blue, violet, pink, orange.
fn sunset(t: f32) -> Color32 {
    let stops: [(f32, [f32; 3]); 4] = [(0.0, [75.0, 95.0, 208.0]), (0.35, [168.0, 85.0, 214.0]), (0.65, [248.0, 90.0, 170.0]), (1.0, [255.0, 168.0, 76.0])];
    let t = t.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t <= b.0 {
            let k = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
            let c = |i: usize| (a.1[i] + (b.1[i] - a.1[i]) * k) as u8;
            return Color32::from_rgb(c(0), c(1), c(2));
        }
    }
    Color32::from_rgb(255, 168, 76)
}

/// A bar filled to `frac`, coloured by position along the whole track.
fn gradient_bar(p: &egui::Painter, rect: egui::Rect, frac: f32) {
    p.rect_filled(rect, CornerRadius::same(4), Color32::from_rgba_unmultiplied(255, 255, 255, 28));
    let fw = rect.width() * frac.clamp(0.0, 1.0);
    if fw < 1.0 {
        return;
    }
    let n = 48;
    let mut mesh = egui::Mesh::default();
    for i in 0..=n {
        let x = rect.min.x + fw * i as f32 / n as f32;
        let c = sunset((x - rect.min.x) / rect.width());
        mesh.colored_vertex(egui::pos2(x, rect.min.y), c);
        mesh.colored_vertex(egui::pos2(x, rect.max.y), c);
    }
    for i in 0..n as u32 {
        let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
        mesh.add_triangle(a, c, b);
        mesh.add_triangle(b, c, d);
    }
    p.add(egui::Shape::mesh(mesh));
}

impl App {
    /// The three-dot menu, opening above its button: the profiles (the chosen one with the orange
    /// marker), a divider, then COPY LOG. True when COPY LOG was picked.
    fn profile_menu(&mut self, ui: &mut egui::Ui, button: egui::Rect) -> bool {
        let row = 34.0;
        let head = 26.0;
        let t = ui.ctx().animate_bool_with_time(egui::Id::new("profile-menu-open"), self.menu, 0.14);
        if t <= 0.0 {
            return false;
        }
        let widest = self.profiles.iter().map(|p| ui.ctx().fonts_mut(|f| f.layout_no_wrap(p.name.clone(), bold(11.5), Color32::WHITE).size().x)).fold(0.0, f32::max);
        let n = self.profiles.len() as f32;
        let size = Vec2::new((widest + 30.0).max(240.0), head + row * n + 11.0 + row + 10.0);
        let card = egui::Rect::from_min_size(egui::pos2(button.min.x, button.min.y - 8.0 - size.y + 6.0 * (1.0 - t)), size);
        let mut lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("profile-menu")));
        lp.set_opacity(t);
        lp.rect_filled(card.translate(Vec2::new(0.0, 4.0)), CornerRadius::same(8), Color32::from_black_alpha(120));
        lp.rect_filled(card, CornerRadius::same(7), Color32::from_rgb(28, 28, 30));
        lp.rect_stroke(card, CornerRadius::same(7), Stroke::new(1.0, Color32::from_rgb(70, 70, 74)), egui::StrokeKind::Inside);
        lp.text(card.min + Vec2::new(19.0, 16.0), egui::Align2::LEFT_CENTER, tracked("PROFILE"), FontId::proportional(9.5), Color32::from_rgb(150, 150, 156));
        let mut pick = None;
        for i in 0..self.profiles.len() {
            let r = egui::Rect::from_min_size(card.min + Vec2::new(5.0, head + row * i as f32), Vec2::new(card.width() - 10.0, row));
            let resp = ui.interact(r, egui::Id::new(("profile-row", i)), egui::Sense::click());
            if resp.hovered() {
                lp.rect_filled(r, CornerRadius::same(4), Color32::from_white_alpha(22));
            }
            if i == self.chosen {
                lp.rect_filled(egui::Rect::from_min_size(r.min + Vec2::new(0.0, 7.0), Vec2::new(3.0, row - 14.0)), 0.0, ORANGE);
            }
            let col = if i == self.chosen { Color32::WHITE } else { Color32::from_rgb(200, 200, 205) };
            lp.text(r.min + Vec2::new(14.0, row / 2.0), egui::Align2::LEFT_CENTER, &self.profiles[i].name, if i == self.chosen { bold(11.5) } else { FontId::proportional(11.5) }, col);
            if resp.clicked() {
                pick = Some(i);
            }
        }
        let dy = card.min.y + head + row * n + 5.0;
        lp.line_segment([egui::pos2(card.min.x + 10.0, dy), egui::pos2(card.max.x - 10.0, dy)], Stroke::new(1.0, Color32::from_rgb(60, 60, 64)));
        let lr = egui::Rect::from_min_size(egui::pos2(card.min.x + 5.0, dy + 6.0), Vec2::new(card.width() - 10.0, row));
        let lresp = ui.interact(lr, egui::Id::new("menu-copy-log"), egui::Sense::click());
        if lresp.hovered() {
            lp.rect_filled(lr, CornerRadius::same(4), Color32::from_white_alpha(22));
        }
        lp.text(lr.min + Vec2::new(14.0, row / 2.0), egui::Align2::LEFT_CENTER, "Copy log (a report for help)", FontId::proportional(11.5), Color32::from_rgb(200, 200, 205));
        if lresp.clicked() {
            self.menu = false;
            return true;
        }
        if let Some(i) = pick {
            self.chosen = i;
            self.menu = false;
        } else if ui.input(|i| i.pointer.any_pressed()) {
            // a press outside the card closes it
            let on_card = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| card.contains(p));
            let on_opener = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| self.opener.iter().any(|r| r.contains(p)));
            if !on_card && !on_opener {
                self.menu = false;
            }
        }
        false
    }
}

impl App {
    /// The first-run setup: the game folder, what this PC has (and what it lacks), and the files it needs.
    fn setup_page(&mut self, ui: &mut egui::Ui, side: f32, w: f32, h: f32) {
        let ctx = ui.ctx().clone();
        let x0 = side + 56.0;
        let x1 = w - 56.0;
        let ink = Color32::from_rgb(236, 232, 240);
        let dim = Color32::from_rgb(160, 156, 170);
        let green = Color32::from_rgb(120, 220, 150);
        let red = Color32::from_rgb(255, 110, 110);
        let p = ui.painter().clone();
        let (head, sub) = if self.fresh_build {
            ("VIvid was installed or updated", "Check the steps, and warm the new build's shaders before you play. Nothing here changes your game files.")
        } else {
            ("Set up VIvid", "Once on this PC. Nothing here changes your game files.")
        };
        p.text(egui::pos2(x0, 96.0), egui::Align2::LEFT_CENTER, head, bold(21.0), Color32::WHITE);
        p.text(egui::pos2(x0, 120.0), egui::Align2::LEFT_CENTER, sub, FontId::proportional(11.5), dim);
        let step = |y: f32, n: &str, title: &str| {
            p.circle_filled(egui::pos2(x0 + 11.0, y), 11.0, Color32::from_rgb(255, 92, 170));
            p.text(egui::pos2(x0 + 11.0, y), egui::Align2::CENTER_CENTER, n, bold(11.5), Color32::WHITE);
            p.text(egui::pos2(x0 + 32.0, y), egui::Align2::LEFT_CENTER, title, bold(13.5), Color32::WHITE);
        };
        let tx = x0 + 32.0;

        // 1: the game folder
        let mut y = 160.0;
        step(y, "1", "Your game folder");
        let dir = PathBuf::from(&self.cfg.game_dir);
        let ok = setup::is_game_folder(&dir);
        let (line, col) = if ok {
            (format!("{}  (found)", settings::short(&self.cfg.game_dir, 70)), green)
        } else if self.cfg.game_dir.is_empty() {
            ("Not picked yet: pick the folder that has game_scarlett_master.exe in it.".to_string(), ORANGE)
        } else {
            (format!("{} has no game_scarlett_master.exe in it.", settings::short(&self.cfg.game_dir, 50)), ORANGE)
        };
        p.text(egui::pos2(tx, y + 22.0), egui::Align2::LEFT_CENTER, line, FontId::proportional(11.5), col);
        if settings::ghost(ui, x1, y + 10.0, if ok { "CHANGE" } else { "PICK FOLDER" }, true).1 {
            self.pick_game_folder(&ctx);
        }

        // 2: this PC
        y = 222.0;
        step(y, "2", "This PC");
        let sys = self.sys.lock().unwrap().clone();
        let mut ty = y + 22.0;
        match &sys {
            None => {
                p.text(egui::pos2(tx, ty), egui::Align2::LEFT_CENTER, "Checking this PC…", FontId::proportional(11.5), dim);
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
                ty += 18.0;
            }
            Some(s) => {
                p.text(egui::pos2(tx, ty), egui::Align2::LEFT_CENTER, s.summary(), FontId::proportional(11.5), ink);
                ty += 18.0;
                let prof = &self.profiles[self.chosen].name;
                p.text(egui::pos2(tx, ty), egui::Align2::LEFT_CENTER, format!("Settings picked for it: {prof}"), FontId::proportional(11.5), dim);
                ty += 18.0;
                let warns = setup::warnings(s);
                for (lvl, text) in warns.iter().take(4) {
                    let c = match lvl {
                        setup::Level::Unsupported => red,
                        setup::Level::Low => ORANGE,
                        setup::Level::Note => dim,
                    };
                    let g = p.layout(format!("•  {text}"), FontId::proportional(11.0), c, x1 - tx);
                    let gh = g.size().y;
                    p.galley(egui::pos2(tx, ty - 7.0), g, c);
                    ty += gh + 3.0;
                }
                if warns.iter().any(|w| w.0 != setup::Level::Note) {
                    p.text(egui::pos2(tx, ty + 2.0), egui::Align2::LEFT_CENTER, "You can still play: these are warnings, not limits.", FontId::proportional(10.5), dim);
                    ty += 16.0;
                }
            }
        }

        // 3: the files the port needs from Microsoft and NVIDIA
        y = (ty + 22.0).max(318.0);
        step(y, "3", "Files the game needs");
        let mut ty = y + 22.0;
        let root = settings::portable().map(Path::to_path_buf).unwrap_or_default();
        let fetch_states = self.fetch.lock().unwrap().states.clone();
        let running = self.fetch.lock().unwrap().running;
        let mut missing = Vec::new();
        match &sys {
            None => {
                p.text(egui::pos2(tx, ty), egui::Align2::LEFT_CENTER, "Waiting for the PC check…", FontId::proportional(11.5), dim);
                ty += 18.0;
            }
            Some(s) => {
                for d in setup::ALL.into_iter().filter(|d| d.applies(s)) {
                    let present = d.present(&root);
                    let state = fetch_states.iter().find(|(x, _)| *x == d).map(|(_, st)| st.clone());
                    let (label, c) = match (&state, present) {
                        (Some(setup::State::Working), _) => ("Getting it…".to_string(), ORANGE),
                        (Some(setup::State::Waiting), _) => ("Waiting".to_string(), dim),
                        (Some(setup::State::Failed(e)), false) => (format!("Failed: {e}"), red),
                        (_, true) => ("Ready".to_string(), green),
                        _ => ("Needed".to_string(), ORANGE),
                    };
                    if !present {
                        missing.push(d);
                    }
                    p.text(egui::pos2(tx, ty), egui::Align2::LEFT_CENTER, d.name(), FontId::proportional(11.5), ink);
                    p.text(egui::pos2(tx, ty + 15.0), egui::Align2::LEFT_CENTER, d.about(), FontId::proportional(10.0), dim);
                    p.text(egui::pos2(x1, ty + 7.0), egui::Align2::RIGHT_CENTER, label, bold(11.0), c);
                    ty += 36.0;
                }
            }
        }
        if running {
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }

        // 4: the shaders and pipelines, made ahead so the first runs do not stop to make them
        let y = ty + 16.0;
        step(y, "4", "Shaders and pipelines");
        let check = self.warm_check.lock().unwrap().clone();
        let needed = check.as_ref().is_some_and(|c| c.0);
        // laid out as step 3's files: what it is, a smaller line under it, the state on the right
        let (name, about, label, c) = if check.is_none() {
            ("Checking this build".to_string(), "Asking the port whether its shaders and pipelines are made already".to_string(), "Checking", dim)
        } else if !needed {
            ("Warmed for this build".to_string(), "Nothing to do. SETTINGS > LAUNCHER can warm them again".to_string(), "Ready", green)
        } else {
            let why = check.as_ref().map(|c| c.1.clone()).unwrap_or_default();
            let time = match &sys {
                Some(s) => {
                    let (lo, hi) = setup::warm_minutes(s);
                    format!("About {lo}-{hi} minutes on this PC ({} cores, {} threads)", s.cores, s.threads)
                }
                None => "A while (the PC check tells how long)".to_string(),
            };
            let mut why = why;
            if let Some(f) = why.get(..1) {
                why = f.to_uppercase() + &why[1..];
            }
            (why, format!("{time}; without it the first start does it before the game opens"), "Needed", ORANGE)
        };
        let ty = y + 22.0;
        p.text(egui::pos2(tx, ty), egui::Align2::LEFT_CENTER, name, FontId::proportional(11.5), ink);
        p.text(egui::pos2(tx, ty + 15.0), egui::Align2::LEFT_CENTER, about, FontId::proportional(10.0), dim);
        p.text(egui::pos2(x1, ty + 7.0), egui::Align2::RIGHT_CENTER, label, bold(11.0), c);
        let mut ty = ty + 36.0;
        if needed {
            p.text(egui::pos2(tx, ty), egui::Align2::LEFT_CENTER, "Warm them when I finish the setup", FontId::proportional(11.5), ink);
            if settings::tick(ui, x1, ty, self.warm_on_finish, true) {
                self.warm_on_finish = !self.warm_on_finish;
            }
            ty += 22.0;
        }


        // the buttons at the bottom
        let by = (h - 78.0).max(ty + 8.0);
        let fb = egui::Rect::from_min_size(egui::pos2(x0, by), Vec2::new(205.0, 50.0));
        let finish = ui.scope_builder(egui::UiBuilder::new().max_rect(fb), |ui| pill_sized(ui, "FINISH SETUP", 13.0, ok && !running, 205.0)).inner.clicked();
        if finish && ok && !running {
            self.cfg.setup_done = true;
            self.cfg.build_seen = settings::build_id();
            self.cfg.save();
            self.fresh_build = false;
            self.setup = false;
            self.tab = Tab::Play;
            self.status = if missing.is_empty() { "All set. Press PLAY.".into() } else { "Set up. Some files are still missing: SETTINGS > Run setup gets them.".into() };
            if self.warm_on_finish && needed && !settings::RUNNING.load(std::sync::atomic::Ordering::Relaxed) {
                let p = self.profiles[self.chosen].clone();
                if !p.warm.is_empty() {
                    self.run_script(&p.warm, &p.warm_args);
                }
            }
        }
        let gb = egui::Rect::from_min_size(egui::pos2(x0 + 217.0, by), Vec2::new(205.0, 50.0));
        let can_get = !missing.is_empty() && !running && sys.is_some();
        let get_label = if running { "GETTING FILES…" } else if missing.is_empty() { "ALL FILES READY" } else { "GET THE FILES" };
        if ui.scope_builder(egui::UiBuilder::new().max_rect(gb), |ui| pill_sized(ui, get_label, 12.0, can_get, 205.0)).inner.clicked() && can_get {
            setup::fetch_all(root.clone(), missing.clone(), self.fetch.clone(), ctx.clone());
        }
        if self.cfg.setup_done && !running && settings::ghost(ui, x1, by + 25.0, "BACK", true).1 {
            self.setup = false;
        }
    }

    /// The game page: the art, PLAY with the profile menu beside it, and short notes.
    fn play_page(&mut self, ui: &mut egui::Ui, side: f32, h: f32) {
        let ctx = ui.ctx().clone();
        let x = side + 46.0;
        let by = (h - 128.0).max(285.0);
        if self.background.is_none() {
            // without the game's art: its name in large letters, or VIvid's
            let name = self.title.clone().unwrap_or_else(|| "VIvid".into());
            ui.painter().text(egui::pos2(x + 2.0, by - 46.0), egui::Align2::LEFT_CENTER, name, bold(34.0), Color32::WHITE);
        }
        let br = egui::Rect::from_min_size(egui::pos2(x, by), Vec2::new(205.0, 50.0));
        let script_ok = script_root().join(&self.profiles[self.chosen].script).exists();
        let available = script_ok
            && match settings::portable() {
                Some(root) => root.join(r"target\release\vivid.exe").exists(),
                None => Path::new(EMULATOR).exists() || Path::new(FOX_EMULATOR).exists(),
            };
        let playing = settings::RUNNING.load(std::sync::atomic::Ordering::Relaxed);
        let warming = playing && settings::WARMING.load(std::sync::atomic::Ordering::Relaxed);
        let label = if warming {
            match settings::WARM_PCT.load(std::sync::atomic::Ordering::Relaxed) {
                p if p <= 100 => format!("WARMING PIPELINES {p}%"),
                _ => "WARMING PIPELINES…".to_string(),
            }
        } else if playing {
            "RUNNING".to_string()
        } else if available {
            "PLAY".to_string()
        } else {
            "UNAVAILABLE".to_string()
        };
        let size = if warming { 10.5 } else if available && !playing { 14.0 } else { 13.0 };
        let clicked = ui.scope_builder(egui::UiBuilder::new().max_rect(br), |ui| pill_sized(ui, &label, size, available && !playing, 205.0)).inner.clicked();
        if warming {
            // how far, as a bar along the bottom of the button too
            let pct = settings::WARM_PCT.load(std::sync::atomic::Ordering::Relaxed);
            if pct <= 100 {
                let face = br.shrink(5.0);
                let bar = egui::Rect::from_min_max(egui::pos2(face.min.x, face.max.y - 4.0), egui::pos2(face.min.x + face.width() * pct as f32 / 100.0, face.max.y));
                ui.painter().rect_filled(bar, CornerRadius::same(2), Color32::from_rgb(255, 92, 170));
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(2));
        if clicked && available && !playing {
            let p = self.profiles[self.chosen].clone();
            self.run_script(&p.script, &p.args);
        }
        // the three-dot button beside PLAY: the profiles and COPY LOG
        let kb = egui::Rect::from_min_size(egui::pos2(x + 213.0, by), Vec2::new(46.0, 50.0));
        let kresp = ui.scope_builder(egui::UiBuilder::new().max_rect(kb), |ui| pill_sized(ui, "", 14.0, true, 46.0)).inner;
        for dy in [-7.0, 0.0, 7.0] {
            ui.painter().circle_filled(kb.center() + Vec2::new(0.0, dy), 2.2, Color32::from_rgb(24, 24, 26));
        }
        if kresp.clicked() {
            self.menu = !self.menu;
        }
        self.opener = [kb, egui::Rect::NOTHING];
        // this PC, small, under the buttons (the settings in use are in the three-dot menu)
        let sys = self.sys.lock().unwrap().clone();
        let mut lines = Vec::new();
        if let Some(s) = &sys {
            lines.push(s.summary());
        }
        let mut ly = by + 62.0;
        for l in lines {
            let g = ui.painter().layout_no_wrap(l, FontId::proportional(11.0), Color32::from_rgb(215, 212, 208));
            let pp = egui::pos2(x + 2.0, ly);
            ui.painter().rect_filled(egui::Rect::from_min_size(pp, g.size()).expand2(Vec2::new(6.0, 3.0)), CornerRadius::same(4), Color32::from_black_alpha(200));
            ly += g.size().y + 8.0;
            ui.painter().galley(pp, g, Color32::from_rgb(215, 212, 208));
        }
        // the FPS limit, one click away: No limit, 30 (smooth), 60 in turn (SETTINGS > GAME has the rest)
        {
            use game_settings as gs;
            let now = gs::index(&gs::FPS, &self.cfg.game.fps);
            let label = format!("FPS limit: {}", gs::FPS[now].label);
            if let Some(_) = settings::chips(ui, "fps-quick", x + 2.0 + 205.0 + 54.0, ly + 13.0, &[label.as_str()], 1, true) {
                self.cfg.game.fps = gs::FPS[(now + 1) % gs::FPS.len()].key.to_string();
                self.cfg.save();
                self.status = format!("FPS limit: {}. It applies the next time you press PLAY.", gs::FPS[(now + 1) % gs::FPS.len()].label);
            }
        }
        // ---- notes beside the buttons ----
        let ink = Color32::from_rgb(240, 235, 230);
        let nx = x + 276.0;
        let mut hy = by;
        let portable = settings::portable().is_some();
        if portable && game_exe(Path::new(&self.cfg.game_dir)).is_none() {
            hy += wrapped(ui, egui::pos2(nx, hy), "Show VIvid your game folder (the one with game_scarlett_master.exe).", bold(11.5), ORANGE);
            let fb = egui::Rect::from_min_size(egui::pos2(nx - 2.0, hy), Vec2::new(205.0, 50.0));
            if ui.scope_builder(egui::UiBuilder::new().max_rect(fb), |ui| pill_sized(ui, "PICK GAME FOLDER", 12.0, true, 205.0)).inner.clicked() {
                self.pick_game_folder(&ctx);
            }
            hy += 62.0;
        } else if portable {
            let missing = self.missing();
            let running = self.fetch.lock().unwrap().running;
            if running {
                hy += wrapped(ui, egui::pos2(nx, hy), "Getting the files the game needs…", bold(11.5), ink);
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            } else if !missing.is_empty() {
                let names = missing.iter().map(|d| d.name()).collect::<Vec<_>>().join(", ");
                hy += wrapped(ui, egui::pos2(nx, hy), format!("Still needed: {names}."), bold(11.5), ORANGE);
                let db = egui::Rect::from_min_size(egui::pos2(nx - 2.0, hy), Vec2::new(205.0, 50.0));
                if ui.scope_builder(egui::UiBuilder::new().max_rect(db), |ui| pill_sized(ui, "GET THE FILES", 12.0, true, 205.0)).inner.clicked() {
                    if let Some(root) = settings::portable() {
                        setup::fetch_all(root.to_path_buf(), missing, self.fetch.clone(), ctx.clone());
                    }
                }
                hy += 62.0;
            }
            if let Some(s) = &sys {
                if setup::warnings(s).iter().any(|w| w.0 == setup::Level::Unsupported) {
                    hy += wrapped(ui, egui::pos2(nx, hy), "This PC is below what the game needs: SETTINGS > Run setup says why. You can still try.", FontId::proportional(11.0), ORANGE);
                }
            }
        }
        let ended = settings::RUN_ENDED.load(std::sync::atomic::Ordering::Relaxed);
        let code = settings::LAST_EXIT.load(std::sync::atomic::Ordering::Relaxed);
        if ended {
            let msg = if code == 0 {
                "Game closed.".to_string()
            } else {
                format!("The game stopped with an error ({:#010x}). Copy log is in the three-dot menu.", code as u32)
            };
            wrapped(ui, egui::pos2(nx, hy), msg, bold(11.5), if code == 0 { ink } else { ORANGE });
        }
        if self.profile_menu(ui, kb) {
            let ctx = ui.ctx().clone();
            self.copy_report(&ctx);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if settings::WARM_DONE.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.status = "Shaders and pipelines warmed. Press PLAY.".into();
            settings::warm_check(&self.cfg.env, self.warm_check.clone(), ui.ctx().clone());
        }
        // a new build (an install or update): the setup opens only when the port says it needs warming;
        // else it is taken as seen
        if self.fresh_build && !self.setup {
            let answer = self.warm_check.lock().unwrap().clone();
            match answer {
                Some((true, _)) => self.setup = true,
                Some((false, _)) => {
                    self.fresh_build = false;
                    self.cfg.build_seen = settings::build_id();
                    self.cfg.save();
                }
                None => {}
            }
        }
        let full = ui.max_rect();
        let (w, h) = (full.width(), full.height());
        // the sidebar folds to a strip of icons (animated)
        let t = ui.ctx().animate_bool_with_time(egui::Id::new("collapse"), self.collapsed, 0.18);
        let side = 222.0 + (90.0 - 222.0) * t;
        let narrow = t > 0.5;
        let art = egui::Rect::from_min_max(egui::pos2(full.min.x + side, full.min.y), full.max);

        // ---- backdrop: the game's art once its folder is picked, else VIvid's own ----
        ui.painter().rect_filled(full, 0.0, Color32::BLACK);
        ui.painter().rect_filled(art, 0.0, Color32::from_rgb(13, 11, 19));
        match (&self.background, self.setup) {
            (Some(bg), false) => {
                let ts = bg.size_vec2();
                let (pa, ta) = (art.width() / art.height(), ts.x / ts.y);
                let uv = if ta > pa {
                    let k = pa / ta;
                    egui::Rect::from_min_max(egui::pos2(0.5 - k / 2.0, 0.0), egui::pos2(0.5 + k / 2.0, 1.0))
                } else {
                    let k = ta / pa;
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.5 - k / 2.0), egui::pos2(1.0, 0.5 + k / 2.0))
                };
                ui.painter().image(bg.id(), art, uv, Color32::WHITE);
                if self.tab == Tab::Play {
                    // darker where text sits: toward the bottom, the left, and under the tabs
                    shade(ui.painter(), egui::Rect::from_min_max(egui::pos2(art.min.x, art.max.y - 300.0), art.max), Fade::Up, 235);
                    shade(ui.painter(), egui::Rect::from_min_max(art.min, egui::pos2((art.min.x + 520.0).min(art.max.x), art.max.y)), Fade::Right, 150);
                    shade(ui.painter(), egui::Rect::from_min_max(art.min, egui::pos2(art.max.x, art.min.y + 110.0)), Fade::Down, 170);
                }
            }
            _ => {
                // a violet glow from the top and the mark, large and faint, on the right
                let mut m = egui::Mesh::default();
                let (top, bot) = (Color32::from_rgb(34, 26, 52), Color32::from_rgb(13, 11, 19));
                m.colored_vertex(art.left_top(), top);
                m.colored_vertex(art.right_top(), top);
                m.colored_vertex(art.right_bottom(), bot);
                m.colored_vertex(art.left_bottom(), bot);
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                ui.painter().add(egui::Shape::mesh(m));
                let big = h * 0.85;
                let r = egui::Rect::from_center_size(egui::pos2(art.min.x + art.width() * 0.68, h * 0.54), Vec2::splat(big));
                ui.painter().image(self.mark.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::from_white_alpha(if self.setup { 10 } else { 22 }));
            }
        }
        let dim = ui.ctx().animate_bool_with_time(egui::Id::new("dim-art"), self.tab != Tab::Play && !self.setup, 0.2);
        if dim > 0.0 {
            ui.painter().rect_filled(art, 0.0, Color32::from_black_alpha((215.0 * dim) as u8));
        }

        // ---- sidebar: VIvid at the top, the library (one game) under it, the fold button at the bottom ----
        let markw = 28.0;
        let mx = if narrow { side / 2.0 - markw / 2.0 } else { 28.0 };
        let mr = egui::Rect::from_min_size(egui::pos2(mx, 22.0), Vec2::splat(markw));
        ui.painter().image(self.mark.id(), mr, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        if !narrow {
            ui.painter().text(egui::pos2(64.0, 36.0), egui::Align2::LEFT_CENTER, "VIvid", bold(17.0), Color32::WHITE);
            ui.painter().text(egui::pos2(31.0, 129.0), egui::Align2::LEFT_CENTER, "My library", bold(11.5), Color32::WHITE);
        }
        let cy = 163.0;
        let have_game = self.title.is_some();
        let on = !self.setup && self.tab == Tab::Play;
        ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(0.0, cy - 12.0), Vec2::new(3.0, 24.0)), 0.0, if on { ORANGE } else { Color32::from_rgb(70, 66, 80) });
        let ix = if narrow { side / 2.0 } else { 42.0 };
        match &self.game_icon {
            Some(tx) => {
                let sz = tx.size_vec2();
                let r = egui::Rect::from_center_size(egui::pos2(ix, cy), Vec2::new(26.0, 26.0 * sz.y / sz.x));
                ui.painter().image(tx.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                // no game yet: a dashed slot with a plus
                let r = egui::Rect::from_center_size(egui::pos2(ix, cy), Vec2::splat(24.0));
                ui.painter().rect_stroke(r, CornerRadius::same(5), Stroke::new(1.2, Color32::from_rgb(150, 146, 160)), egui::StrokeKind::Inside);
                ui.painter().line_segment([r.center() - Vec2::new(5.0, 0.0), r.center() + Vec2::new(5.0, 0.0)], Stroke::new(1.4, Color32::from_rgb(200, 196, 208)));
                ui.painter().line_segment([r.center() - Vec2::new(0.0, 5.0), r.center() + Vec2::new(0.0, 5.0)], Stroke::new(1.4, Color32::from_rgb(200, 196, 208)));
            }
        }
        if !narrow {
            let name = self.title.clone().unwrap_or_else(|| "Add your game".into());
            let col = if on || !have_game { Color32::WHITE } else { Color32::from_rgb(170, 170, 176) };
            let g = ui.painter().layout(name, FontId::proportional(10.5), col, side - 86.0);
            let gh = g.size().y;
            ui.painter().galley(egui::pos2(70.0, cy - gh / 2.0), g, col);
        }
        let hit = egui::Rect::from_min_size(egui::pos2(0.0, cy - 20.0), Vec2::new(side, 40.0));
        if ui.interact(hit, egui::Id::new("game-row"), egui::Sense::click()).clicked() {
            if have_game {
                self.setup = false;
                self.tab = Tab::Play;
            } else {
                self.setup = true;
            }
            self.menu = false;
        }
        // the fold button: a panel with a divider and an arrow that points the way it will go
        let fx = if narrow { side / 2.0 - 12.0 } else { 31.0 };
        let ic = egui::Rect::from_min_size(egui::pos2(fx, h - 50.0), Vec2::new(24.0, 20.0));
        let fold = ui.interact(ic.expand(8.0), egui::Id::new("fold"), egui::Sense::click());
        if fold.clicked() {
            self.collapsed = !self.collapsed;
            self.menu = false;
        }
        let gc = if fold.hovered() { Color32::WHITE } else { Color32::from_rgb(205, 205, 210) };
        let grey = Stroke::new(1.3, gc);
        ui.painter().rect_stroke(ic, CornerRadius::same(2), grey, egui::StrokeKind::Inside);
        ui.painter().line_segment([egui::pos2(ic.min.x + 8.0, ic.min.y), egui::pos2(ic.min.x + 8.0, ic.max.y)], grey);
        let (tip, back) = if self.collapsed { (15.0, 12.0) } else { (12.0, 15.0) };
        ui.painter().line_segment([egui::pos2(ic.min.x + back, ic.min.y + 6.0), egui::pos2(ic.min.x + tip, ic.center().y)], grey);
        ui.painter().line_segment([egui::pos2(ic.min.x + tip, ic.center().y), egui::pos2(ic.min.x + back, ic.max.y - 6.0)], grey);

        // ---- top bar: the tabs and the window buttons at the right ----
        if !self.setup {
            let tabs = [(Tab::Play, "PLAY", w - 330.0), (Tab::Saves, "SAVES", w - 237.0), (Tab::Settings, "SETTINGS", w - 128.0)];
            let target = tabs.iter().find(|t| t.0 == self.tab).map_or(0.0, |t| t.2);
            let ux = ui.ctx().animate_value_with_time(egui::Id::new("tab-underline"), target, 0.18);
            let uw = ui.painter().layout_no_wrap(tracked(tabs.iter().find(|t| t.0 == self.tab).map_or("", |t| t.1)), bold(12.5), Color32::WHITE).size().x;
            let uw = ui.ctx().animate_value_with_time(egui::Id::new("tab-underline-w"), uw, 0.18);
            ui.painter().rect_filled(egui::Rect::from_center_size(egui::pos2(ux, 62.0), Vec2::new(uw, 2.0)), 1.0, Color32::from_rgb(255, 92, 170));
            for (t, label, x) in tabs {
                let on = self.tab == t;
                let c = if on { Color32::WHITE } else { Color32::from_rgb(222, 214, 226) };
                let pos = egui::pos2(x, 49.0);
                let galley = ui.painter().layout_no_wrap(tracked(label), bold(12.5), c);
                let r = egui::Rect::from_center_size(pos, galley.size() + Vec2::new(16.0, 14.0));
                let resp = ui.interact(r, egui::Id::new(label), egui::Sense::click());
                ui.painter().text(pos + Vec2::new(0.8, 0.8), egui::Align2::CENTER_CENTER, tracked(label), bold(12.5), Color32::from_black_alpha(90));
                ui.painter().text(pos, egui::Align2::CENTER_CENTER, tracked(label), bold(12.5), c);
                if resp.clicked() {
                    self.tab = t;
                    self.menu = false;
                }
            }
        }
        self.controls(ui, w);

        // ---- content ----
        if self.setup {
            self.setup_page(ui, side, w, h);
        } else {
            match self.tab {
                Tab::Play => self.play_page(ui, side, h),
                Tab::Saves => self.saves_page(ui, full, side),
                Tab::Settings => self.settings_content(ui, full, side),
            }
        }
        if !self.status.is_empty() {
            let sg = ui.painter().layout_no_wrap(self.status.clone(), FontId::proportional(11.5), Color32::WHITE);
            let sr = egui::Rect::from_min_size(egui::pos2(side + 46.0, h - 22.0 - sg.size().y / 2.0), sg.size()).expand2(Vec2::new(7.0, 4.0));
            ui.painter().rect_filled(sr, CornerRadius::same(5), Color32::from_black_alpha(225));
            ui.painter().text(egui::pos2(side + 46.0, h - 22.0), egui::Align2::LEFT_CENTER, &self.status, FontId::proportional(11.5), Color32::from_rgb(240, 235, 230));
        }
    }
}

/// The window's (and taskbar's) icon: always VIvid's own mark, never the game's.
fn window_icon() -> Option<egui::IconData> {
    Some(egui::IconData { rgba: vivid_icon::rgba(256), width: 256, height: 256 })
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1024.0, 590.0])
        .with_min_inner_size([820.0, 560.0])
        .with_decorations(false)
        .with_title("VIvid");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    // `--make-reference`: hash this PC's game folder into reference.txt (built into the next launcher)
    if std::env::args().any(|a| a == "--make-reference") {
        settings::make_reference(Path::new(&Config::load().game_dir));
        return Ok(());
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("VIvid", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

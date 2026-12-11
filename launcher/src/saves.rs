// SAVES: copies of the game's saves, made by the launcher, and putting one back.
//
// The port keeps each save container as `<saves>\<user>\<config>\<container>\v<N>`, where only the newest
// committed version (`v<N>`) counts and a new save writes `v<N+1>` and drops the older one. So the game
// itself keeps no history: one bad save (or a save over the wrong slot) is all there is. A backup here is
// a folder `<home>\save-backups\<title>\<local date and time>` holding the newest version of every
// container, plus `backup.txt` (what made it, and the version of each container).
//
// A committed version is never written again, only removed once a newer one lands, so copying it while
// the game runs is safe: at worst the copy finds it gone, gives up, and the next round tries again. The
// port lets a version a reader holds stay until a later save.
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// Newest backups always kept.
pub const KEEP_NEWEST: usize = 30;
/// Older than those: the newest of each day for this many days.
pub const KEEP_DAYS: u64 = 60;
/// While the game runs, a backup at most this often (when the saves changed).
pub const EVERY: Duration = Duration::from_secs(10 * 60);
const INFO: &str = "backup.txt";

/// One backup on disk.
#[derive(Clone, Debug)]
pub struct Backup {
    pub dir: PathBuf,
    /// When it was made (the folder's own record of it).
    pub when: SystemTime,
    /// What made it: automatic, manual, before a restore.
    pub label: String,
    /// The containers and their versions, one `path vN` per line: the same as the saves' now means
    /// nothing changed since.
    pub state: String,
    pub bytes: u64,
    pub containers: usize,
}

#[derive(Default)]
pub struct State {
    /// Newest first.
    pub list: Vec<Backup>,
    /// The last thing done, for the page.
    pub message: String,
    /// A backup or restore is under way.
    pub busy: bool,
    /// Where the saves are, once found.
    pub saves: Option<PathBuf>,
}

pub type Shared = Arc<Mutex<State>>;

/// Backups on or off (SAVES > Automatic backups), read by the background round.
pub static AUTO: AtomicBool = AtomicBool::new(true);
/// One backup or restore at a time.
static WORK: Mutex<()> = Mutex::new(());

/// The port's data folder: `VICTORY_HOME` from the launcher's own environment pairs, else the port's default.
pub fn home(env: &str) -> PathBuf {
    env.split_whitespace()
        .find_map(|w| w.split_once('=').filter(|(k, _)| k.eq_ignore_ascii_case("VICTORY_HOME")).map(|(_, v)| PathBuf::from(v)))
        .unwrap_or_else(crate::card::victory_home)
}

/// The game's saves folder under `home` (`data\<title>\saves`), the most recently saved one if several.
pub fn saves_dir(home: &Path) -> Option<PathBuf> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for e in std::fs::read_dir(home.join("data")).ok()?.flatten() {
        let s = e.path().join("saves");
        if s.is_dir() {
            let t = newest_change(&s).unwrap_or(SystemTime::UNIX_EPOCH);
            if best.as_ref().is_none_or(|b| t > b.0) {
                best = Some((t, s));
            }
        }
    }
    best.map(|b| b.1)
}

fn newest_change(dir: &Path) -> Option<SystemTime> {
    let mut t = std::fs::metadata(dir).and_then(|m| m.modified()).ok();
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        if e.file_type().is_ok_and(|f| f.is_dir()) {
            t = t.max(newest_change(&e.path()));
        }
    }
    t
}

fn backups_root(home: &Path, saves: &Path) -> PathBuf {
    let title = saves.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    home.join("save-backups").join(title)
}

/// `v<N>`'s N.
fn version(name: &str) -> Option<u64> {
    name.strip_prefix('v').filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| d.parse().ok())
}

/// Every container under `saves` (folders holding `v<N>` folders) with its newest committed version
/// that has a manifest, as (path relative to `saves`, N), sorted.
pub fn snapshot(saves: &Path) -> Vec<(PathBuf, u64)> {
    fn walk(saves: &Path, dir: &Path, depth: u32, out: &mut Vec<(PathBuf, u64)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut newest: Option<u64> = None;
        let mut subs = Vec::new();
        for e in rd.flatten() {
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            match version(&name) {
                Some(n) if e.path().join("manifest").is_file() => newest = newest.max(Some(n)),
                Some(_) => {}
                // a deleted container (`.gone`) or an unfinished version (`.new`) is not a save
                None if !name.contains('.') && depth < 4 => subs.push(e.path()),
                None => {}
            }
        }
        if let Some(n) = newest {
            if let Ok(rel) = dir.strip_prefix(saves) {
                out.push((rel.to_path_buf(), n));
            }
            return;
        }
        for s in subs {
            walk(saves, &s, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(saves, saves, 0, &mut out);
    out.sort();
    out
}

fn state_text(snap: &[(PathBuf, u64)]) -> String {
    snap.iter().map(|(p, n)| format!("{} v{n}\n", p.to_string_lossy())).collect()
}

/// The backups of these saves, newest first.
pub fn list(home: &Path, saves: &Path) -> Vec<Backup> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(backups_root(home, saves)) else { return out };
    for e in rd.flatten() {
        let dir = e.path();
        let Ok(text) = std::fs::read_to_string(dir.join(INFO)) else { continue };
        let mut b = Backup { dir: dir.clone(), when: SystemTime::UNIX_EPOCH, label: String::new(), state: String::new(), bytes: 0, containers: 0 };
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("made = ") {
                b.when = SystemTime::UNIX_EPOCH + Duration::from_secs(v.trim().parse().unwrap_or(0));
            } else if let Some(v) = line.strip_prefix("label = ") {
                b.label = v.trim().into();
            } else if let Some(v) = line.strip_prefix("container = ") {
                b.state.push_str(v.trim());
                b.state.push('\n');
                b.containers += 1;
            } else if let Some(v) = line.strip_prefix("bytes = ") {
                b.bytes = v.trim().parse().unwrap_or(0);
            }
        }
        out.push(b);
    }
    out.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| b.dir.cmp(&a.dir)));
    out
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<u64> {
    std::fs::create_dir_all(to)?;
    let mut bytes = 0;
    for e in std::fs::read_dir(from)?.flatten() {
        let dest = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            bytes += copy_tree(&e.path(), &dest)?;
        } else {
            bytes += std::fs::copy(e.path(), &dest)?;
        }
    }
    Ok(bytes)
}

/// Backs up the saves as they are now. `None` when nothing changed since the newest backup (or there are
/// no saves), so a round with nothing new leaves nothing.
pub fn backup(home: &Path, saves: &Path, label: &str) -> Result<Option<Backup>, String> {
    let _work = WORK.lock().unwrap_or_else(|e| e.into_inner());
    let snap = snapshot(saves);
    if snap.is_empty() {
        return Ok(None);
    }
    let state = state_text(&snap);
    if list(home, saves).first().is_some_and(|b| b.state == state) {
        return Ok(None);
    }
    let now = SystemTime::now();
    let root = backups_root(home, saves);
    let mut name = local_stamp(now);
    let mut i = 2;
    while root.join(&name).exists() {
        name = format!("{} ({i})", local_stamp(now));
        i += 1;
    }
    let dir = root.join(&name);
    let partial = root.join(format!("{name}.partial"));
    let _ = std::fs::remove_dir_all(&partial);
    let mut bytes = 0;
    for (rel, n) in &snap {
        let v = format!("v{n}");
        match copy_tree(&saves.join(rel).join(&v), &partial.join(rel).join(&v)) {
            Ok(b) => bytes += b,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&partial);
                return Err(format!("The game saved during the copy ({e}); trying again shortly"));
            }
        }
    }
    let secs = now.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut info = format!("made = {secs}\nlabel = {label}\nbytes = {bytes}\n");
    for (rel, n) in &snap {
        info.push_str(&format!("container = {} v{n}\n", rel.to_string_lossy()));
    }
    std::fs::write(partial.join(INFO), info).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, &dir).map_err(|e| e.to_string())?;
    prune(home, saves);
    Ok(list(home, saves).into_iter().find(|b| b.dir == dir))
}

/// Which of `list` (newest first) to remove: none of the newest [`KEEP_NEWEST`]; past those, the newest of
/// each day stays for [`KEEP_DAYS`] days, the rest go.
pub fn to_prune(list: &[Backup], now: SystemTime) -> Vec<PathBuf> {
    let mut days_seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (i, b) in list.iter().enumerate() {
        let day = local_day(b.when);
        let first_of_day = days_seen.insert(day);
        if i < KEEP_NEWEST {
            continue;
        }
        let age = now.duration_since(b.when).unwrap_or_default();
        if !(first_of_day && age < Duration::from_secs(KEEP_DAYS * 86_400)) {
            out.push(b.dir.clone());
        }
    }
    out
}

fn prune(home: &Path, saves: &Path) {
    for dir in to_prune(&list(home, saves), SystemTime::now()) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Puts `b` back as the game's saves. The game must be closed. The saves as they are now are backed up
/// first (unless the newest backup already holds them), and swapped in whole: a failure part way leaves
/// the saves as they were.
pub fn restore(home: &Path, saves: &Path, b: &Backup) -> Result<(), String> {
    if crate::saves::game_running() {
        return Err("Close the game first".into());
    }
    backup(home, saves, "Before a restore")?;
    let _work = WORK.lock().unwrap_or_else(|e| e.into_inner());
    let parent = saves.parent().ok_or("no saves folder")?;
    let fresh = parent.join("saves.restoring");
    let old = parent.join("saves.replaced");
    let _ = std::fs::remove_dir_all(&fresh);
    let _ = std::fs::remove_dir_all(&old);
    copy_tree(&b.dir, &fresh).map_err(|e| format!("Could not copy the backup: {e}"))?;
    let _ = std::fs::remove_file(fresh.join(INFO));
    std::fs::rename(saves, &old).map_err(|e| format!("Could not move the saves aside (is a file open?): {e}"))?;
    if let Err(e) = std::fs::rename(&fresh, saves) {
        let _ = std::fs::rename(&old, saves);
        return Err(format!("Could not put the backup in place: {e}"));
    }
    // the saves that were there are in the backup made above
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Whether the game (the port's `vivid.exe`, not this launcher, `VIvid.exe`) runs.
pub fn game_running() -> bool {
    use std::os::windows::process::CommandExt;
    if crate::settings::RUNNING.load(Ordering::Relaxed) {
        return true;
    }
    std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.starts_with("\"vivid.exe\"") || l.starts_with("\"victory.exe\"")))
        .unwrap_or(false)
}

fn refresh(home: &Path, out: &Shared) {
    let saves = saves_dir(home);
    let list = saves.as_deref().map(|s| list(home, s)).unwrap_or_default();
    let mut st = out.lock().unwrap();
    st.saves = saves;
    st.list = list;
}

/// The background round: every 30 seconds, a backup when the saves changed and either the game is closed
/// (so right after it closes) or the newest backup is [`EVERY`] old.
pub fn start(env: String, out: Shared, ctx: egui::Context) {
    std::thread::spawn(move || {
        let home = home(&env);
        loop {
            refresh(&home, &out);
            ctx.request_repaint();
            if AUTO.load(Ordering::Relaxed) {
                if let Some(saves) = saves_dir(&home) {
                    let due = list(&home, &saves).first().is_none_or(|b| SystemTime::now().duration_since(b.when).unwrap_or_default() >= EVERY);
                    if due || !game_running() {
                        match backup(&home, &saves, "Automatic") {
                            Ok(Some(_)) => {
                                refresh(&home, &out);
                                out.lock().unwrap().message = format!("Saves backed up at {}", clock(SystemTime::now()));
                                ctx.request_repaint();
                            }
                            Ok(None) => {}
                            Err(e) => out.lock().unwrap().message = e,
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(30));
        }
    });
}

/// BACK UP NOW and RESTORE run here, off the window's thread.
pub fn run(env: String, out: Shared, ctx: egui::Context, restore_from: Option<Backup>) {
    out.lock().unwrap().busy = true;
    std::thread::spawn(move || {
        let home = home(&env);
        let msg = match saves_dir(&home) {
            None => "No saves yet: play once and save".to_string(),
            Some(saves) => match &restore_from {
                Some(b) => match restore(&home, &saves, b) {
                    Ok(()) => format!("Restored the backup from {}. The saves before it were backed up", describe_time(b.when)),
                    Err(e) => e,
                },
                None => match backup(&home, &saves, "Manual") {
                    Ok(Some(_)) => "Backed up".into(),
                    Ok(None) => "Nothing changed since the newest backup".into(),
                    Err(e) => e,
                },
            },
        };
        refresh(&home, &out);
        let mut st = out.lock().unwrap();
        st.message = msg;
        st.busy = false;
        ctx.request_repaint();
    });
}

// ---- local time (Windows' own time zone rules) ----

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct SystemTimeParts {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millis: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn FileTimeToSystemTime(ft: *const u64, st: *mut SystemTimeParts) -> i32;
    fn SystemTimeToTzSpecificLocalTime(tz: *const std::ffi::c_void, utc: *const SystemTimeParts, local: *mut SystemTimeParts) -> i32;
}

fn local(t: SystemTime) -> SystemTimeParts {
    let since = t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    // FILETIME: 100 ns since 1601
    let ft: u64 = (since.as_secs() + 11_644_473_600) * 10_000_000 + u64::from(since.subsec_nanos() / 100);
    let (mut utc, mut loc) = (SystemTimeParts::default(), SystemTimeParts::default());
    // SAFETY: plain conversions between stack values.
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut loc) == 0 {
            return utc;
        }
    }
    loc
}

fn local_stamp(t: SystemTime) -> String {
    let l = local(t);
    format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", l.year, l.month, l.day, l.hour, l.minute, l.second)
}

fn local_day(t: SystemTime) -> (u16, u16, u16) {
    let l = local(t);
    (l.year, l.month, l.day)
}

/// "1:27 AM"
pub fn clock(t: SystemTime) -> String {
    let l = local(t);
    let h12 = match l.hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{h12}:{:02} {}", l.minute, if l.hour < 12 { "AM" } else { "PM" })
}

/// "Today, 1:27 AM", "Yesterday, 11:02 PM", "Tue 8 Dec, 4:15 PM"
pub fn describe_time(t: SystemTime) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let now = SystemTime::now();
    let day = local_day(t);
    let when = if day == local_day(now) {
        "Today".to_string()
    } else if day == local_day(now - Duration::from_secs(86_400)) {
        "Yesterday".to_string()
    } else {
        let l = local(t);
        format!("{} {} {}", DAYS[usize::from(l.weekday % 7)], l.day, MONTHS[usize::from(l.month.clamp(1, 12) - 1)])
    };
    format!("{when}, {}", clock(t))
}

/// "312 KB", "1.4 MB"
pub fn size(bytes: u64) -> String {
    if bytes < 1 << 20 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{:.1} MB", bytes as f64 / f64::from(1 << 20))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vivid-saves-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn save(saves: &Path, container: &str, n: u64, data: &[u8]) {
        let v = saves.join(r"0009000000000001\cfg").join(container).join(format!("v{n}"));
        std::fs::create_dir_all(&v).unwrap();
        std::fs::write(v.join("0"), data).unwrap();
        std::fs::write(v.join("manifest"), b"m").unwrap();
    }

    /// A backup holds the newest version of each container; nothing new makes none; a restore puts it back
    /// (and backs up what it replaces first).
    #[test]
    fn backup_and_restore() {
        let home = tmp("home");
        let saves = home.join(r"data\TITLE\saves");
        save(&saves, "Story", 7, b"seven");
        save(&saves, "Settings", 2, b"two");
        // an unfinished version and a deleted container are not saves
        std::fs::create_dir_all(saves.join(r"0009000000000001\cfg\Story\v8.new")).unwrap();
        std::fs::create_dir_all(saves.join(r"0009000000000001\cfg\Old.gone\v1")).unwrap();
        assert_eq!(saves_dir(&home).as_deref(), Some(saves.as_path()));
        assert_eq!(snapshot(&saves).len(), 2);

        let first = backup(&home, &saves, "Manual").unwrap().expect("a backup");
        assert_eq!(first.containers, 2);
        assert!(backup(&home, &saves, "Automatic").unwrap().is_none(), "nothing changed");

        // the game saves again: v7 goes, v8 comes
        std::fs::remove_dir_all(saves.join(r"0009000000000001\cfg\Story\v7")).unwrap();
        save(&saves, "Story", 8, b"eight");
        std::thread::sleep(Duration::from_millis(1100));
        assert!(backup(&home, &saves, "Automatic").unwrap().is_some());
        assert_eq!(list(&home, &saves).len(), 2);

        restore(&home, &saves, &first).unwrap();
        let story = saves.join(r"0009000000000001\cfg\Story");
        assert_eq!(std::fs::read(story.join(r"v7\0")).unwrap(), b"seven");
        assert!(!story.join("v8").exists());
        assert!(!saves.join("backup.txt").exists());
        // v8 is in the newest backup: no new one before the restore was needed
        assert_eq!(list(&home, &saves).len(), 2);
        let _ = std::fs::remove_dir_all(&home);
    }

    /// The newest 30 stay; older ones keep one a day for 60 days.
    #[test]
    fn pruning_keeps_the_newest_and_one_a_day() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000_000);
        let hour = Duration::from_secs(3600);
        // 100 backups, one an hour: ~4 days
        let list: Vec<Backup> = (0..100u32)
            .map(|i| Backup { dir: PathBuf::from(format!("b{i}")), when: now - hour * i, label: String::new(), state: String::new(), bytes: 0, containers: 0 })
            .collect();
        let gone = to_prune(&list, now);
        let kept: Vec<_> = list.iter().filter(|b| !gone.contains(&b.dir)).collect();
        assert!(kept.len() >= KEEP_NEWEST && kept.len() <= KEEP_NEWEST + 5, "{}", kept.len());
        // a 90-day-old one goes even as a day's newest
        let old = vec![Backup { dir: "old".into(), when: now - Duration::from_secs(90 * 86_400), ..list[0].clone() }];
        let mut long = list[..KEEP_NEWEST].to_vec();
        long.extend(old);
        assert_eq!(to_prune(&long, now), [PathBuf::from("old")]);
    }
}

// ---- the SAVES page ----

impl crate::App {
    /// SAVES: automatic backups (on or off), BACK UP NOW and the folder, then every backup with RESTORE.
    pub fn saves_page(&mut self, ui: &mut egui::Ui, full: egui::Rect, side: f32) {
        use crate::settings::{ghost, short, tick};
        use eframe::egui::{Color32, FontId, Vec2};
        let (x0, x1) = (full.min.x + side + 56.0, full.max.x - 56.0);
        let ctx = ui.ctx().clone();
        let (list, message, busy, saves) = {
            let st = self.saves.lock().unwrap();
            (st.list.clone(), st.message.clone(), st.busy, st.saves.clone())
        };
        let playing = crate::settings::RUNNING.load(Ordering::Relaxed);
        let step = 44.0;
        let mut y = 84.0;

        self.row(
            ui,
            x0,
            x1,
            y,
            "Back up saves automatically",
            &format!("While you play (every {} minutes) and when the game closes. Keeps the newest {KEEP_NEWEST}, then one a day for {KEEP_DAYS} days", EVERY.as_secs() / 60),
        );
        if tick(ui, x1, y + 22.0, self.cfg.auto_backup, true) {
            self.cfg.auto_backup = !self.cfg.auto_backup;
            AUTO.store(self.cfg.auto_backup, Ordering::Relaxed);
            self.cfg.save();
        }
        y += step;

        let root = home(&self.cfg.env).join("save-backups");
        let where_ = match &saves {
            Some(_) => format!("{} backup{} in {}", list.len(), if list.len() == 1 { "" } else { "s" }, short(&root.to_string_lossy(), 56)),
            None => "No saves yet: they appear once the game has saved".into(),
        };
        self.row(ui, x0, x1, y, "Backups", &where_);
        let (left, now) = ghost(ui, x1, y + 22.0, "BACK UP NOW", !busy && saves.is_some());
        if ghost(ui, left - 10.0, y + 22.0, "OPEN FOLDER", saves.is_some()).1 {
            let _ = std::fs::create_dir_all(&root);
            let _ = std::process::Command::new("explorer.exe").arg(&root).spawn();
        }
        if now {
            run(self.cfg.env.clone(), self.saves.clone(), ctx.clone(), None);
        }
        y += step + 10.0;

        // the backups, newest first, in a list that scrolls
        let area = egui::Rect::from_min_max(egui::pos2(x0, y), egui::pos2(x1, full.max.y - 44.0));
        let mut restore_from = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if list.is_empty() {
                    ui.label(egui::RichText::new("No backups yet.").color(Color32::from_rgb(150, 150, 158)));
                }
                for (i, b) in list.iter().enumerate() {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(area.width() - 14.0, step), egui::Sense::hover());
                    let (rx0, rx1, ry) = (r.min.x, r.max.x, r.min.y);
                    let newest = if i == 0 { " · newest" } else { "" };
                    let desc = format!("{}{newest} · {} saves · {}", b.label, b.containers, size(b.bytes));
                    if self.confirm_restore.as_ref() == Some(&b.dir) {
                        self.row(ui, rx0, rx1, ry, &describe_time(b.when), "Restore this backup? Your saves as they are now are backed up first");
                        let (left, yes) = ghost(ui, rx1, ry + 22.0, "CONFIRM", !busy && !playing);
                        let (_, no) = ghost(ui, left - 10.0, ry + 22.0, "CANCEL", true);
                        if yes {
                            restore_from = Some(b.clone());
                            self.confirm_restore = None;
                        } else if no {
                            self.confirm_restore = None;
                        }
                    } else {
                        self.row(ui, rx0, rx1, ry, &describe_time(b.when), &desc);
                        if ghost(ui, rx1, ry + 22.0, "RESTORE", !busy && !playing).1 {
                            self.confirm_restore = Some(b.dir.clone());
                        }
                    }
                }
            });
        });
        if let Some(b) = restore_from {
            run(self.cfg.env.clone(), self.saves.clone(), ctx.clone(), Some(b));
        }

        let foot = if playing {
            "Close the game to restore a backup. Backups keep being made while it runs.".to_string()
        } else if !message.is_empty() {
            message
        } else {
            "A restore replaces the game's saves with the backup's; the saves it replaces are backed up first.".into()
        };
        ui.painter().text(egui::pos2(x0, full.max.y - 26.0), egui::Align2::LEFT_CENTER, foot, FontId::proportional(11.0), Color32::from_rgb(235, 225, 240));
        if busy {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

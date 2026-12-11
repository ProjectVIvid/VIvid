// UPDATE (game settings): brings the port to the newest VIvid release, then restarts the launcher.
//
// Two kinds of install:
// - a release zip (no .git): the newest release's zip is downloaded from GitHub, unpacked over this folder
//   (nvidia-sdk, the logs and the saves are not in the zip, so they stay), and the launcher started again;
// - a source checkout (.git, with git and cargo): fast-forward pull, the port and the launcher rebuilt, the
//   launcher started again.
// Nothing is downloaded or built until the player presses the button.
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const NO_WINDOW: u32 = 0x0800_0000;
const REPO: &str = "ProjectVIvid/VIvid";
/// The release this launcher ships in. Set when a release is made.
pub const RELEASE: &str = "v0.3-vivid";

#[derive(Clone, Default)]
pub struct State {
    /// one line for the settings row
    pub line: String,
    /// a newer version is there and the button may start the update
    pub newer: Option<String>,
    pub busy: bool,
}

pub type Shared = Arc<Mutex<State>>;

fn set(s: &Shared, ctx: &eframe::egui::Context, f: impl FnOnce(&mut State)) {
    f(&mut s.lock().unwrap());
    ctx.request_repaint();
}

fn run(dir: &Path, prog: &str, args: &[&str]) -> Option<std::process::Output> {
    Command::new(prog).args(args).current_dir(dir).creation_flags(NO_WINDOW).output().ok()
}

fn out(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// The numbers of a tag: "v0.2-test" is [0, 2].
fn numbers(tag: &str) -> Vec<u32> {
    tag.trim_start_matches(['v', 'V']).split(['.', '-']).map_while(|p| p.parse().ok()).collect()
}

/// Whether release `tag` is newer than `have` (an older or equal one is never offered).
fn newer(tag: &str, have: &str) -> bool {
    numbers(tag) > numbers(have)
}

/// Puts VIvid in the Start menu (Windows search finds it there), pointing at this exe; done again when the
/// folder was moved. A shortcut that already points here is left alone.
pub fn start_menu(game_dir: PathBuf) {
    std::thread::spawn(move || {
        let Ok(me) = std::env::current_exe() else { return };
        let Some(dir) = me.parent() else { return };
        let q = |p: &Path| p.display().to_string().replace('\'', "''");
        // its icon: VIvid's own, the one inside this exe (never the game's)
        let _ = &game_dir;
        let icon = format!("$k.IconLocation = '{},0'; ", q(&me));
        let ps = format!(
            "$l = Join-Path ([Environment]::GetFolderPath('Programs')) 'VIvid.lnk'; $s = New-Object -ComObject WScript.Shell; \
             if (Test-Path $l) {{ $t = $s.CreateShortcut($l).TargetPath; if ($t -and $t -ne '{me}' -and (Test-Path $t)) {{ exit }} }}; \
             $k = $s.CreateShortcut($l); $k.TargetPath = '{me}'; $k.WorkingDirectory = '{dir}'; \
             $k.Description = 'VIvid launcher'; {icon}$k.Save()",
            me = q(&me),
            dir = q(dir)
        );
        let _ = Command::new("powershell.exe").args(["-NoProfile", "-Command", &ps]).creation_flags(NO_WINDOW).status();
    });
}

/// %LOCALAPPDATA%\VIvid\icon.ico from the game's logo (xbs_logo_480.png, else xbs_logo_150.png).
fn make_icon(game_dir: &Path) -> Option<PathBuf> {
    let src = [game_dir.join("xbs_logo_480.png"), game_dir.join("xbs_logo_150.png")].into_iter().find(|p| p.exists())?;
    let img = image::open(src).ok()?;
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("VIvid");
    std::fs::create_dir_all(&dir).ok()?;
    // One icon file with the sizes Windows asks for (16 to 256), each a PNG inside: with a single 256 px image
    // the Start menu and search drew a blank page.
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut pngs = Vec::new();
    for s in sizes {
        let mut buf = std::io::Cursor::new(Vec::new());
        img.resize_exact(s, s, image::imageops::FilterType::Lanczos3).to_rgba8().write_to(&mut buf, image::ImageFormat::Png).ok()?;
        pngs.push(buf.into_inner());
    }
    let mut ico: Vec<u8> = vec![0, 0, 1, 0];
    ico.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (s, png) in sizes.iter().zip(&pngs) {
        let b = if *s >= 256 { 0 } else { *s as u8 };
        ico.extend_from_slice(&[b, b, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &pngs {
        ico.extend_from_slice(png);
    }
    // a new name each time it changes, so Windows' icon cache does not keep the old (blank) one
    let out = dir.join(format!("icon-{}.ico", ico.len()));
    if !out.exists() {
        std::fs::write(&out, &ico).ok()?;
    }
    Some(out)
}

fn is_source(root: &Path) -> bool {
    root.join(".git").exists()
}

/// What a source checkout updates from: its branch's upstream, else main on the remote that points at
/// LNX-victory (origin in a plain clone).
fn upstream(root: &Path) -> Option<String> {
    if let Some(u) = run(root, "git", &["rev-parse", "--abbrev-ref", "@{u}"]).filter(|o| o.status.success()).map(|o| out(&o)) {
        if !u.is_empty() {
            return Some(u);
        }
    }
    let remotes = run(root, "git", &["remote", "-v"]).map(|o| out(&o)).unwrap_or_default();
    remotes
        .lines()
        .find(|l| l.contains(REPO))
        .and_then(|l| l.split_whitespace().next())
        .map(|r| format!("{r}/main"))
}

/// The newest release: its tag, and its zip's URL, size and SHA-256.
#[derive(Clone, Debug, PartialEq)]
struct Release {
    tag: String,
    url: String,
    size: u64,
    /// GitHub's own digest of the asset, else the `.sha256` file published beside the zip (CI writes one)
    sha256: Option<String>,
}

/// A string field's value: `"key": "value"`, the first one in `from`.
fn str_field(key: &str, from: &str) -> Option<String> {
    let at = from.find(&format!("\"{key}\""))?;
    let rest = &from[at + key.len() + 2..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

/// A number field's value: `"key": 123`, the first one in `from`.
fn num_field(key: &str, from: &str) -> Option<u64> {
    let at = from.find(&format!("\"{key}\""))?;
    let rest = from[at + key.len() + 2..].trim_start().strip_prefix(':')?.trim_start();
    rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())].parse().ok()
}

/// 64 hex digits, lower case, from a digest ("sha256:...") or a checksum file ("<hex>  name").
fn hex64(s: &str) -> Option<String> {
    let s = s.trim().trim_start_matches("sha256:");
    let h: String = s.chars().take_while(char::is_ascii_hexdigit).collect();
    (h.len() == 64).then(|| h.to_ascii_lowercase())
}

/// The release from GitHub's answer: each asset's fields come before its `browser_download_url`, after
/// the one before it.
fn parse_release(j: &str) -> Option<(Release, Option<String>)> {
    let tag = str_field("tag_name", j)?;
    let mut zip: Option<Release> = None;
    let mut sum_url = None;
    let mut from = 0;
    while let Some(at) = j[from..].find("\"browser_download_url\"") {
        let at = from + at;
        let seg = &j[from..at];
        let url = str_field("browser_download_url", &j[at..])?;
        if url.ends_with(".zip") && zip.is_none() {
            let sha256 = str_field("digest", seg).and_then(|d| hex64(&d));
            zip = Some(Release { tag: tag.clone(), url: url.clone(), size: num_field("size", seg).unwrap_or(0), sha256 });
        } else if url.ends_with(".zip.sha256") {
            sum_url = Some(url.clone());
        }
        from = at + 22;
    }
    Some((zip?, sum_url))
}

fn curl_text(url: &str) -> Option<String> {
    let o = Command::new("curl.exe").args(["-s", "-L", "-f", "-H", "User-Agent: VIvid-launcher", url]).creation_flags(NO_WINDOW).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The newest release on GitHub (through curl, part of Windows 10 and 11).
fn latest() -> Option<Release> {
    let j = curl_text(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?;
    let (mut r, sum_url) = parse_release(&j)?;
    if r.sha256.is_none() {
        r.sha256 = sum_url.and_then(|u| curl_text(&u)).and_then(|t| hex64(&t));
    }
    Some(r)
}

/// The SHA-256 of a file, lower-case hex.
fn file_sha256(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn mb(b: u64) -> String {
    format!("{:.0}", b as f64 / 1_048_576.0)
}

/// Looks for a newer version (no download). Source checkouts compare with the remote branch.
pub fn check(root: PathBuf, s: Shared, ctx: eframe::egui::Context) {
    std::thread::spawn(move || {
        set(&s, &ctx, |st| st.line = "Looking for a newer version…".into());
        if is_source(&root) {
            let Some(target) = upstream(&root) else {
                return set(&s, &ctx, |st| st.line = "No GitHub remote of VIvid in this folder: no update".into());
            };
            let remote = target.split('/').next().unwrap_or("origin").to_string();
            if !run(&root, "git", &["fetch", "--quiet", &remote]).is_some_and(|o| o.status.success()) {
                return set(&s, &ctx, |st| st.line = "Could not reach GitHub (offline?)".into());
            }
            let n: u32 = run(&root, "git", &["rev-list", "--count", &format!("HEAD..{target}")]).map(|o| out(&o).parse().unwrap_or(0)).unwrap_or(0);
            return set(&s, &ctx, |st| {
                if n == 0 {
                    st.line = format!("Up to date with {target}");
                    st.newer = None;
                } else {
                    st.line = format!("{n} new commits on {target}: UPDATE pulls them and rebuilds (needs Rust)");
                    st.newer = Some(format!("{n} commits"));
                }
            });
        }
        match latest() {
            None => set(&s, &ctx, |st| st.line = "Could not reach GitHub (offline?)".into()),
            Some(r) if !newer(&r.tag, RELEASE) => set(&s, &ctx, |st| {
                st.line = format!("Up to date ({RELEASE})");
                st.newer = None;
            }),
            Some(r) => set(&s, &ctx, |st| {
                let size = if r.size > 0 { format!(" ({} MB)", mb(r.size)) } else { String::new() };
                st.line = format!("You have {RELEASE}. {}{size} is out: UPDATE downloads it, checks it and restarts the launcher", r.tag);
                st.newer = Some(r.tag);
            }),
        }
    });
}

fn game_running() -> bool {
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq vivid.exe", "/NH"])
        .creation_flags(NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("vivid.exe"))
        .unwrap_or(false)
}

/// A PowerShell script, started on its own: waits for this launcher to close, then does `body` and starts the
/// launcher again. Its window stays open on an error, so the player sees what went wrong.
fn after_exit(root: &Path, body: &str) -> std::io::Result<()> {
    let me = std::env::current_exe()?;
    let script = std::env::temp_dir().join("vivid-update.ps1");
    let text = format!(
        "$ErrorActionPreference = 'Stop'\n\
         Write-Host 'VIvid update: waiting for the launcher to close...'\n\
         Wait-Process -Id {pid} -ErrorAction SilentlyContinue\n\
         Set-Location -LiteralPath '{root}'\n\
         try {{\n{body}\n}} catch {{ Write-Host \"Update failed: $_\"; Read-Host 'Press Enter to close'; exit 1 }}\n\
         Start-Process -FilePath '{me}' -WorkingDirectory '{root}'\n",
        pid = std::process::id(),
        root = root.display().to_string().replace('\'', "''"),
        me = me.display().to_string().replace('\'', "''"),
    );
    std::fs::write(&script, text)?;
    Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .creation_flags(0x0000_0010)
        .spawn()?;
    Ok(())
}

/// UPDATE: does the update, then closes the launcher (the helper script starts it again).
pub fn start(root: PathBuf, s: Shared, ctx: eframe::egui::Context) {
    if game_running() {
        return set(&s, &ctx, |st| st.line = "Close the game first, then press UPDATE".into());
    }
    set(&s, &ctx, |st| st.busy = true);
    std::thread::spawn(move || {
        let fail = |m: String| set(&s, &ctx, |st| {
            st.line = m;
            st.busy = false;
        });
        if is_source(&root) {
            set(&s, &ctx, |st| st.line = "Pulling the newest source…".into());
            let Some(target) = upstream(&root) else { return fail("No GitHub remote of VIvid in this folder".into()) };
            if !run(&root, "git", &["merge", "--ff-only", &target]).is_some_and(|o| o.status.success()) {
                return fail("Pull failed (local changes, or the history moved). Nothing was changed".into());
            }
            set(&s, &ctx, |st| st.line = "Building the port (a few minutes, more the first time)…".into());
            if !run(&root, "cargo", &["build", "--release", "--locked", "-p", "victory"]).is_some_and(|o| o.status.success()) {
                return fail("The port did not build. Run cargo build --release -p victory in the folder to see why".into());
            }
            set(&s, &ctx, |st| st.line = "Building the launcher…".into());
            if !run(&root.join("launcher"), "cargo", &["build", "--release"]).is_some_and(|o| o.status.success()) {
                return fail("The launcher did not build (the port did). Restart it by hand".into());
            }
            // the new launcher goes over this one once it has closed
            let body = "Copy-Item -LiteralPath 'launcher\\target\\release\\launcher.exe' -Destination (Join-Path (Get-Location) 'VIvid.exe') -Force";
            if let Err(e) = after_exit(&root, body) {
                return fail(format!("Could not restart: {e}"));
            }
        } else {
            set(&s, &ctx, |st| st.line = "Asking GitHub for the newest release…".into());
            let Some(r) = latest() else { return fail("Could not reach GitHub (offline?)".into()) };
            let tag = r.tag.clone();
            let Some(want) = r.sha256.clone() else {
                return fail(format!("{tag} has no checksum to check a download against, so it is not installed. Get it from github.com/{REPO}/releases"));
            };
            let zip = std::env::temp_dir().join("vivid-update.zip");
            let _ = std::fs::remove_file(&zip);
            let child = Command::new("curl.exe").args(["-s", "-L", "-f", "-o"]).arg(&zip).arg(&r.url).creation_flags(NO_WINDOW).spawn();
            let Ok(mut child) = child else { return fail("Could not start the download (no curl.exe?)".into()) };
            // the download's progress, from the file's size, until curl ends
            let ok = loop {
                if let Ok(Some(status)) = child.try_wait() {
                    break status.success();
                }
                let got = std::fs::metadata(&zip).map_or(0, |m| m.len());
                set(&s, &ctx, |st| {
                    st.line = if r.size > 0 {
                        format!("Downloading {tag}: {}% ({} of {} MB)", (got * 100 / r.size).min(100), mb(got), mb(r.size))
                    } else {
                        format!("Downloading {tag}: {} MB", mb(got))
                    };
                });
                std::thread::sleep(std::time::Duration::from_millis(250));
            };
            let got = std::fs::metadata(&zip).map_or(0, |m| m.len());
            if !ok || got == 0 || (r.size > 0 && got != r.size) {
                let _ = std::fs::remove_file(&zip);
                return fail(format!("The download of {tag} failed or was cut short. Nothing was changed: try again"));
            }
            set(&s, &ctx, |st| st.line = format!("Checking the download of {tag} (SHA-256)…"));
            match file_sha256(&zip) {
                Ok(h) if h == want => {}
                Ok(_) => {
                    let _ = std::fs::remove_file(&zip);
                    return fail(format!("The download of {tag} does not match its checksum, so it was thrown away and nothing was changed. Try again"));
                }
                Err(e) => return fail(format!("Could not read the download: {e}")),
            }
            set(&s, &ctx, |st| st.line = format!("{tag} downloaded and checked. Installing: the launcher closes and starts again"));
            // unpacked aside, then its folder copied over this one; files that are not in the zip
            // (nvidia-sdk, logs, the launcher's settings) stay
            let zip_s = zip.display().to_string().replace('\'', "''");
            let body = format!(
                "Write-Host 'Checking the download once more...'\n\
                 if ((Get-FileHash -Algorithm SHA256 -LiteralPath '{zip_s}').Hash.ToLower() -ne '{want}') {{ throw 'the download changed after it was checked' }}\n\
                 $tmp = Join-Path $env:TEMP 'vivid-update'\n\
                 if (Test-Path $tmp) {{ Remove-Item $tmp -Recurse -Force }}\n\
                 Write-Host 'Unpacking {tag}...'\n\
                 Expand-Archive -LiteralPath '{zip_s}' -DestinationPath $tmp -Force\n\
                 $src = (Get-ChildItem $tmp -Recurse -Filter VIvid.exe | Select-Object -First 1).DirectoryName\n\
                 if (-not $src) {{ throw 'no VIvid.exe in the zip' }}\n\
                 Write-Host 'Copying the new files over this install (your settings, logs and saves stay)...'\n\
                 Copy-Item -Path (Join-Path $src '*') -Destination (Get-Location) -Recurse -Force\n\
                 Remove-Item $tmp -Recurse -Force; Remove-Item -LiteralPath '{zip_s}' -Force\n\
                 Write-Host 'Updated to {tag}.'"
            );
            if let Err(e) = after_exit(&root, &body) {
                return fail(format!("Could not start the update: {e}"));
            }
        }
        // the helper waits for this process: close
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
    });
}

#[cfg(test)]
mod tests {
    /// GitHub's answer, pretty-printed as it comes: the zip's digest and size are found in its own asset,
    /// not the asset before it, and the .sha256 file's URL is kept.
    #[test]
    fn the_release_zip_is_found_with_its_size_and_digest() {
        let j = r#"{ "tag_name": "v0.3-vivid", "assets": [
          { "name": "notes.txt", "size": 5, "digest": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "browser_download_url": "https://x/notes.txt" },
          { "name": "VIvid-v0.3-vivid.zip", "uploader": { "login": "a", "url": "https://u" }, "size": 285000000,
            "digest": "sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
            "browser_download_url": "https://x/VIvid-v0.3-vivid.zip" },
          { "name": "VIvid-v0.3-vivid.zip.sha256", "size": 90, "browser_download_url": "https://x/VIvid-v0.3-vivid.zip.sha256" } ] }"#;
        let (r, sum) = super::parse_release(j).unwrap();
        assert_eq!(r.tag, "v0.3-vivid");
        assert_eq!(r.url, "https://x/VIvid-v0.3-vivid.zip");
        assert_eq!(r.size, 285_000_000);
        assert_eq!(r.sha256.as_deref(), Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"));
        assert_eq!(sum.as_deref(), Some("https://x/VIvid-v0.3-vivid.zip.sha256"));
        // an older release without digests: none, so the .sha256 file is asked
        let old = j.replace("\"digest\": \"sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789\",", "");
        assert_eq!(super::parse_release(&old).unwrap().0.sha256, None);
    }

    #[test]
    fn checksums_are_read_from_digests_and_files() {
        let h = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(super::hex64(&format!("sha256:{h}")).as_deref(), Some(h));
        assert_eq!(super::hex64(&format!("{}  VIvid.zip\r\n", h.to_uppercase())).as_deref(), Some(h));
        assert_eq!(super::hex64("abc"), None);
        // the hash of nothing
        let empty = std::env::temp_dir().join("vivid-sha-test.bin");
        std::fs::write(&empty, b"").unwrap();
        assert_eq!(super::file_sha256(&empty).unwrap(), h);
        let _ = std::fs::remove_file(empty);
    }

    #[test]
    fn only_newer_releases_are_offered() {
        assert!(super::newer("v0.3-test", "v0.2-test"));
        assert!(super::newer("v1.0", "v0.9-test"));
        assert!(!super::newer("v0.1-test", "v0.2-test"));
        assert!(!super::newer("v0.2-test", "v0.2-test"));
    }
}

// The game settings a player picks in SETTINGS > GAME (FPS limit, frame generation, upscaling, ray tracing,
// console mode), and how each one changes the launch: arguments for scripts\play-nvidia.ps1, and switches for
// its -More list (later pairs win there; `NAME=` unsets one).

/// One choice: its value as kept in launcher.cfg and its label.
pub struct Choice {
    pub key: &'static str,
    pub label: &'static str,
}

const fn c(key: &'static str, label: &'static str) -> Choice {
    Choice { key, label }
}

pub const FPS: [Choice; 3] = [c("off", "No limit"), c("30", "30 (smooth)"), c("60", "60")];
pub const TRI: [Choice; 3] = [c("auto", "Auto"), c("on", "On"), c("off", "Off")];
pub const UPSCALING: [Choice; 5] =
    [c("auto", "Auto"), c("quality", "Quality"), c("balanced", "Balanced"), c("performance", "Performance"), c("ultraperformance", "Ultra perf.")];
pub const CONSOLE: [Choice; 3] = [c("auto", "Auto"), c("s", "Series S"), c("x", "Series X")];

/// The index of `value` among `choices` (the first one when it is not there).
pub fn index(choices: &[Choice], value: &str) -> usize {
    choices.iter().position(|c| c.key == value).unwrap_or(0)
}

/// What is picked, as launcher.cfg keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct GameSettings {
    pub fps: String,
    pub frame_gen: String,
    pub upscaling: String,
    pub ray_tracing: String,
    pub console: String,
}

impl Default for GameSettings {
    fn default() -> Self {
        // no FPS limit unless asked; everything else as the settings picked for the card have it
        GameSettings { fps: "off".into(), frame_gen: "auto".into(), upscaling: "auto".into(), ray_tracing: "auto".into(), console: "auto".into() }
    }
}

/// What the card can do, for which settings apply.
#[derive(Clone, Copy, Debug, Default)]
pub struct Card {
    pub nvidia: bool,
    /// DLSS frame generation: RTX 40 and 50
    pub frame_gen: bool,
}

impl Card {
    pub fn from_name(name: &str, nvidia: bool) -> Card {
        let up = name.to_uppercase();
        let series = up.split("RTX").nth(1).and_then(|r| r.trim_start().chars().next()).and_then(|c| c.to_digit(10));
        Card { nvidia, frame_gen: nvidia && series.is_some_and(|s| s >= 4) }
    }
}

/// The ray-tracing switches of the settings picked for NVIDIA cards (card.rs `RT`).
const RT_KEYS: [&str; 4] = ["VICTORY_BVH_BUILDER", "VICTORY_BVH_NATIVE", "VICTORY_RT_NATIVE_TRACE", "VICTORY_BVH_CONSOLE"];

fn has(words: &[String], flag: &str) -> bool {
    words.iter().any(|w| w.eq_ignore_ascii_case(flag))
}

fn remove_flag(words: &mut Vec<String>, flag: &str) {
    words.retain(|w| !w.eq_ignore_ascii_case(flag));
}

/// Removes `flag` and the value after it.
fn remove_with_value(words: &mut Vec<String>, flag: &str) {
    while let Some(i) = words.iter().position(|w| w.eq_ignore_ascii_case(flag)) {
        let end = (i + 2).min(words.len());
        words.drain(i..end);
    }
}

/// Changes the profile's arguments (`words`) and adds switches for -More (`more`) for what is picked.
/// Settings that do not apply to `card` are left as the profile has them.
pub fn apply(g: &GameSettings, card: Card, words: &mut Vec<String>, more: &mut Vec<String>) {
    // console mode
    match g.console.as_str() {
        "s" if !has(words, "-SeriesS") => words.push("-SeriesS".into()),
        "x" => remove_flag(words, "-SeriesS"),
        _ => {}
    }
    if card.nvidia {
        // DLSS's mode
        if g.upscaling != "auto" {
            remove_with_value(words, "-Dlss");
            words.push("-Dlss".into());
            words.push(g.upscaling.clone());
        }
        // frame generation
        match g.frame_gen.as_str() {
            "on" if card.frame_gen && !has(words, "-FrameGen") => words.push("-FrameGen".into()),
            "off" => remove_flag(words, "-FrameGen"),
            _ => {}
        }
        // ray tracing
        match g.ray_tracing.as_str() {
            "on" => more.extend(crate::card::RT.split(',').map(str::to_string)),
            "off" => more.extend(RT_KEYS.iter().map(|k| format!("{k}="))),
            _ => {}
        }
    }
    // the FPS limit: 30 is the console-style pacing (every frame held for the same number of screen refreshes),
    // 60 a plain cap; none by default
    remove_with_value(words, "-Fps");
    match g.fps.as_str() {
        "30" => {
            more.push("VICTORY_PACE=auto".into());
            more.push("VICTORY_PRESENT_QUEUE=1".into());
        }
        "60" => {
            words.push("-Fps".into());
            words.push("60".into());
            more.push("VICTORY_PACE=".into());
        }
        _ => more.push("VICTORY_PACE=".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(g: &GameSettings, card: Card, args: &str) -> (String, String) {
        let mut words: Vec<String> = args.split_whitespace().map(str::to_string).collect();
        let mut more = Vec::new();
        apply(g, card, &mut words, &mut more);
        (words.join(" "), more.join(","))
    }

    const AMD: Card = Card { nvidia: false, frame_gen: false };
    const RTX4070: Card = Card { nvidia: true, frame_gen: true };
    const RTX3060: Card = Card { nvidia: true, frame_gen: false };

    #[test]
    fn by_default_nothing_is_capped_and_the_profile_stays() {
        let (w, m) = run(&GameSettings::default(), AMD, "-SeriesS -Preload");
        assert_eq!(w, "-SeriesS -Preload");
        assert_eq!(m, "VICTORY_PACE=");
    }

    #[test]
    fn thirty_is_the_paced_thirty() {
        let g = GameSettings { fps: "30".into(), ..Default::default() };
        let (_, m) = run(&g, AMD, "-SeriesS -Preload");
        assert_eq!(m, "VICTORY_PACE=auto,VICTORY_PRESENT_QUEUE=1");
        let g = GameSettings { fps: "60".into(), ..Default::default() };
        let (w, m) = run(&g, AMD, "-SeriesS -Preload -Fps 30");
        assert_eq!(w, "-SeriesS -Preload -Fps 60");
        assert_eq!(m, "VICTORY_PACE=");
    }

    #[test]
    fn nvidia_choices_change_the_dlss_frame_gen_and_rt() {
        let g = GameSettings { upscaling: "performance".into(), frame_gen: "off".into(), ray_tracing: "off".into(), console: "x".into(), ..Default::default() };
        let (w, m) = run(&g, RTX4070, "-SeriesS -Dlss balanced -FrameGen -Preload -More X=1");
        assert_eq!(w, "-Preload -More X=1 -Dlss performance");
        assert!(m.starts_with("VICTORY_BVH_BUILDER=,VICTORY_BVH_NATIVE="));
        let g = GameSettings { frame_gen: "on".into(), ..Default::default() };
        assert!(run(&g, RTX4070, "-Dlss quality").0.contains("-FrameGen"));
        assert!(!run(&g, RTX3060, "-Dlss quality").0.contains("-FrameGen"));
    }

    #[test]
    fn nvidia_only_settings_leave_an_amd_launch_alone() {
        let g = GameSettings { upscaling: "quality".into(), frame_gen: "on".into(), ray_tracing: "on".into(), ..Default::default() };
        assert_eq!(run(&g, AMD, "-SeriesS -Preload").0, "-SeriesS -Preload");
    }

    #[test]
    fn frame_generation_is_rtx_40_and_50() {
        assert!(Card::from_name("NVIDIA GeForce RTX 4070", true).frame_gen);
        assert!(Card::from_name("NVIDIA GeForce RTX 5060 Ti", true).frame_gen);
        assert!(!Card::from_name("NVIDIA GeForce RTX 3080", true).frame_gen);
        assert!(!Card::from_name("AMD Radeon RX 7900 XTX", false).frame_gen);
    }
}

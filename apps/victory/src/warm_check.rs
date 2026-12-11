//! `vivid warm-check`: whether the shaders and pipelines need warming before play.
//!
//! What a warm-up (a whole preload) makes depends on two things only: how this build translates
//! shaders (the translator's id, a hash of the translator's source: a rebuild or update that leaves
//! the translator alone keeps every translation) and the card and its graphics driver (the driver
//! keeps its compiled pipelines per driver). After every whole preload `warmed.txt` (beside the
//! pipeline lists) names both; a check that finds them the same says `not needed`. An install that
//! preloaded before this mark existed counts as warmed for this translator when its last whole
//! preload left its stamp and the cache names this translator (the driver is not known there).

use std::path::Path;

const MARK: &str = "warmed.txt";

/// The translator and the cards and drivers now, as `warmed.txt` holds them.
fn now() -> Option<(String, String)> {
    let translator = victory_hle::modules::d3d12x::shader_translator_id()?;
    Some((translator, victory_hle::known_pipelines::adapters_and_drivers()))
}

/// Writes down what a whole preload just made everything for.
pub(crate) fn keep(pipelines: &Path) {
    if let Some((translator, drivers)) = now() {
        let _ = std::fs::write(pipelines.join(MARK), format!("{translator}\n{drivers}"));
    }
}

/// `not needed`, or `needed: <why>`.
pub(crate) fn check(pipelines: &Path) -> String {
    let Some((translator, drivers)) = now() else { return "needed: this build cannot tell".into() };
    let mark = std::fs::read_to_string(pipelines.join(MARK)).ok();
    let legacy = || {
        let cache = pipelines.parent()?;
        let named = std::fs::read_to_string(cache.join("translator.txt")).ok()?;
        (pipelines.join("preload-stamp.txt").exists() && named.trim() == translator).then_some(())
    };
    verdict(mark.as_deref(), &translator, &drivers, legacy().is_some())
}

/// The verdict from the mark's text and what is here now. Pure, for testing.
fn verdict(mark: Option<&str>, translator: &str, drivers: &str, legacy_warm: bool) -> String {
    let Some(mark) = mark else {
        return if legacy_warm { "not needed".into() } else { "needed: nothing has been warmed yet".into() };
    };
    let (old_translator, old_drivers) = mark.split_once('\n').unwrap_or((mark, ""));
    if old_translator.trim() != translator.trim() {
        return "needed: this build translates shaders differently".into();
    }
    if old_drivers.trim() != drivers.trim() {
        return "needed: the graphics card or its driver changed".into();
    }
    "not needed".into()
}

#[cfg(test)]
mod tests {
    use super::verdict;

    #[test]
    fn only_a_new_translator_or_driver_needs_a_warm_up() {
        let drivers = "AMD Radeon RX 6750 XT 1002:73df:00000000:c1 driver 1\n";
        let mark = format!("abc v3\n{drivers}");
        assert_eq!(verdict(Some(&mark), "abc v3", drivers, false), "not needed");
        assert!(verdict(Some(&mark), "def v3", drivers, false).contains("translates shaders differently"));
        assert!(verdict(Some(&mark), "abc v3", "AMD Radeon RX 6750 XT 1002:73df:00000000:c1 driver 2\n", false).contains("driver changed"));
        assert!(verdict(None, "abc v3", drivers, false).contains("nothing has been warmed"));
        assert_eq!(verdict(None, "abc v3", drivers, true), "not needed");
    }
}

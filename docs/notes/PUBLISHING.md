# Publishing

The repository is public (since 2026-12-10). Before anything is pushed:

1. **The game never goes in.** Run `cargo xtask policy`: it must end in `asset policy: N files ok`.
   Captures, shader dumps, caches, logs and saves stay in `..\research` and `..\VIctoryData`, outside.
2. **Nothing that names the title.** The patterns to search for (its name, publisher, engine, characters,
   places and the like) are kept in `..\research\names.txt`, outside the repository, so the list itself is never
   published. Review every hit:
   ```powershell
   git grep -n -I -i -E -f ..\research\names.txt
   ```
   Some hits are needed for the port to work (the executable's file name, the title ID in data paths, the
   archive format) and stay.
   One credit comment in `crates/victory-shader/src/emit/lower.rs` (near line 254) still names two other
   ports' organisations. Any change to the translator's source changes the shader cache's key, so every
   shader is translated again on the next start (about 15 minutes). Neutralise it together with the next
   real change to the translator.
3. **No personal details.** No user names, e-mail addresses or personal folders in the notes or scripts.
   Commits use the account's GitHub no-reply address. The local branch `history-local` keeps the old
   history with the old wording: never push it.
4. **Know the risk.** The title's publisher has taken down thousands of these repositories, and finds them
   by name. A public repository can be taken down without notice; keep a local copy.

## A release

GitHub Actions builds and publishes it (`.github/workflows/build.yml`); nothing is built by hand.

1. Set `RELEASE` in `launcher/src/update.rs` to the new tag (for example `v0.2-vivid`).
2. Write the release notes as `docs/releases/v0.2-vivid.md` (what is new, then the known issues).
3. Commit, push, then push the tag:
   ```powershell
   git tag v0.2-vivid
   git push origin v0.2-vivid
   ```
   The workflow checks the asset policy, runs the launcher's tests, builds both programs with no path of the
   building machine in them (`scripts\make-release.ps1`), and publishes the release with the zip and the notes.
   A player's UPDATE downloads the first `.zip` of the newest release and unpacks it over their folder; their
   logs, saves, keys and NVIDIA/AMD files are not in the zip and stay.

Every push to `main` builds the same zip too, as a download on the run's page (Actions tab), to try before
a release. `scripts\make-release.ps1 -Tag <RELEASE>` still makes it locally when needed.

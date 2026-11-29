# Building from Termux

## What works in Termux, and what does not

| Task | In Termux? |
|------|-----------|
| Unzip, edit Rust files (nano/vim), git, push to GitHub | Yes |
| `cargo generate-lockfile` (resolves dependencies, does not compile) | Yes |
| `cargo check` of the full Bevy game | Unreliable: Bevy needs system libraries Termux does not package well, and it is slow/heavy on a phone |
| Android SDK / NDK / Gradle APK build | **No**: the official SDK and NDK are x86-64/Linux binaries; not supported on Termux. Do not try |
| Building the APK | **Yes, on GitHub Actions** (free Linux runner). That is the supported path here |

## One-time setup (copy and paste)

```bash
pkg update -y && pkg upgrade -y
pkg install -y git gh unzip nano rust
termux-setup-storage          # tap "Allow" on the popup
git config --global user.name "Your Name"
git config --global user.email "you@example.com"
gh auth login                 # GitHub.com -> HTTPS -> "Login with a web browser", follow the code on screen
```

## Get the project and create the GitHub repo

Download `RustSurvival-Android.zip` so it ends up in your phone's Downloads folder, then:

```bash
cd ~
unzip ~/storage/downloads/RustSurvival-Android.zip
cd RustSurvival
cargo generate-lockfile       # creates Cargo.lock (pins dependency versions). Needs internet, takes a minute
git init -b main
git add -A
git commit -m "Milestone 1"
gh repo create rust-survival --private --source=. --remote=origin --push
```

The push triggers the "Build Android APK" workflow automatically.

## Watch the build and download the APK

```bash
RUN_ID=$(gh run list --workflow android.yml --limit 1 --json databaseId --jq '.[0].databaseId')
gh run watch "$RUN_ID" --exit-status
gh run download "$RUN_ID" -n RustSurvival-debug-apk -D ~/storage/downloads/
termux-open ~/storage/downloads/RustSurvival-debug.apk
```

Android will ask to allow installing from this source the first time. A first build takes roughly 15-30 minutes; later ones are faster thanks to caching.

If the build fails, show the log (and paste the error back to me to fix):

```bash
gh run view "$RUN_ID" --log-failed | tail -n 80
```

## Edit, rebuild, retest loop

```bash
cd ~/RustSurvival
nano src/player/mod.rs        # edit
git add -A && git commit -m "Tweak player" && git push
RUN_ID=$(gh run list --workflow android.yml --limit 1 --json databaseId --jq '.[0].databaseId')
gh run watch "$RUN_ID" --exit-status
gh run download "$RUN_ID" -n RustSurvival-debug-apk -D ~/storage/downloads/
termux-open ~/storage/downloads/RustSurvival-debug.apk
```

If an APK with a different signature is already installed, uninstall it first (debug builds from GitHub runners may be signed with a different debug key each run).

## Seeing crashes

Install `adb` on a PC and run `adb logcat | grep -i -E "rust|bevy|wgpu|AndroidRuntime"`, or send me the error text. Common first-run problems: a Rust compile error in CI (fix the source), or a GameActivity/JNI crash on launch (see "Known limitations" in README.md).

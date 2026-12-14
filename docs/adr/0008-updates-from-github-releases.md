# Updates come from GitHub Releases, stable versions only, and can be turned off

Spectra updates itself with the Tauri updater, reading the manifest (`latest.json`) attached to the latest GitHub Release. Updates are verified against the updater public key shipped in the app, which is separate from (and does not require) operating-system code signing. The updater also requires each signature to carry the version it was signed for (`requireSignedVersion`), so a tampered manifest cannot pass an older, genuinely signed build off as a newer version. The check runs on launch by default, is listed under the services Spectra contacts, can be turned off in Settings, and never runs in Offline Mode; it sends nothing but the request for the manifest. The check and the install run in Rust, like every other network request, so Offline Mode is enforced in one place.

Only stable releases are offered: the endpoint is GitHub's `releases/latest`, which skips pre-releases. Release candidates are for testing by hand.

The release workflow builds the manifest once, in the job that publishes the release, from the signatures the platform builds uploaded. A platform without a signed updater bundle fails that job and keeps the release a draft.

The AppImage, the Windows setup install and the macOS app update themselves. The `.deb` package and the Windows portable executable do not: the app shows the new version and links to the release instead.

## Considered Options

- **Let `tauri-action` write `latest.json` in each platform build**: no script of our own, but the three builds read, change and re-upload the same file in parallel, so one can drop another's platform.
- **A pre-release channel for release candidates**: would let RC testers update, but needs a second endpoint (a fixed release or a hosted file) to keep up to date. Not worth it before the first stable release.
- **Let `.deb` installs update through the updater** (it can run `dpkg -i` after a password prompt): an app asking for the root password is a poor fit for a package the user installed with their package manager.
- **No update check at all, only a link to the Releases page**: no network request, but users stay on old versions with known import bugs. The check is cheap to disclose and to turn off.

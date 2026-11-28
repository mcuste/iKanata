# Changelog

## [Unreleased]

## [0.2.0] - 2026-11-28

### Fixed

- Build release packages without downloading the GPLv3 license text.
- Stop repeating session identity warnings when input capture is already stopped.
- Resume enabled remapping automatically after reboot, login, and unlock.
- List outstanding privacy approvals in `ikanata status` and show how to remove
  and re-add a stale entry in both status and setup.
- Confirm Login Items approval in setup and explain what to do if the approved
  service does not respond after installation, including when to restart macOS.
- Show progress and errors in the CLI. Reserve desktop notifications for
  installation and background issues, with commands for diagnosis.
- Finish direct and Homebrew uninstall when macOS schedules VirtualHID
  deactivation. Show progress while waiting for approval and ask for a restart
  only if macOS still needs to unload the extension.
- Request macOS administrator approval to finish removing the app and its
  installer receipt. Allow retries after runtime cleanup.
- Show uninstall progress while stopping the background app and updating
  service registration. Limit background status requests to five seconds.

## [0.1.2] - 2026-11-17

### Added

- Add the iKanata logo to the README and the macOS app bundle.

## [0.1.1] - 2026-11-17

### Fixed

- Keep CLI output assertions compatible with current Clippy checks.

## [0.1.0] - 2026-11-17

### Added

- Add the iKanata app and CLI for Apple Silicon Macs running macOS 15 or later.
- Add onboarding for the root service, VirtualHID driver, and keyboard permissions.
- Build installer packages, corresponding source archives, checksums, and a Homebrew cask.
- Prepare tagged releases with `just release` and publish artifacts through GitHub Actions.

### Known issues

- Upgrade and uninstall verification currently fails.
- The installer is unsigned and the app is not notarized. Gatekeeper may block installation or launch.

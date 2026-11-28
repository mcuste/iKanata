# iKanata

<img src="assets/ikanata.svg" alt="iKanata logo: a pink keycap with a blue i and a plum K" width="160">

Minimal Kanata app for Apple Silicon Macs running macOS 15 or later.

## Installation and permissions

Run the iKanata installer package with administrator approval. Run
`ikanata setup --install-driver` to open the required approval pages in System Settings:

| Installs                                                                 | Required permissions and how to grant them                                                                                                                |
| ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/Applications/iKanata.app` and `ikanata` CLI                            | Enable **iKanata** in **Privacy & Security → Accessibility** and **Input Monitoring** for keyboard remapping. The CLI needs no separate privacy approval. |
| Privileged runtime service, Kanata engine, and configuration reader      | Runs the engine as root. Enable **iKanata** in **General → Login Items & Extensions** when prompted.                                                      |
| Karabiner VirtualHID driver and helper apps, installed during onboarding | Provides virtual keyboard output. Approve **VirtualHID** in **General → Login Items & Extensions**; restart if requested.                                 |

Run `ikanata setup` to reopen onboarding or `ikanata --help` for commands.
New configurations map Caps Lock to Escape; existing configurations stay unchanged.
Once enabled, remapping resumes when the enrolled user logs in or unlocks the
Mac, including after a reboot. You do not need to open iKanata. `ikanata stop`
keeps remapping off until you run `ikanata start`.
To receive background alerts after login, run `ikanata setup --enable-startup`.

Uninstall a package install with `ikanata uninstall`. Approve app removal in the
macOS administrator prompt. Uninstall finishes even if macOS needs a restart to
unload VirtualHID. If prompted, restart macOS without running uninstall again.
Keymaps stay unless you pass `--remove-config`.

For a Homebrew install, use `brew uninstall --cask ikanata` so Homebrew also
removes its cask record.

Local upgrade verification currently fails.

[Release instructions](release/RELEASING.md).

## License

[MIT](LICENSE).

The iKanata logo takes inspiration from [Kanata's original pink keycap](https://github.com/jtroo/kanata/blob/main/assets/kanata-icon.svg).

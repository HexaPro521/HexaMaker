# HexaMaker

HexaMaker makes small apps by drag and drop and with an easy language, written in Rust with egui/eframe.
It is one of the Hexa apps, which look and work alike. `README.md` says what it can do.

## Code
- `model.rs`: the project: screens, things and their code. `io.rs`: `.hexamaker`. `samples.rs`: the examples.
- `lang.rs`: our own language: words, parser, mistakes, and `COMMANDS`, which is also the help. `run.rs`: runs it in the program.
- `page.html`: the exported page. It has its own copy of `run.rs` in JavaScript and draws with the browser. `export.rs` fills it,
  and makes programs: a copy of HexaMaker with the project at its end, which `desktop.rs` finds at the start.
- `make/`: apps for all systems, from every system, with a kit for each. `mod.rs`: programs, and where kits come from.
  `apk.rs`: page, name, icon and signature of an Android app. `mac.rs`: corrects the signature of `HexaMaker.app`.
- `link.rs`: an app as a link. `web/run.html` and `run.js` run it in a sealed frame, with `page.html` from the website.
- `ui/app.rs`: state and commands. `ui/stage.rs`: the screen that is made. `ui/face.rs`: how things look, still and running.
  `ui/play.rs`: a running app. `ui/code.rs`: the code and ready-made actions. `ui/panels.rs`: menus and properties.

- `sound.rs`: the sounds, made of tones. `page.html` and `web/bridge.js` play the same list in the browser.

## Checks
- Run `cargo test` before every commit and, after touching `#[cfg]` lines or web code, build the website.
- `tests/page.rs` runs the same code in the program and, with Node, in the page. `tests/ui.rs` uses the real interface off-screen.
- Website: `web/build.sh` writes `dist/web`.
- `tests/make.rs` makes apps with the kits in `kits` and leaves them in `target/tmp/made`. Without kits it checks nothing.

## Rules
- Page and program must do exactly the same: change `run.rs` and `page.html` together and add a case to `tests/page.rs`.
- Projects come from strangers: their code may never reach files or the network, and every run has a limit. Texts go into the
  page only escaped.
- Links that people already have must keep working: new things in `export::tree` need a usual value in `page.html`.
- Apps in links come from strangers and share the website with HexaMail and others: never take them out of their sealed frame.
- A new command also goes into `COMMANDS`, a new property into `PROPS`.
- The key for Android apps belongs to the user: never replace one that is there, and never put one into the code.
- Its files end in `.hexamaker`.
- The look comes from `vendor/hexa-ui`, a copy of the shared `Software\Shared\hexa-ui`. Never edit the copy: change the
  shared one and run `Software\Shared\sync.ps1`. Without that folder, leave the shared look as it is and say so.
- For colours use `hexa_ui::Palette` or this app's own theme constants. Dark is the default and greys stay neutral.
- It must work on phones: below 620 points (`hexa_ui::narrow`) nothing may stick out, everything works by touch, and the
  `phone` test stays green.
- The Android app is its website in a small shell (`Software\Shared\android`); `release.ps1 -For android` makes it.
- Releases and the website are made only with `Software\release.ps1`. Raise the version in `Cargo.toml` first.
- The website carries the kits, so a release has an order: `release.ps1 HexaMaker -For windows-x64,windows-x86,linux-x64`; the
  macOS zip from GitHub (`.github/workflows/macos.yml`) with `-Add`; `tools\kits.ps1`; then `-For web,android`.
- Commit every finished change once its tests pass. Push and publish only when asked.
- The `target` folder holds only build output.
- The code is public, under 0BSD (`LICENSE`): commit no private data, addresses or keys. After changing a library or font, run
  `python -X utf8 Shared/licence/make.py <App>` in the `Software` folder, which renews `THIRD-PARTY.txt`.
- On the web, eframe draws with `glow` (see `Cargo.toml`), not wgpu, whose WebGL drawing stays empty in Safari on the iPhone simulator.

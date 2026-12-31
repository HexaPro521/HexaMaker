# HexaMaker

Makes software without having to be a programmer: put buttons, texts and pictures on a screen, say what they do, press Play.
For Windows, Linux, Android and the browser, written in Rust.

    cargo build --release          # target/release/hexamaker
    hexamaker project.hexamaker

## What it does

- **Things**: texts, buttons, fields, tick boxes, sliders, choices, lists, pictures and boxes. Click one, or drag it to its
  place. While moving, they line up with each other. An app can have many screens.
- **What happens**: choose a finished action, such as showing a message or going to another screen, or write it in a small,
  easy language. Mistakes are shown while you write, and **Commands** lists everything there is.
- **Sound**: ten finished sounds, and single notes for your own tunes.
- **Play**: try the app at once, inside HexaMaker.
- **A web page**: the finished app becomes one file that opens in any browser, on a computer or a phone, without internet.
- **A program**: on Windows and Linux, the app can also become a program that runs without HexaMaker.
- **Five examples** to look into: a to-do list, a calculator, a quiz, a game and a converter.
- **Files**: its own `.hexamaker`. Undo for 200 steps; unsaved work is stored every 20 seconds and offered after a crash.

Press F1 for the first steps, the mouse and the keys.

## Code

Double-click a thing, or press Ctrl+E.

    points = load("points", 0) + 1
    save("points", points)
    if points >= 10
      message("Well done, " + name.text)
    else
      counter.text = points + " points"
    end

`name` and `counter` are things on the screen. `load` and `save` keep a value until the next start.

## Limits

- Apps keep their values on the device. They cannot send anything over the internet, except by opening a web page.
- No music or sound files, and nothing that needs the camera or other hardware.
- A program is as large as HexaMaker itself, because it contains it. Windows may warn about it, because it is not signed.
- Android apps cannot be made. The web page can be opened on a phone instead.

## Tests

    cargo test        # needs Node: it compares what the page and the program do. Pictures are in target/tmp/shots

## Releases

`..\release.ps1 HexaMaker` makes them; they go to `Releases\HexaMaker\<version>`. `web/build.sh` builds the website into
`dist/web`. The look is shared: change it in `Shared\hexa-ui`, then run `Shared\sync.ps1`.

## Licence

HexaMaker is free and open source under the [BSD Zero Clause License](LICENSE): use it, change it, share it or sell it, for any
purpose. Naming the author is welcome, but not needed. Libraries and fonts by other people keep their own licences, which are
in [THIRD-PARTY.txt](THIRD-PARTY.txt); pass that file on with the app.
The apps that you make with it are yours. A program contains HexaMaker, so pass on the file with the licences that is written next to it.

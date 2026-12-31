# VolnaStream

A desktop player that streams video from torrent files and magnet links while they download, and keeps them in a
library with posters and descriptions from The Movie Database. Built with Flutter, media_kit (libmpv) and librqbit.

[Addons](addons/README.md) find magnet links for a title. One comes with the source, apart from the app itself:
RuTracker.

## Requirements

- Flutter 3.50 or later, Rust (MSVC toolchain), Visual Studio C++ Build Tools with a Windows SDK and CMake
- Windows Developer Mode, which Flutter needs to build apps with plugins
- A free API key from [The Movie Database](https://www.themoviedb.org/settings/api), entered in the app with
  **Add TMDB key**. It is saved in `tmdb.dat`, encrypted by Windows for your user. Torrents play without it.

## Run

    flutter run -d windows

## Build

    flutter build windows --release

The app is the whole folder `build\windows\x64\runner\Release`. The build compiles the Rust core with cargo
and downloads libmpv.

## Addons

    .\build-addons.ps1 -Install

builds the addons and puts them where the app looks for them, `%APPDATA%\dev.volnastream\addons`. Start the app
again to see them. Without `-Install` they are only put in `dist\addons`, from where **Install from folder** in the
app's **Addons** view takes them one at a time. That view also turns addons on and off and removes them. An addon
is a program that runs with your rights, so install only those you trust.

RuTracker was once part of the app: install its addon to get it back.

## Portable executable

    .\build-portable.ps1

builds `dist\VolnaStream.exe`, the whole app in one file. It unpacks the program into
`%APPDATA%\dev.volnastream\app` and uses the same data folders as any other build. The file is unsigned, so
Smart App Control, when on, blocks it.

## Use

The app opens with your **Library**. Paste a magnet link there or press **Open torrent file**. A torrent with one
video starts playing; from one with several you pick. The app also opens a torrent file or magnet link given on its
command line, so it can be chosen under Windows' **Open with**.

A torrent's title is worked out from its name and looked up on TMDB, which sends the poster and description. If it
is the wrong one, or none was found, **Not this title?** or **Find its title** in the panel lets you choose. The app
sends TMDB the title read from the name, not the torrent.

Search by name, or pick genres under **My sections** and browse them. **Add to library** keeps a title in the
library before it has a torrent. The panel at the right describes the selected title.

With the RuTracker addon the panel lists the magnet links there are for the selected movie, or for a series' chosen
season and episode, best seeded first. They are RuTracker's torrents as [Torrentio](https://torrentio.strem.fun)
lists them, asked for by the title's IMDb id, which TMDB supplies. Choose one, and the round button on the picture
plays it. Start, Pause and Stop control the download: Start fetches all the torrent's videos, and Stop, pressed
twice, removes the torrent and deletes its files. Download and share only what you have the right to. Like any
torrent client, the app uploads to other peers while it downloads, and they can see your address.

## Test

    flutter test
    cargo test --manifest-path core/Cargo.toml
    cargo test --manifest-path addons/Cargo.toml

## Layout

- `lib/` interface; `backend.dart` talks to the core, `player.dart` plays
- `core/src/catalog.rs` search and title pages from The Movie Database
- `core/src/guess.rs` reads a title out of a torrent's name
- `core/src/addons.rs` installs addons, starts them and passes them questions
- `core/src/torrent.rs` librqbit session and local streaming server
- `core/src/swarm.rs` tells trackers when a torrent stops, and remembers its peers for the next start
- `core/src/api.rs` the commands the interface calls, on a private loopback address
- `addons/` the addons, built apart from the app
- `windows/` runner; its `CMakeLists.txt` also builds the core

## Data

- `%LOCALAPPDATA%\dev.volnastream\downloads` files; the `session` folder beside it holds the torrent list,
  including any tracker passkeys in your links, so do not share it
- `%LOCALAPPDATA%\dev.volnastream\player.log` log of the latest playback
- `%LOCALAPPDATA%\dev.volnastream\torrents.log` what was asked of the torrents, what failed and when each one
  changed state
- `%LOCALAPPDATA%\dev.volnastream\addon-data` what addons keep
- `%APPDATA%\dev.volnastream\addons` installed addons
- `%APPDATA%\dev.volnastream\settings.json` your sections, recent searches, the library's titles and the
  magnet links you chose

This product uses the TMDB API but is not endorsed or certified by TMDB.

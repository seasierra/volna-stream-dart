# Addons

An addon finds the magnet links there are for a title. The app knows nothing about any particular one.

- `rutracker` lists RuTracker's torrents as Torrentio knows them
- `addon` is the library it is written with

An addon is a program that runs with the user's rights. There is no sandbox.

## An addon's folder

Installed addons are in `%APPDATA%\dev.volnastream\addons`, each in a folder named by its id, with the program
and an `addon.json`:

```json
{
  "id": "example",
  "name": "Example",
  "version": "1.0.0",
  "description": "What it does.",
  "program": "example.exe",
  "provides": ["magnets"]
}
```

`id` is made of lower case letters, digits and hyphens. `program` is a file in the same folder. `version`
and `description` can be left out. `provides` names what the addon does; the app understands `magnets`.

## The exchange

The app starts the program when it first needs it, and keeps it running. It writes requests to the program's
standard input and reads replies from its standard output, each a JSON object on one line, in UTF-8:

    {"id": 1, "method": "magnets", "args": {"imdb": "tt0133093", "season": null, "episode": null}}
    {"id": 1, "result": []}
    {"id": 2, "error": "The site could not be reached"}

Several requests can be waiting at once, and replies can come in any order. A reply has 90 seconds. An error is
shown to the user as it is written. When its standard input closes, the program should end. The environment
variable `VOLNA_ADDON_DATA` names a folder where it may keep things; that folder outlives updates and is deleted
when the addon is removed.

## Methods

- `magnets` `{imdb, season, episode}`: a list, best first, of `{hash, title, filename, file, quality, seeders, size,
  magnet}`. `season` and `episode` are null for a movie. `hash` is the info hash in lower case hexadecimal, `file` the
  wanted video's place among the torrent's files, `size` its bytes. `filename`, `file`, `seeders` and `size` can be
  null, and `quality` empty. The links of all addons that are on are listed together.

## Build

    .\build-addons.ps1            # into dist\addons, for "Install from folder"
    .\build-addons.ps1 -Install   # and into the app's addons folder

    cargo test --manifest-path addons/Cargo.toml

# Addons

VolnaStream by itself plays torrent files and magnet links. An addon gives it more: a catalog of titles to
search, or the magnet links there are for a title. The app knows nothing about any particular one.

- `tmdb` is a catalog, The Movie Database
- `rutracker` finds magnet links: RuTracker's torrents as Torrentio lists them
- `addon` is the library both are written with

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
  "provides": ["magnets"],
  "key": { "name": "Example API key", "help": "Where it comes from.", "url": "https://example.com/key" },
  "credit": "A line the source asks to be shown."
}
```

`id` is made of lower case letters, digits and hyphens. `program` is a file in the same folder. `version`,
`description`, `key` and `credit` can be left out. `provides` holds `catalog`, `magnets` or both.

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

A finder of magnet links answers

- `magnets` `{imdb, season, episode}`: a list, best first, of `{hash, title, filename, file, quality, seeders, size,
  magnet}`. `season` and `episode` are null for a movie. `hash` is the info hash in lower case hexadecimal, `file` the
  wanted video's place among the torrent's files, `size` its bytes. `filename`, `file`, `seeders` and `size` can be
  null, and `quality` empty. The links of all finders that are on are listed together.

A catalog, of which one at a time is on, answers

- `sections` `{language}`: a list of `{id, name, sub}`. A `sub` section is a genre of the section before it. Ids of
  series sections start with `tv`.
- `search` `{query, section, sort, page, language}`: `{items, next}`, where `next` is the next page's number or null.
  An empty `query` lists the section, or everything if `section` is null. `sort` is `popular`, `newest`, `rated` or
  `title`. `page` is null for the first.
- `title` `{kind, id, language}`: `{item, imdb, tagline, overview, runtime, seasons, episodes, makers, cast, backdrop,
  shots}`. A season is `{number, name, episodes, date}`. `imdb` and `backdrop` can be null.

An item is `{kind, id, title, original, date, rating, votes, genres, poster}`. `kind` is `movie` or `tv`, `date` is like
`2024-03-01` or empty, and `original` and `poster` can be null. Number titles as TMDB does: the app remembers the
user's titles by kind and number, whichever catalog they came from.

An addon with a `key` in its `addon.json` also answers

- `has_key` `{}`: true or false
- `save_key` `{key}`: null once the key is kept, or an error if it does not work

## Build

    .\build-addons.ps1            # into dist\addons, for "Install from folder"
    .\build-addons.ps1 -Install   # and into the app's addons folder

    cargo test --manifest-path addons/Cargo.toml

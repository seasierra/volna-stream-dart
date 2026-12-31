# Addons

An addon finds the magnet links there are for a title. It is a script in one file, a package, which the user
installs from a link or from the file itself. The app runs it with an engine of its own, so the same package works
on every system the app runs on. `rutracker` here is a complete example.

## The package

A `.volna` file is a zip file of an `addon.json`, a `main.js`, and any other scripts `main.js` imports:

```json
{
  "api": 1,
  "id": "example",
  "name": "Example",
  "version": "1.0.0",
  "description": "What it does.",
  "author": "Who made it",
  "provides": ["magnets"],
  "hosts": ["example.org", "*.example.net"]
}
```

- `api` is 1, the version of what this page describes.
- `id` is made of lower case letters, digits and hyphens. A package replaces an installed one of the same id, so pick
  one nobody else will.
- `hosts` are the only sites the addon can reach, by their full names. `*.example.net` means every site below
  `example.net`, but not that one itself. The user is shown the list before installing.
- `description`, `author` and `hosts` can be left out. `main` can name another script than `main.js`.

A package can be up to 5 MB, and scripts and JSON files in it up to 20 MB in all. Files of other kinds are ignored.

## The script

`main.js` is a JavaScript module that exports `magnets`:

```js
export async function magnets({ kind, imdb, tmdb, title, original, year, season, episode }) {
  const answer = await fetch(`https://example.org/search?q=${encodeURIComponent(`${original} ${year}`)}`);
  if (!answer.ok) throw new Error(`Example answered ${answer.status}`);
  const found = await answer.json();
  return found.map((t) => ({ title: t.name, magnet: t.magnet, seeders: t.seeders, size: t.bytes, quality: '1080p' }));
}
```

It is given

- `kind`: `movie` or `tv`
- `imdb`: such as `tt0133093`, or null; `tmdb`: the number The Movie Database gives it
- `title` in the user's language, `original` in its own
- `year`: of its release, or null
- `season` and `episode`: numbers for a series, null for a movie

and returns a list, best first. Each entry needs a `title` and a `magnet`. It can also have `seeders`, `size` (bytes of the
wanted video), `quality` (`1080p`, `4k`), and, in a torrent of several videos, the wanted one's name as `filename`
and its place among the torrent's files, counted from 0, as `file`. Entries that cannot be used are left out. The
message of an error it throws is shown to the user.

Every call starts the script anew, so variables do not last from one to the next. A call has 90 seconds and 128 MB
of memory.

## What a script has

The JavaScript language itself, and

- `fetch(url, { method, headers, body })`, where `headers` is a plain object and `body` a string. The answer has `ok`, `status`, `url`,
  `headers.get(name)`, `text()` and `json()`. Text is decoded from the character set the site names. Redirects are
  followed to the addon's own hosts. Cookies are kept until the app closes. An answer can be up to 10 MB.
- `setTimeout`, `clearTimeout`
- `console.log`, which writes to `addons.log` in the app's data folder, `%LOCALAPPDATA%\dev.volnastream` on
  Windows. Errors and entries left out are noted there too.

There is no page, no Node.js, and no `URL` or `DOMParser`. A library that does not need those can be put in the
package, or bundled into `main.js` as a module.

## Packing and sharing

Zip the files, or the folder that holds them, and name the result `<id>.volna`:

    cd example && zip -r ../example.volna .

On Windows `.\build-addons.ps1` packs every addon in this folder into `dist`. Install the file with **Install from
file** to try it.

To share an addon, put the file anywhere it can be downloaded from by an `https://` link, such as a GitHub release. Users
paste that link into **Addons**. The app remembers it, and **Update** downloads the file again, so keep the link the
same from version to version.

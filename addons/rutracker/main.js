// RuTracker's torrents as Torrentio lists them by IMDb id.

const API = 'https://torrentio.strem.fun/providers=rutracker/stream';
const TRIES = 3;
const UNITS = { KB: 1024, MB: 1024 ** 2, GB: 1024 ** 3, TB: 1024 ** 4 };

const wait = (ms) => new Promise((done) => setTimeout(done, ms));

async function ask(url) {
  for (let attempt = 1; ; attempt++) {
    let problem;
    try {
      const answer = await fetch(url);
      if (answer.ok) return await answer.json();
      problem = new Error(`Torrentio answered ${answer.status}`);
      if (answer.status !== 429 && answer.status < 500) attempt = TRIES;
    } catch (error) {
      problem = error;
    }
    if (attempt >= TRIES) throw problem;
    await wait(attempt * 1000);
  }
}

function read(stream) {
  // The torrent's name, then the video's if it is one of several, then the numbers.
  const text = stream.title ?? '';
  const [title, second] = text.split('\n');
  const size = text.match(/💾\s*([\d.]+)\s*([KMGT]B)/u);
  const seeders = text.match(/👤\s*(\d+)/u);
  const trackers = (stream.sources ?? []).filter((s) => s.startsWith('tracker:')).map((s) => s.slice('tracker:'.length));
  const name = title || 'Unnamed torrent';
  return {
    title: name,
    filename: second && !second.includes('👤') ? second : null,
    file: stream.fileIdx ?? null,
    quality: (stream.name ?? '').split('\n').slice(1).join(' '),
    seeders: seeders ? Number(seeders[1]) : null,
    size: size ? Math.round(Number(size[1]) * UNITS[size[2]]) : null,
    magnet: [`magnet:?xt=urn:btih:${stream.infoHash}`, `dn=${encodeURIComponent(name)}`, ...trackers.map((t) => `tr=${encodeURIComponent(t)}`)].join('&'),
  };
}

export async function magnets({ kind, imdb, season, episode }) {
  if (!imdb) throw new Error('TMDB has no IMDb id for this title, so RuTracker cannot be asked.');
  const path = kind === 'tv' ? `series/${imdb}:${season}:${episode}` : `movie/${imdb}`;
  const { streams = [] } = await ask(`${API}/${path}.json`);
  return streams.filter((s) => s.infoHash).map(read).sort((a, b) => (b.seeders ?? -1) - (a.seeders ?? -1));
}

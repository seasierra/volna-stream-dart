import 'package:file_selector/file_selector.dart';
import 'package:flutter/material.dart';

import '../model.dart';
import '../theme.dart';
import 'magnet_field.dart';

/// The user's torrents and the titles they put here, as posters, which is what the app opens with.
class LibraryView extends StatelessWidget {
  const LibraryView(this.model, {super.key});
  final AppModel model;

  @override
  Widget build(BuildContext context) {
    final entries = model.library ?? const <Entry>[];
    final kept = model.kept;
    final shown = entries.length + kept.length;
    final note = [
      model.torrentNote,
      if (model.library != null && shown == 0) 'Nothing here yet. Paste a magnet link, open a torrent file, or add a title you found by searching.',
      if (shown > 0 && model.hasKey == false) 'Add your TMDB key to see posters and descriptions.',
    ].where((s) => s.isNotEmpty).join('\n');
    return CustomScrollView(slivers: [
      SliverPadding(
        padding: const EdgeInsets.fromLTRB(28, 24, 28, 20),
        sliver: SliverList.list(children: [
          Wrap(crossAxisAlignment: WrapCrossAlignment.center, spacing: 12, children: [
            const Text('Library', style: TextStyle(fontSize: 28, height: 36 / 28, fontWeight: FontWeight.w700)),
            if (shown > 0) Text('$shown', style: const TextStyle(color: muted, fontSize: 18)),
          ]),
          const SizedBox(height: 14),
          AddTorrent(model),
          if (note.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 14), child: SelectableText(note, style: const TextStyle(color: muted))),
        ]),
      ),
      SliverPadding(
        padding: const EdgeInsets.fromLTRB(28, 0, 28, 20),
        sliver: SliverGrid.builder(
          gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(maxCrossAxisExtent: 190, mainAxisExtent: 326, mainAxisSpacing: 16, crossAxisSpacing: 16),
          itemCount: shown,
          itemBuilder: (context, i) {
            if (i < entries.length) return PosterCard(model, entries[i].item, entry: entries[i], key: ValueKey(entries[i].hash));
            final item = kept[i - entries.length];
            return PosterCard(model, item, key: ValueKey(item.key));
          },
        ),
      ),
    ]);
  }
}

/// A title in the library, with its torrent if it has one.
class PosterCard extends StatelessWidget {
  const PosterCard(this.model, this.item, {this.entry, super.key});
  final AppModel model;
  final Item item;
  final Entry? entry;

  @override
  Widget build(BuildContext context) {
    final entry = this.entry;
    final poster = item.poster;
    const blank = Center(child: Icon(Icons.movie_outlined, size: 44, color: muted));
    final selected = entry == null ? model.selected?.key == item.key : model.selected != null && model.torrent == entry.torrent;
    return Tooltip(
      message: entry?.name ?? item.title,
      waitDuration: const Duration(milliseconds: 600),
      child: Material(
        color: panel,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12), side: BorderSide(color: selected ? accent : line)),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: () => entry == null ? model.select(item) : model.openEntry(entry),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Expanded(
              child: ColoredBox(
                color: chosen,
                child: poster == null ? blank : Image.network(poster, fit: BoxFit.cover, errorBuilder: (_, _, _) => blank),
              ),
            ),
            if (entry != null) LinearProgressIndicator(
              value: entry.total > 0 ? entry.done / entry.total : 0,
              minHeight: 3,
              backgroundColor: line,
              semanticsLabel: 'Downloaded of ${item.title}',
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(10, 8, 10, 10),
              child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                SizedBox(
                  height: 38,
                  child: Text(item.title, maxLines: 2, overflow: TextOverflow.ellipsis, style: const TextStyle(height: 19 / 14, fontWeight: FontWeight.w600)),
                ),
                Text([...item.headline, if (entry != null && entry.part.isNotEmpty) entry.part].join(' · '), maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(color: muted, fontSize: 12)),
              ]),
            ),
          ]),
        ),
      ),
    );
  }
}

/// Takes a magnet link or a torrent file.
class AddTorrent extends StatefulWidget {
  const AddTorrent(this.model, {super.key});
  final AppModel model;

  @override
  State<AddTorrent> createState() => _AddTorrentState();
}

class _AddTorrentState extends State<AddTorrent> {
  bool _opening = false;
  String _problem = '';

  Future<void> _openFile() async {
    var problem = '';
    try {
      final file = await openFile(acceptedTypeGroups: const [XTypeGroup(label: 'Torrent files', extensions: ['torrent'])]);
      if (file == null || !mounted) return;
      setState(() => _opening = true);
      problem = await widget.model.addFile(file.path) ?? '';
    } catch (error) {
      problem = '$error';
    }
    if (!mounted) return;
    setState(() {
      _opening = false;
      _problem = problem;
    });
  }

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        MagnetField(widget.model.addMagnet),
        const SizedBox(height: 8),
        OutlinedButton.icon(
          onPressed: _opening ? null : _openFile,
          icon: const Icon(Icons.folder_open_rounded, size: 20),
          label: Text(_opening ? 'Opening…' : 'Open torrent file'),
        ),
        if (_problem.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 8), child: SelectableText(_problem, style: const TextStyle(color: muted))),
      ]);
}

import 'package:flutter/material.dart';

import '../model.dart';
import '../theme.dart';
import 'results.dart';

Future<void> showTitleDialog(BuildContext context, AppModel model, Entry entry) =>
    showDialog<void>(context: context, builder: (_) => _TitleDialog(model, entry));

/// Lets the user say which title a torrent holds when the app got it wrong or found none.
class _TitleDialog extends StatefulWidget {
  const _TitleDialog(this.model, this.entry);
  final AppModel model;
  final Entry entry;

  @override
  State<_TitleDialog> createState() => _TitleDialogState();
}

class _TitleDialogState extends State<_TitleDialog> {
  late final _query = TextEditingController(text: widget.entry.match?.title ?? widget.entry.name.replaceAll(RegExp(r'[._]+'), ' '));
  List<Item> _found = [];
  String _note = '';

  @override
  void dispose() {
    _query.dispose();
    super.dispose();
  }

  Future<void> _search() async {
    final text = _query.text.trim();
    if (text.isEmpty) return;
    setState(() => _note = 'Loading…');
    var found = <Item>[], note = '';
    try {
      found = await widget.model.findTitles(text);
      if (found.isEmpty) note = 'No titles found.';
    } catch (error) {
      note = '$error';
    }
    if (!mounted || text != _query.text.trim()) return;
    setState(() {
      _found = found;
      _note = note;
    });
  }

  void _choose(Item? item) {
    widget.model.setTitle(widget.entry, item);
    Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) => Dialog(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 640, maxHeight: 640),
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              const Text('Which title is it?', style: TextStyle(fontSize: 18, fontWeight: FontWeight.w600)),
              const SizedBox(height: 6),
              Text(widget.entry.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: const TextStyle(color: muted)),
              const SizedBox(height: 12),
              Row(children: [
                Expanded(
                  child: TextField(
                    controller: _query,
                    autofocus: true,
                    decoration: const InputDecoration(hintText: 'Movie or series'),
                    onSubmitted: (_) => _search(),
                  ),
                ),
                const SizedBox(width: 8),
                FilledButton(onPressed: _search, child: const Text('Find')),
              ]),
              const SizedBox(height: 12),
              if (_note.isNotEmpty) SelectableText(_note, style: const TextStyle(color: muted)),
              Expanded(
                child: ListView(children: [
                  for (final item in _found)
                    ListTile(
                      leading: Thumbnail(item.poster, width: 36, height: 54),
                      title: Text(item.title),
                      subtitle: Text([...item.headline, ?item.original].join(' · '), style: const TextStyle(color: muted)),
                      onTap: () => _choose(item),
                    ),
                ]),
              ),
              const SizedBox(height: 12),
              Row(mainAxisAlignment: MainAxisAlignment.end, children: [
                if (widget.entry.match != null) OutlinedButton(onPressed: () => _choose(null), child: const Text('Not a movie or series')),
                const SizedBox(width: 8),
                OutlinedButton(onPressed: () => Navigator.pop(context), child: const Text('Cancel')),
              ]),
            ]),
          ),
        ),
      );
}

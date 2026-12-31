import 'package:flutter/material.dart';

import '../theme.dart';

/// A box to paste a link into.
class LinkField extends StatefulWidget {
  const LinkField(this.add, {this.hint = 'Paste a magnet link', this.label = 'Add magnet', this.wait = "Fetching the torrent's contents…", super.key});

  /// What the box asks for, what its button says, and what is told meanwhile.
  final String hint, label, wait;

  /// Takes the link; returns what was wrong with it, or null.
  final Future<String?> Function(String link) add;

  @override
  State<LinkField> createState() => _LinkFieldState();
}

class _LinkFieldState extends State<LinkField> {
  final _link = TextEditingController();
  bool _adding = false;
  String _problem = '';

  @override
  void dispose() {
    _link.dispose();
    super.dispose();
  }

  Future<void> _add() async {
    if (_adding || _link.text.trim().isEmpty) return;
    setState(() {
      _adding = true;
      _problem = '';
    });
    final problem = await widget.add(_link.text);
    if (!mounted) return;
    setState(() {
      _adding = false;
      _problem = problem ?? '';
      if (problem == null) _link.clear();
    });
  }

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          Expanded(
            child: TextField(
              controller: _link,
              enabled: !_adding,
              decoration: InputDecoration(hintText: widget.hint),
              onSubmitted: (_) => _add(),
            ),
          ),
          const SizedBox(width: 8),
          OutlinedButton(onPressed: _adding ? null : _add, child: Text(widget.label)),
        ]),
        if (_adding) Padding(padding: const EdgeInsets.only(top: 8), child: Text(widget.wait, style: const TextStyle(color: muted))),
        if (_problem.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 8), child: SelectableText(_problem, style: const TextStyle(color: muted))),
      ]);
}

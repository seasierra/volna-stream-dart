import 'package:flutter/material.dart';

import '../model.dart';
import '../theme.dart';

Future<void> showKeyDialog(BuildContext context, AppModel model, Addon addon) =>
    showDialog<void>(context: context, builder: (_) => _KeyDialog(model, addon));

/// Takes the user's own key for an addon.
class _KeyDialog extends StatefulWidget {
  const _KeyDialog(this.model, this.addon);
  final AppModel model;
  final Addon addon;

  @override
  State<_KeyDialog> createState() => _KeyDialogState();
}

class _KeyDialogState extends State<_KeyDialog> {
  final _key = TextEditingController();
  bool _checking = false;
  String _problem = '';

  @override
  void dispose() {
    _key.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    if (_checking || _key.text.trim().isEmpty) return;
    setState(() {
      _checking = true;
      _problem = '';
    });
    try {
      await widget.model.saveKey(widget.addon, _key.text.trim());
      if (mounted) Navigator.pop(context);
    } catch (error) {
      if (mounted) {
        setState(() {
          _checking = false;
          _problem = '$error';
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) => Dialog(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 560),
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              Text('Your ${widget.addon.keyName}', style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w600)),
              if (widget.addon.keyHelp.isNotEmpty) ...[const SizedBox(height: 12), Text(widget.addon.keyHelp, style: const TextStyle(color: muted))],
              if (widget.addon.keyUrl != null) ...[const SizedBox(height: 6), SelectableText(widget.addon.keyUrl!, style: const TextStyle(color: link))],
              const SizedBox(height: 12),
              TextField(
                controller: _key,
                obscureText: true,
                autofocus: true,
                enabled: !_checking,
                decoration: InputDecoration(hintText: widget.addon.keyName),
                onSubmitted: (_) => _save(),
              ),
              if (_problem.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 8), child: SelectableText(_problem, style: const TextStyle(color: danger))),
              const SizedBox(height: 16),
              Row(mainAxisAlignment: MainAxisAlignment.end, children: [
                OutlinedButton(onPressed: () => Navigator.pop(context), child: const Text('Cancel')),
                const SizedBox(width: 8),
                FilledButton(onPressed: _checking ? null : _save, child: Text(_checking ? 'Checking…' : 'Save')),
              ]),
              if (widget.addon.credit != null) ...[
                const SizedBox(height: 16),
                Text(widget.addon.credit!, style: const TextStyle(color: faint, fontSize: 12)),
              ],
            ]),
          ),
        ),
      );
}

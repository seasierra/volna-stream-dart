import 'package:file_selector/file_selector.dart';
import 'package:flutter/material.dart';

import '../model.dart';
import '../theme.dart';
import 'downloads.dart';

/// What is installed, with a switch for each addon and a way to install more.
class AddonsView extends StatelessWidget {
  const AddonsView(this.model, {super.key});
  final AppModel model;

  Future<void> _install() async {
    final folder = await getDirectoryPath(confirmButtonText: 'Install');
    if (folder != null) await model.installAddon(folder);
  }

  @override
  Widget build(BuildContext context) => ListView(padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 20), children: [
        Row(children: [
          const Expanded(child: Text('Addons', style: TextStyle(fontSize: 22, fontWeight: FontWeight.w700))),
          FilledButton(onPressed: _install, child: const Text('Install from folder')),
          const SizedBox(width: 8),
          OutlinedButton(onPressed: () => model.toggle(Screen.addons), child: const Text('Close')),
        ]),
        const SizedBox(height: 10),
        const Text(
          'An addon finds magnet links for the title you select. It is a program that runs with your rights on this PC, so install only those you trust.',
          style: TextStyle(color: muted),
        ),
        const SizedBox(height: 14),
        if (model.addonsNote.isNotEmpty)
          Padding(padding: const EdgeInsets.only(bottom: 14), child: SelectableText(model.addonsNote, style: const TextStyle(color: danger))),
        if (model.addons.isEmpty) const Text('None installed. The library, the search and your own torrents work without any.', style: TextStyle(color: muted)),
        for (final addon in model.addons) _AddonCard(model, addon, key: ValueKey(addon.id)),
      ]);
}

class _AddonCard extends StatelessWidget {
  const _AddonCard(this.model, this.addon, {super.key});
  final AppModel model;
  final Addon addon;

  static const _kinds = {'magnets': 'Magnet links'};

  @override
  Widget build(BuildContext context) {
    final about = [for (final kind in addon.provides) _kinds[kind] ?? kind, if (addon.version.isNotEmpty) addon.version].join(' · ');
    return Container(
      margin: const EdgeInsets.only(bottom: 10),
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
      decoration: BoxDecoration(color: panel, border: Border.all(color: line), borderRadius: BorderRadius.circular(12)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(addon.name, style: const TextStyle(fontWeight: FontWeight.w700)),
              if (about.isNotEmpty) Text(about, style: const TextStyle(color: muted)),
            ]),
          ),
          if (addon.problem == null)
            Semantics(
              label: addon.name,
              child: Switch(value: addon.enabled, onChanged: (on) => model.enableAddon(addon, on)),
            ),
        ]),
        if (addon.description.isNotEmpty) ...[const SizedBox(height: 8), Text(addon.description, style: const TextStyle(color: soft))],
        if (addon.problem != null) ...[const SizedBox(height: 8), SelectableText(addon.problem!, style: const TextStyle(color: danger))],
        const SizedBox(height: 8),
        ConfirmButton('Remove', 'Confirm: remove with its data', () => model.removeAddon(addon)),
      ]),
    );
  }
}

import 'package:file_selector/file_selector.dart';
import 'package:flutter/material.dart';

import '../model.dart';
import '../theme.dart';
import 'downloads.dart';
import 'link_field.dart';

/// What is installed, with a switch for each addon and ways to install more.
class AddonsView extends StatelessWidget {
  const AddonsView(this.model, {super.key});
  final AppModel model;

  Future<void> _openFile(BuildContext context) async {
    // Any file can be picked, as Android knows no such type; the core tells what is no addon.
    final file = await openFile(acceptedTypeGroups: const [XTypeGroup(label: 'Addons', extensions: ['volna', 'zip']), XTypeGroup(label: 'All files')]);
    if (file != null && context.mounted) await offerAddon(context, model, file.path);
  }

  @override
  Widget build(BuildContext context) => ListView(padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 20), children: [
        Row(children: [
          const Expanded(child: Text('Addons', style: TextStyle(fontSize: 22, fontWeight: FontWeight.w700))),
          OutlinedButton(onPressed: () => model.toggle(Screen.addons), child: const Text('Close')),
        ]),
        const SizedBox(height: 10),
        const Text(
          'An addon finds magnet links for the title you select. It can reach only the sites it names, and none of your files.',
          style: TextStyle(color: muted),
        ),
        const SizedBox(height: 14),
        LinkField((link) async {
          await offerAddon(context, model, link);
          // What went wrong is told below.
          return null;
        }, hint: "Paste a link to an addon", label: 'Install', wait: 'Installing…'),
        const SizedBox(height: 8),
        Align(
          alignment: Alignment.centerLeft,
          child: OutlinedButton.icon(
            onPressed: () => _openFile(context),
            icon: const Icon(Icons.folder_open_rounded, size: 20),
            label: const Text('Install from file'),
          ),
        ),
        const SizedBox(height: 14),
        if (model.addonsNote.isNotEmpty)
          Padding(padding: const EdgeInsets.only(bottom: 14), child: SelectableText(model.addonsNote, style: const TextStyle(color: soft))),
        if (model.addons.isEmpty) const Text('None installed. The library, the search and your own torrents work without any.', style: TextStyle(color: muted)),
        for (final addon in model.addons) _AddonCard(model, addon, key: ValueKey(addon.id)),
      ]);
}

/// Reads an addon and installs it if the user agrees to what it asks for.
Future<void> offerAddon(BuildContext context, AppModel model, String source) async {
  final found = await model.readAddon(source);
  if (found == null || !context.mounted) return;
  final before = model.addons.where((a) => a.id == found.id).firstOrNull?.manifest;
  final agreed = await showDialog<bool>(
    context: context,
    builder: (context) => AlertDialog(
      title: Text(before == null ? 'Install ${found.name}?' : 'Replace ${found.name}?'),
      content: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 460),
        child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(
            [
              before == null ? 'Version ${found.version}' : 'Version ${before.version} is installed, this is ${found.version}',
              if (found.author.isNotEmpty) 'by ${found.author}',
            ].join(', '),
            style: const TextStyle(color: muted),
          ),
          if (found.description.isNotEmpty) ...[const SizedBox(height: 12), Text(found.description)],
          const SizedBox(height: 12),
          Text(found.hosts.isEmpty ? 'It reaches no sites.' : 'It will send the titles you select to:\n${found.hosts.join('\n')}'),
        ]),
      ),
      actions: [
        OutlinedButton(onPressed: () => Navigator.pop(context, false), child: const Text('Cancel')),
        FilledButton(onPressed: () => Navigator.pop(context, true), child: Text(before == null ? 'Install' : 'Replace')),
      ],
    ),
  );
  if (agreed ?? false) await model.installAddon(found);
}

class _AddonCard extends StatelessWidget {
  const _AddonCard(this.model, this.addon, {super.key});
  final AppModel model;
  final Addon addon;

  @override
  Widget build(BuildContext context) {
    final manifest = addon.manifest;
    final source = addon.source;
    return Container(
      margin: const EdgeInsets.only(bottom: 10),
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
      decoration: BoxDecoration(color: panel, border: Border.all(color: line), borderRadius: BorderRadius.circular(12)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(addon.name, style: const TextStyle(fontWeight: FontWeight.w700)),
              if (manifest != null)
                Text([manifest.version, if (manifest.author.isNotEmpty) manifest.author, ...manifest.hosts].join(' · '), style: const TextStyle(color: muted)),
            ]),
          ),
          if (manifest != null)
            Semantics(
              label: addon.name,
              child: Switch(value: addon.enabled, onChanged: (on) => model.enableAddon(addon, on)),
            ),
        ]),
        if (manifest != null && manifest.description.isNotEmpty) ...[const SizedBox(height: 8), Text(manifest.description, style: const TextStyle(color: soft))],
        if (addon.problem != null) ...[const SizedBox(height: 8), SelectableText(addon.problem!, style: const TextStyle(color: danger))],
        const SizedBox(height: 8),
        Wrap(spacing: 8, runSpacing: 8, children: [
          if (source != null) OutlinedButton(onPressed: () => offerAddon(context, model, source), child: const Text('Update')),
          ConfirmButton('Remove', 'Confirm: remove', () => model.removeAddon(addon)),
        ]),
      ]),
    );
  }
}

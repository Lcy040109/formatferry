import 'package:desktop_drop/desktop_drop.dart';
import 'package:flutter/foundation.dart';
import 'package:image_picker/image_picker.dart';
import 'package:flutter/material.dart';

import '../data/backend.dart';
import '../data/models.dart';
import '../design/logo.dart';
import '../i18n/strings.dart';
import '../state/app_state.dart';
import '../widgets/common.dart';
import 'convert_page.dart';
import 'queue_page.dart';

class HomePage extends StatefulWidget {
  const HomePage({
    super.key,
    required this.state,
    required this.onNavigate,
  });

  final AppState state;
  final void Function(int index) onNavigate;

  @override
  State<HomePage> createState() => _HomePageState();
}

class _HomePageState extends State<HomePage> {
  bool _dragging = false;

  Future<void> _openPicker() async {
    final files = await pickInputFiles();
    if (files.isEmpty || !mounted) return;
    final ok = await openConvertPage(context, widget.state, files);
    if (ok == true && mounted) widget.onNavigate(2);
  }

  Future<void> _openWithFiles(List<InputFile> files) async {
    if (files.isEmpty) return;
    final ok = await openConvertPage(context, widget.state, files);
    if (ok == true && mounted) widget.onNavigate(2);
  }

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    final theme = Theme.of(context);
    final caps = widget.state.capabilities;

    final content = CustomScrollView(
      slivers: [
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(24, 24, 24, 0),
          sliver: SliverToBoxAdapter(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (widget.state.capabilityError != null)
                  _EngineBanner(
                    message: widget.state.capabilityError!,
                    onRetry: widget.state.loadCapabilities,
                  ),
                _HeroCard(
                  state: widget.state,
                  onPick: _openPicker,
                  onDropHint: () {},
                ),
                const SizedBox(height: 24),
                _DropZone(
                  dragging: _dragging,
                  onOpen: _openPicker,
                  onFiles: _openWithFiles,
                  child: _QuickTools(
                    state: widget.state,
                    onOpen: (cap) async {
                      final ok = await openConvertPage(
                          context, widget.state, const [], operationId: cap.operation.id);
                      if (ok == true && mounted) widget.onNavigate(2);
                    },
                    onSeeAll: () => widget.onNavigate(1),
                  ),
                ),
                if (caps != null) ...[
                  const SizedBox(height: 18),
                  Wrap(
                    spacing: 10,
                    runSpacing: 10,
                    children: caps.engines
                        .map((e) => _EngineChip(engine: e))
                        .toList(),
                  ),
                ],
                const SizedBox(height: 26),
                SectionHeader(
                  title: t.recent,
                  trailing: TextButton(
                    onPressed: () => widget.onNavigate(3),
                    child: Text(t.seeAll),
                  ),
                ),
                const SizedBox(height: 10),
              ],
            ),
          ),
        ),
        if (widget.state.jobs.isEmpty)
          SliverToBoxAdapter(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(24, 10, 24, 40),
              child: Text(
                t.noJobsYet,
                style: theme.textTheme.bodyMedium
                    ?.copyWith(color: theme.colorScheme.onSurfaceVariant),
              ),
            ),
          )
        else
          SliverPadding(
            padding: const EdgeInsets.fromLTRB(24, 0, 24, 40),
            sliver: SliverList.separated(
              itemCount: widget.state.jobs.take(4).length,
              separatorBuilder: (_, __) => const SizedBox(height: 10),
              itemBuilder: (context, index) {
                final job = widget.state.jobs[index];
                return JobTile(
                  job: job,
                  opTitle: _opTitle(job, chinese),
                  onTap: () => showJobSheet(context, widget.state, job),
                );
              },
            ),
          ),
      ],
    );

    if (kIsWeb) return content;
    return DropTarget(
      onDragEntered: (_) => setState(() => _dragging = true),
      onDragExited: (_) => setState(() => _dragging = false),
      onDragDone: (detail) async {
        setState(() => _dragging = false);
        final files = detail.files
            .map((f) => InputFile(name: f.name, path: f.path))
            .toList();
        await _openWithFiles(files);
      },
      child: content,
    );
  }

  String _opTitle(JobView job, bool chinese) {
    final cap = widget.state.capabilities?.byId(job.op);
    return cap?.operation.title(chinese) ?? job.op;
  }
}

class _HeroCard extends StatelessWidget {
  const _HeroCard({
    required this.state,
    required this.onPick,
    required this.onDropHint,
  });

  final AppState state;
  final VoidCallback onPick;
  final VoidCallback onDropHint;

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final theme = Theme.of(context);
    final caps = state.capabilities;
    final modeLabel = switch (state.backend?.kind) {
      'lan' => t.modeLan,
      'selfhost' => t.modeSelfHost,
      _ => t.modeLocal,
    };

    return Container(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(24),
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [
            theme.colorScheme.primary.withValues(alpha: 0.16),
            theme.colorScheme.surfaceContainerLow,
          ],
        ),
        border: Border.all(
          color: theme.colorScheme.primary.withValues(alpha: 0.18),
        ),
      ),
      padding: const EdgeInsets.fromLTRB(26, 26, 26, 24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const BrandLockup(size: 34, showTagline: false),
              const Spacer(),
              Container(
                padding:
                    const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                decoration: BoxDecoration(
                  color: theme.colorScheme.surface.withValues(alpha: 0.7),
                  borderRadius: BorderRadius.circular(20),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    AccentDot(color: theme.colorScheme.primary, size: 8),
                    const SizedBox(width: 6),
                    Text(modeLabel, style: theme.textTheme.labelSmall),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 20),
          Text(
            t.heroTitle,
            style: theme.textTheme.headlineSmall?.copyWith(
              fontWeight: FontWeight.w700,
              height: 1.25,
            ),
          ),
          const SizedBox(height: 10),
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 560),
            child: Text(
              t.heroBody,
              style: theme.textTheme.bodyMedium?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
                height: 1.5,
              ),
            ),
          ),
          const SizedBox(height: 20),
          Wrap(
            spacing: 12,
            runSpacing: 10,
            children: [
              FilledButton.icon(
                onPressed: onPick,
                icon: const Icon(Icons.upload_file, size: 18),
                label: Text(t.pickFiles),
              ),
              if (caps != null)
                OutlinedButton.icon(
                  onPressed: () => _showMatrix(context, caps),
                  icon: const Icon(Icons.grid_view_rounded, size: 18),
                  label: Text(
                    '${caps.counts.available}/${caps.counts.operations} ${t.operationsAvailable}',
                  ),
                ),
              if (!kIsWeb)
                OutlinedButton.icon(
                  onPressed: () => _openCamera(context),
                  icon: const Icon(Icons.camera_alt_outlined, size: 18),
                  label: Text(t.scanDocument),
                ),
            ],
          ),
        ],
      ),
    );
  }

  Future<void> _openCamera(BuildContext context) async {
    // 相机只存在于移动/带摄像头的设备；不可用时如实提示，不做假界面。
    try {
      final picker = ImagePicker();
      final shot = await picker.pickImage(
        source: ImageSource.camera,
        maxWidth: 2600,
      );
      if (shot == null || !context.mounted) return;
      final file = InputFile(name: shot.name, path: shot.path);
      final ok = await openConvertPage(context, state, [file]);
      if (ok == true && context.mounted) {
        Navigator.of(context).popUntil((route) => route.isFirst);
      }
    } catch (e) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('camera unavailable: $e')),
      );
    }
  }

  void _showMatrix(BuildContext context, CapabilityMatrix caps) {
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      builder: (_) => DraggableScrollableSheet(
        expand: false,
        initialChildSize: 0.8,
        builder: (context, controller) => CapabilitySheet(
          caps: caps,
          controller: controller,
        ),
      ),
    );
  }
}

class _DropZone extends StatelessWidget {
  const _DropZone({
    required this.dragging,
    required this.onOpen,
    required this.onFiles,
    required this.child,
  });

  final bool dragging;
  final VoidCallback onOpen;
  final Future<void> Function(List<InputFile>) onFiles;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return AnimatedContainer(
      duration: const Duration(milliseconds: 160),
      padding: const EdgeInsets.all(2),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(20),
        border: Border.all(
          color: dragging
              ? theme.colorScheme.primary
              : theme.colorScheme.outlineVariant.withValues(alpha: 0.4),
          width: dragging ? 2 : 1,
        ),
      ),
      child: child,
    );
  }
}

class _QuickTools extends StatelessWidget {
  const _QuickTools({
    required this.state,
    required this.onOpen,
    required this.onSeeAll,
  });

  final AppState state;
  final void Function(Capability) onOpen;
  final VoidCallback onSeeAll;

  static const _featured = [
    'pdf.merge',
    'pdf.to_word',
    'image.compress',
    'media.video.convert',
    'doc.office_to_pdf',
    'media.audio.extract',
    'ocr.image',
    'archive.compress',
  ];

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final caps = state.capabilities;
    final theme = Theme.of(context);

    if (caps == null) {
      return Padding(
        padding: const EdgeInsets.all(20),
        child: Text(
          state.loadingCapabilities ? '…' : (state.capabilityError ?? ''),
          style: theme.textTheme.bodySmall,
        ),
      );
    }

    final items = <Capability>[];
    for (final id in _featured) {
      final cap = caps.byId(id);
      if (cap != null && cap.available) items.add(cap);
    }
    for (final cap in caps.available) {
      if (items.length >= 8) break;
      if (!items.any((c) => c.operation.id == cap.operation.id)) {
        items.add(cap);
      }
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(18, 16, 18, 6),
          child: SectionHeader(
            title: t.quickTools,
            subtitle: t.dropHint,
            trailing: TextButton(onPressed: onSeeAll, child: Text(t.seeAll)),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(14, 4, 14, 16),
          child: Wrap(
            spacing: 10,
            runSpacing: 10,
            children: items
                .map((cap) => _ToolCard(
                      capability: cap,
                      onTap: () => onOpen(cap),
                    ))
                .toList(),
          ),
        ),
      ],
    );
  }
}

class _ToolCard extends StatelessWidget {
  const _ToolCard({required this.capability, required this.onTap});

  final Capability capability;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    final theme = Theme.of(context);
    return InkWell(
      onTap: onTap,
      borderRadius: BorderRadius.circular(14),
      child: Container(
        width: 208,
        padding: const EdgeInsets.all(14),
        decoration: BoxDecoration(
          color: theme.colorScheme.surfaceContainerLow,
          borderRadius: BorderRadius.circular(14),
          border: Border.all(
            color: theme.colorScheme.outlineVariant.withValues(alpha: 0.5),
          ),
        ),
        child: Row(
          children: [
            Container(
              width: 38,
              height: 38,
              decoration: BoxDecoration(
                color: theme.colorScheme.primary.withValues(alpha: 0.12),
                borderRadius: BorderRadius.circular(10),
              ),
              child: Icon(
                iconForCategory(capability.operation.category),
                size: 20,
                color: theme.colorScheme.primary,
              ),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    capability.operation.title(chinese),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodyMedium
                        ?.copyWith(fontWeight: FontWeight.w600),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    capability.operation.inputExts.take(3).join(' / ') +
                        (capability.operation.inputExts.length > 3
                            ? ' …'
                            : ''),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.labelSmall?.copyWith(
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
            Icon(Icons.arrow_forward_ios,
                size: 12, color: theme.colorScheme.outline),
          ],
        ),
      ),
    );
  }
}

class _EngineChip extends StatelessWidget {
  const _EngineChip({required this.engine});
  final EngineInfo engine;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final color =
        engine.available ? theme.colorScheme.primary : theme.colorScheme.error;
    return Tooltip(
      message: engine.available
          ? (engine.version ?? 'ready')
          : (engine.reasonZh ?? engine.reasonEn ?? 'unavailable'),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
        decoration: BoxDecoration(
          color: color.withValues(alpha: 0.08),
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: color.withValues(alpha: 0.25)),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            AccentDot(color: color, size: 7),
            const SizedBox(width: 6),
            Text(engineLabel(engine.id), style: theme.textTheme.labelSmall),
            if (engine.version != null) ...[
              const SizedBox(width: 4),
              Text(
                engine.version!.split(' ').first,
                style: theme.textTheme.labelSmall?.copyWith(
                  color: theme.colorScheme.onSurfaceVariant,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _EngineBanner extends StatelessWidget {
  const _EngineBanner({required this.message, required this.onRetry});
  final String message;
  final Future<void> Function() onRetry;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Container(
      margin: const EdgeInsets.only(bottom: 16),
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: theme.colorScheme.errorContainer.withValues(alpha: 0.5),
        borderRadius: BorderRadius.circular(14),
      ),
      child: Row(
        children: [
          Icon(Icons.report_gmailerrorred,
              color: theme.colorScheme.error, size: 20),
          const SizedBox(width: 10),
          Expanded(
            child: Text(
              message,
              style: theme.textTheme.bodySmall
                  ?.copyWith(color: theme.colorScheme.onErrorContainer),
            ),
          ),
          TextButton(onPressed: onRetry, child: const Text('retry')),
        ],
      ),
    );
  }
}

/// 能力矩阵弹层：列出全部操作，不可用的显示真实原因。
class CapabilitySheet extends StatelessWidget {
  const CapabilitySheet({
    super.key,
    required this.caps,
    required this.controller,
  });

  final CapabilityMatrix caps;
  final ScrollController controller;

  @override
  Widget build(BuildContext context) {
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    final theme = Theme.of(context);
    return ListView(
      controller: controller,
      padding: const EdgeInsets.fromLTRB(20, 0, 20, 24),
      children: [
        Text(
          chinese ? '能力矩阵' : 'Capability matrix',
          style: theme.textTheme.titleMedium
              ?.copyWith(fontWeight: FontWeight.w700),
        ),
        const SizedBox(height: 4),
        Text(
          '${caps.app} ${caps.version} · ${caps.platform}/${caps.arch} · '
          '${caps.counts.available}/${caps.counts.operations}',
          style: theme.textTheme.bodySmall
              ?.copyWith(color: theme.colorScheme.onSurfaceVariant),
        ),
        const SizedBox(height: 14),
        for (final cap in caps.capabilities)
          ListTile(
            dense: true,
            contentPadding: EdgeInsets.zero,
            leading: Icon(iconForCategory(cap.operation.category), size: 19),
            title: Text(cap.operation.title(chinese)),
            subtitle: Text(
              cap.availability.isAvailable
                  ? '${cap.operation.inputExts.join(', ')} → ${cap.operation.outputExt}'
                  : (chinese
                      ? cap.availability.detailZh()
                      : (cap.availability.noteEn ??
                          cap.availability.reasonEn ??
                          '')),
            ),
            trailing: cap.availability.isAvailable
                ? const Icon(Icons.check_circle, size: 16)
                : Text(
                    chinese
                        ? cap.availability.labelZh()
                        : cap.availability.labelEn(),
                    style: theme.textTheme.labelSmall
                        ?.copyWith(color: theme.colorScheme.outline),
                  ),
          ),
      ],
    );
  }
}

import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:share_plus/share_plus.dart';
import 'package:url_launcher/url_launcher.dart';

import '../data/models.dart';
import '../i18n/strings.dart';
import '../state/app_state.dart';
import '../widgets/common.dart';

void showJobSheet(BuildContext context, AppState state, JobView job) {
  showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (_) => JobDetailSheet(state: state, jobId: job.id),
  );
}

class QueuePage extends StatelessWidget {
  const QueuePage({super.key, required this.state});

  final AppState state;

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    return AnimatedBuilder(
      animation: state,
      builder: (context, _) {
        final active = state.activeJobs;
        final recent = state.jobs.where((j) => !j.isActive).take(6).toList();
        return ListView(
          padding: const EdgeInsets.fromLTRB(24, 22, 24, 40),
          children: [
            SectionHeader(
              title: t.queue,
              subtitle: chinese
                  ? '并发由引擎与本机资源决定，暂停仅在引擎支持时可用'
                  : 'Parallelism follows engine and device limits',
              trailing: IconButton(
                tooltip: 'refresh',
                onPressed: state.loadHistory,
                icon: const Icon(Icons.refresh, size: 20),
              ),
            ),
            const SizedBox(height: 12),
            if (active.isEmpty)
              EmptyState(
                icon: Icons.inbox_outlined,
                title: t.noActiveJobs,
                body: chinese ? t.pausedNotSupported : t.pausedNotSupported,
              )
            else
              ...active.map((job) => Padding(
                    padding: const EdgeInsets.only(bottom: 10),
                    child: JobTile(
                      job: job,
                      opTitle: _opTitle(job, chinese),
                      onTap: () => showJobSheet(context, state, job),
                      onCancel: () => state.cancelJob(job.id),
                    ),
                  )),
            if (recent.isNotEmpty) ...[
              const SizedBox(height: 22),
              SectionHeader(title: chinese ? '刚刚完成' : 'Recently finished'),
              const SizedBox(height: 10),
              ...recent.map((job) => Padding(
                    padding: const EdgeInsets.only(bottom: 10),
                    child: JobTile(
                      job: job,
                      opTitle: _opTitle(job, chinese),
                      onTap: () => showJobSheet(context, state, job),
                      onRetry: job.canRetry
                          ? () => _retry(context, job)
                          : null,
                      onDelete: () => state.deleteJob(job.id),
                    ),
                  )),
            ],
          ],
        );
      },
    );
  }

  String _opTitle(JobView job, bool chinese) {
    final cap = state.capabilities?.byId(job.op);
    return cap?.operation.title(chinese) ?? job.op;
  }

  Future<void> _retry(BuildContext context, JobView job) async {
    try {
      await state.retryJob(job.id);
    } catch (e) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(e.toString().replaceFirst('Bad state: ', ''))),
      );
    }
  }
}

class HistoryPage extends StatefulWidget {
  const HistoryPage({super.key, required this.state});

  final AppState state;

  @override
  State<HistoryPage> createState() => _HistoryPageState();
}

class _HistoryPageState extends State<HistoryPage> {
  String _filter = 'all';

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    return AnimatedBuilder(
      animation: widget.state,
      builder: (context, _) {
        final jobs = widget.state.jobs.where((job) {
          return switch (_filter) {
            'active' => job.isActive,
            'done' => job.isDone,
            'failed' => job.isFailed,
            _ => true,
          };
        }).toList();

        return Column(
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 22, 24, 8),
              child: Row(
                children: [
                  Expanded(
                    child: SectionHeader(
                      title: t.history,
                      subtitle: chinese
                          ? '记录存在本机 SQLite，删除记录不会删除产物文件'
                          : 'Stored in local SQLite; deleting a record never deletes files',
                    ),
                  ),
                  TextButton.icon(
                    onPressed: () => _confirmClear(context, chinese),
                    icon: const Icon(Icons.cleaning_services_outlined, size: 18),
                    label: Text(t.clearHistory),
                  ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 24),
              child: Wrap(
                spacing: 8,
                children: [
                  for (final entry in {
                    'all': t.filterAll,
                    'active': t.filterActive,
                    'done': t.filterDone,
                    'failed': t.filterFailed,
                  }.entries)
                    ChoiceChip(
                      label: Text(entry.value),
                      selected: _filter == entry.key,
                      onSelected: (_) => setState(() => _filter = entry.key),
                    ),
                ],
              ),
            ),
            const SizedBox(height: 10),
            Expanded(
              child: jobs.isEmpty
                  ? EmptyState(
                      icon: Icons.history,
                      title: t.emptyHistory,
                      body: chinese ? t.noJobsYet : t.noJobsYet,
                    )
                  : ListView.separated(
                      padding: const EdgeInsets.fromLTRB(24, 6, 24, 32),
                      itemCount: jobs.length,
                      separatorBuilder: (_, __) => const SizedBox(height: 10),
                      itemBuilder: (context, index) {
                        final job = jobs[index];
                        return JobTile(
                          job: job,
                          opTitle: widget.state.capabilities
                                  ?.byId(job.op)
                                  ?.operation
                                  .title(chinese) ??
                              job.op,
                          onTap: () => showJobSheet(context, widget.state, job),
                          onCancel: job.isActive
                              ? () => widget.state.cancelJob(job.id)
                              : null,
                          onDelete: () => widget.state.deleteJob(job.id),
                        );
                      },
                    ),
            ),
          ],
        );
      },
    );
  }

  Future<void> _confirmClear(BuildContext context, bool chinese) async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(context.t.clearHistory),
        content: Text(context.t.confirmClearHistory),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: Text(context.t.no),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: Text(context.t.yes),
          ),
        ],
      ),
    );
    if (ok == true) {
      await widget.state.clearHistory();
    }
  }
}

/// 任务详情：真实日志、错误原文、产物列表与打开/分享入口。
class JobDetailSheet extends StatefulWidget {
  const JobDetailSheet({super.key, required this.state, required this.jobId});

  final AppState state;
  final String jobId;

  @override
  State<JobDetailSheet> createState() => _JobDetailSheetState();
}

class _JobDetailSheetState extends State<JobDetailSheet> {
  bool _showAllLogs = false;

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    final theme = Theme.of(context);
    return AnimatedBuilder(
      animation: widget.state,
      builder: (context, _) {
        final job = widget.state.jobs.firstWhere(
          (j) => j.id == widget.jobId,
          orElse: () => JobView(
            id: widget.jobId,
            op: '',
            engine: '',
            state: 'unknown',
            progress: 0,
            message: '',
            createdAt: DateTime.now(),
            updatedAt: DateTime.now(),
            inputs: const [],
            outputs: const [],
            logs: const [],
          ),
        );
        final cap = widget.state.capabilities?.byId(job.op);
        final logs = _showAllLogs ? job.logs : job.logs.take(6).toList();

        return DraggableScrollableSheet(
          expand: false,
          initialChildSize: 0.75,
          maxChildSize: 0.95,
          builder: (context, controller) => ListView(
            controller: controller,
            padding: const EdgeInsets.fromLTRB(22, 4, 22, 30),
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      cap?.operation.title(chinese) ?? job.op,
                      style: theme.textTheme.titleMedium
                          ?.copyWith(fontWeight: FontWeight.w700),
                    ),
                  ),
                  StatusPill(job: job),
                ],
              ),
              const SizedBox(height: 6),
              Text(
                '${job.engine} · ${job.id}',
                style: theme.textTheme.labelSmall
                    ?.copyWith(color: theme.colorScheme.onSurfaceVariant),
              ),
              if (job.isActive) ...[
                const SizedBox(height: 16),
                LinearProgressIndicator(
                  value: job.progress <= 0 ? null : job.progress / 100,
                  minHeight: 7,
                  borderRadius: BorderRadius.circular(4),
                ),
                const SizedBox(height: 6),
                Text('${job.progress}% · ${job.message}',
                    style: theme.textTheme.bodySmall),
              ],
              if (job.outputs.isNotEmpty) ...[
                const SizedBox(height: 18),
                SectionHeader(title: chinese ? '产物' : 'Outputs'),
                const SizedBox(height: 8),
                ...job.outputs.map((o) => Card(
                      child: ListTile(
                        leading: const Icon(Icons.check_circle_outline),
                        title: Text(o.name,
                            maxLines: 1, overflow: TextOverflow.ellipsis),
                        subtitle: Text(o.prettySize),
                        trailing: Wrap(
                          spacing: 2,
                          children: [
                            IconButton(
                              tooltip: t.openOutput,
                              icon: const Icon(Icons.open_in_new, size: 18),
                              onPressed: () => _openOutput(job, o),
                            ),
                            IconButton(
                              tooltip: t.share,
                              icon: const Icon(Icons.share_outlined, size: 18),
                              onPressed: () => _share(job, o),
                            ),
                          ],
                        ),
                      ),
                    )),
              ],
              if (job.error != null) ...[
                const SizedBox(height: 16),
                Container(
                  padding: const EdgeInsets.all(14),
                  decoration: BoxDecoration(
                    color: theme.colorScheme.errorContainer
                        .withValues(alpha: 0.45),
                    borderRadius: BorderRadius.circular(12),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(t.errorDetails,
                          style: theme.textTheme.labelLarge?.copyWith(
                              color: theme.colorScheme.onErrorContainer)),
                      const SizedBox(height: 6),
                      SelectableText(
                        job.error!,
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: theme.colorScheme.onErrorContainer,
                          fontFamily: 'monospace',
                        ),
                      ),
                    ],
                  ),
                ),
              ],
              const SizedBox(height: 16),
              SectionHeader(
                title: t.logs,
                trailing: job.logs.length > 6
                    ? TextButton(
                        onPressed: () =>
                            setState(() => _showAllLogs = !_showAllLogs),
                        child: Text(_showAllLogs
                            ? (chinese ? '收起' : 'Less')
                            : (chinese ? '全部' : 'All')),
                      )
                    : null,
              ),
              const SizedBox(height: 8),
              Container(
                width: double.infinity,
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  color: theme.colorScheme.surfaceContainerHighest
                      .withValues(alpha: 0.4),
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Text(
                  logs.isEmpty ? '—' : logs.join('\n'),
                  style: const TextStyle(
                    fontFamily: 'monospace',
                    fontSize: 11.5,
                    height: 1.45,
                  ),
                ),
              ),
              const SizedBox(height: 20),
              Row(
                children: [
                  if (job.isActive)
                    OutlinedButton.icon(
                      onPressed: () => widget.state.cancelJob(job.id),
                      icon: const Icon(Icons.stop_circle_outlined, size: 18),
                      label: Text(t.cancel),
                    ),
                  const Spacer(),
                  if (!job.isActive)
                    TextButton.icon(
                      onPressed: () async {
                        await widget.state.deleteJob(job.id);
                        if (context.mounted) Navigator.pop(context);
                      },
                      icon: const Icon(Icons.delete_outline, size: 18),
                      label: Text(t.remove),
                    ),
                ],
              ),
            ],
          ),
        );
      },
    );
  }

  Future<void> _openOutput(JobView job, JobOutput output) async {
    final backend = widget.state.backend;
    if (backend == null) return;
    if (kIsWeb) {
      final uri = backend.downloadUri(job, output.index);
      if (uri != null) {
        await launchUrl(uri, mode: LaunchMode.externalApplication);
      }
      return;
    }
    final path = output.path;
    if (path == null) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(context.t.outputSavedTo)),
      );
      return;
    }
    try {
      if (Platform.isWindows) {
        await Process.run('explorer', [path]);
      } else if (Platform.isMacOS) {
        await Process.run('open', ['-R', path]);
      } else {
        await Process.run('xdg-open', [File(path).parent.path]);
      }
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(e.toString())));
    }
  }

  Future<void> _share(JobView job, JobOutput output) async {
    if (kIsWeb) {
      final uri = widget.state.backend?.downloadUri(job, output.index);
      if (uri != null) {
        await launchUrl(uri, mode: LaunchMode.externalApplication);
      }
      return;
    }
    if (output.path == null) return;
    await Share.shareXFiles([XFile(output.path!)], text: output.name);
  }
}

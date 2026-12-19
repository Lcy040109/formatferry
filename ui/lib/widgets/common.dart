import 'package:flutter/material.dart';

import '../data/models.dart';
import '../design/logo.dart';

class SectionHeader extends StatelessWidget {
  const SectionHeader({
    super.key,
    required this.title,
    this.trailing,
    this.subtitle,
  });

  final String title;
  final String? subtitle;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      children: [
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                title,
                style: theme.textTheme.titleMedium
                    ?.copyWith(fontWeight: FontWeight.w700),
              ),
              if (subtitle != null)
                Padding(
                  padding: const EdgeInsets.only(top: 4),
                  child: Text(
                    subtitle!,
                    style: theme.textTheme.bodySmall
                        ?.copyWith(color: theme.colorScheme.onSurfaceVariant),
                  ),
                ),
            ],
          ),
        ),
        if (trailing != null) trailing!,
      ],
    );
  }
}

class StatusPill extends StatelessWidget {
  const StatusPill({super.key, required this.job});

  final JobView job;

  @override
  Widget build(BuildContext context) {
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    final scheme = Theme.of(context).colorScheme;
    final (color, label) = switch (job.state) {
      'succeeded' => (scheme.primary, chinese ? '完成' : 'Done'),
      'failed' => (scheme.error, chinese ? '失败' : 'Failed'),
      'cancelled' => (scheme.outline, chinese ? '已取消' : 'Cancelled'),
      'running' => (const Color(0xFFE2A03F), chinese ? '进行中' : 'Running'),
      _ => (scheme.onSurfaceVariant, chinese ? '排队中' : 'Queued'),
    };
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.12),
        borderRadius: BorderRadius.circular(20),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          AccentDot(color: color, size: 7),
          const SizedBox(width: 6),
          Text(
            label,
            style: TextStyle(
              fontSize: 12,
              color: color,
              fontWeight: FontWeight.w600,
            ),
          ),
        ],
      ),
    );
  }
}

class JobTile extends StatelessWidget {
  const JobTile({
    super.key,
    required this.job,
    required this.opTitle,
    this.onTap,
    this.onCancel,
    this.onRetry,
    this.onDelete,
    this.trailing,
  });

  final JobView job;
  final String opTitle;
  final VoidCallback? onTap;
  final VoidCallback? onCancel;
  final VoidCallback? onRetry;
  final VoidCallback? onDelete;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    return Card(
      child: InkWell(
        borderRadius: BorderRadius.circular(18),
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      opTitle,
                      style: theme.textTheme.titleSmall
                          ?.copyWith(fontWeight: FontWeight.w600),
                    ),
                  ),
                  StatusPill(job: job),
                  if (trailing != null) ...[
                    const SizedBox(width: 6),
                    trailing!,
                  ],
                ],
              ),
              const SizedBox(height: 6),
              Text(
                job.inputs.isNotEmpty ? job.inputs.join(' · ') : job.id,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: theme.textTheme.bodySmall
                    ?.copyWith(color: theme.colorScheme.onSurfaceVariant),
              ),
              if (job.isActive) ...[
                const SizedBox(height: 12),
                ClipRRect(
                  borderRadius: BorderRadius.circular(6),
                  child: LinearProgressIndicator(
                    value: job.progress <= 0 ? null : job.progress / 100,
                    minHeight: 6,
                    backgroundColor:
                        theme.colorScheme.surfaceContainerHighest,
                  ),
                ),
                const SizedBox(height: 6),
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        job.message.isEmpty
                            ? (chinese ? '等待引擎' : 'waiting')
                            : job.message,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.bodySmall,
                      ),
                    ),
                    Text(
                      '${job.progress}%',
                      style: theme.textTheme.bodySmall
                          ?.copyWith(fontWeight: FontWeight.w600),
                    ),
                  ],
                ),
              ],
              if (job.error != null && job.isFailed) ...[
                const SizedBox(height: 8),
                Text(
                  job.error!,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: theme.textTheme.bodySmall
                      ?.copyWith(color: theme.colorScheme.error),
                ),
              ],
              if (job.outputs.isNotEmpty) ...[
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  runSpacing: 6,
                  children: job.outputs
                      .map((o) => Chip(
                            visualDensity: VisualDensity.compact,
                            avatar: const Icon(Icons.insert_drive_file_outlined,
                                size: 14),
                            label: Text(
                              '${o.name} · ${o.prettySize}',
                              style: const TextStyle(fontSize: 11),
                            ),
                          ))
                      .toList(),
                ),
              ],
              if (job.isActive || job.canRetry) ...[
                const SizedBox(height: 8),
                Row(
                  children: [
                    if (job.isActive && onCancel != null)
                      TextButton.icon(
                        onPressed: onCancel,
                        icon: const Icon(Icons.stop_circle_outlined, size: 16),
                        label: Text(chinese ? '取消' : 'Cancel'),
                      ),
                    if (job.canRetry && onRetry != null)
                      TextButton.icon(
                        onPressed: onRetry,
                        icon: const Icon(Icons.refresh, size: 16),
                        label: Text(chinese ? '重试' : 'Retry'),
                      ),
                    const Spacer(),
                    if (onDelete != null)
                      IconButton(
                        tooltip: chinese ? '删除记录' : 'Delete record',
                        onPressed: onDelete,
                        icon: const Icon(Icons.delete_outline, size: 18),
                      ),
                  ],
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class EmptyState extends StatelessWidget {
  const EmptyState({
    super.key,
    required this.icon,
    required this.title,
    this.body,
    this.action,
  });

  final IconData icon;
  final String title;
  final String? body;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(32),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 44, color: theme.colorScheme.outline),
            const SizedBox(height: 14),
            Text(title, style: theme.textTheme.titleSmall),
            if (body != null) ...[
              const SizedBox(height: 6),
              Text(
                body!,
                textAlign: TextAlign.center,
                style: theme.textTheme.bodySmall
                    ?.copyWith(color: theme.colorScheme.onSurfaceVariant),
              ),
            ],
            if (action != null) ...[const SizedBox(height: 18), action!],
          ],
        ),
      ),
    );
  }
}

IconData iconForCategory(String category) => switch (category) {
      'video' => Icons.movie_outlined,
      'audio' => Icons.graphic_eq,
      'image' => Icons.image_outlined,
      'pdf' => Icons.picture_as_pdf_outlined,
      'document' => Icons.description_outlined,
      'ebook' => Icons.auto_stories_outlined,
      'archive' => Icons.folder_zip_outlined,
      'ocr' => Icons.document_scanner_outlined,
      _ => Icons.build_outlined,
    };

String categoryLabel(String category, bool chinese) => switch (category) {
      'video' => chinese ? '视频' : 'Video',
      'audio' => chinese ? '音频' : 'Audio',
      'image' => chinese ? '图片' : 'Image',
      'pdf' => 'PDF',
      'document' => chinese ? '文档' : 'Document',
      'ebook' => chinese ? '电子书' : 'Ebook',
      'archive' => chinese ? '压缩包' : 'Archive',
      'ocr' => 'OCR',
      _ => category,
    };

class CategoryChip extends StatelessWidget {
  const CategoryChip({
    super.key,
    required this.category,
    required this.selected,
    required this.onTap,
  });

  final String category;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    return ChoiceChip(
      selected: selected,
      onSelected: (_) => onTap(),
      avatar: Icon(iconForCategory(category), size: 16),
      label: Text(category == 'all'
          ? (chinese ? '全部' : 'All')
          : categoryLabel(category, chinese)),
    );
  }
}

/// 引擎 id 是稳定的机器标识；这里只做展示名映射，避免把 `imagemagick` 直接甩给用户。
String engineLabel(String id) => const {
      'ffmpeg': 'FFmpeg',
      'imagemagick': 'ImageMagick',
      'pdf': 'PDF',
      'document': 'LibreOffice',
      'archive': 'Archive',
      'tesseract': 'Tesseract',
    }[id] ??
    id;

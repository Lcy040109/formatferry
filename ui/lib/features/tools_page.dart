import 'package:flutter/material.dart';

import '../data/models.dart';
import '../i18n/strings.dart';
import '../state/app_state.dart';
import '../widgets/common.dart';
import 'convert_page.dart';

/// 全部工具：按类别分组 + 搜索；不可用项也展示，并写清楚真实原因。
class ToolsPage extends StatefulWidget {
  const ToolsPage({super.key, required this.state});

  final AppState state;

  @override
  State<ToolsPage> createState() => _ToolsPageState();
}

class _ToolsPageState extends State<ToolsPage> {
  String _category = 'all';
  String _query = '';
  bool _showUnavailable = true;

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    final theme = Theme.of(context);
    final caps = widget.state.capabilities;
    return AnimatedBuilder(
      animation: widget.state,
      builder: (context, _) {
        if (caps == null) {
          return EmptyState(
            icon: Icons.grid_view_rounded,
            title: chinese ? '能力矩阵加载中' : 'Loading capabilities',
            body: widget.state.capabilityError,
            action: FilledButton(
              onPressed: widget.state.loadCapabilities,
              child: Text(chinese ? '重试' : 'Retry'),
            ),
          );
        }
        final categories = <String>{'all'};
        for (final c in caps.capabilities) {
          categories.add(c.operation.category);
        }
        final items = caps.capabilities.where((c) {
          if (!_showUnavailable && !c.available) return false;
          if (_category != 'all' && c.operation.category != _category) {
            return false;
          }
          if (_query.isNotEmpty) {
            final haystack = [
              c.operation.id,
              c.operation.titleZh,
              c.operation.titleEn,
              ...c.operation.inputExts,
              c.operation.outputExt,
            ].join(' ').toLowerCase();
            if (!haystack.contains(_query.toLowerCase())) return false;
          }
          return true;
        }).toList()
          ..sort((a, b) {
            if (a.available != b.available) return a.available ? -1 : 1;
            // 按分类的固定业务顺序排，而不是字母序：用户找“视频”就该先看到视频。
            const order = [
              'video', 'audio', 'image', 'pdf', 'document', 'ebook',
              'archive', 'ocr',
            ];
            final ai = order.indexOf(a.operation.category);
            final bi = order.indexOf(b.operation.category);
            if (ai != bi) return (ai < 0 ? 99 : ai).compareTo(bi < 0 ? 99 : bi);
            return a.operation.titleZh.compareTo(b.operation.titleZh);
          });

        return ListView(
          padding: const EdgeInsets.fromLTRB(24, 22, 24, 40),
          children: [
            SectionHeader(
              title: t.navTools,
              subtitle:
                  '${caps.counts.available}/${caps.counts.operations} ${t.operationsAvailable} · ${caps.counts.unavailable} ${t.unavailable}',
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  FilterChip(
                    label: Text(chinese ? '显示不可用' : 'Show unavailable'),
                    selected: _showUnavailable,
                    onSelected: (v) => setState(() => _showUnavailable = v),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 14),
            TextField(
              decoration: InputDecoration(
                hintText: t.searchTools,
                prefixIcon: const Icon(Icons.search, size: 18),
              ),
              onChanged: (v) => setState(() => _query = v),
            ),
            const SizedBox(height: 12),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: categories
                  .map((c) => CategoryChip(
                        category: c,
                        selected: _category == c,
                        onTap: () => setState(() => _category = c),
                      ))
                  .toList(),
            ),
            const SizedBox(height: 18),
            for (final cap in items)
              Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: _ToolRow(
                  capability: cap,
                  chinese: chinese,
                  onTap: cap.available
                      ? () => openConvertPage(
                            context,
                            widget.state,
                            const [],
                            operationId: cap.operation.id,
                          )
                      : null,
                ),
              ),
            if (items.isEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 30),
                child: Text(
                  chinese ? '没有匹配的工具' : 'No matching tools',
                  style: theme.textTheme.bodySmall,
                ),
              ),
          ],
        );
      },
    );
  }
}

class _ToolRow extends StatelessWidget {
  const _ToolRow({
    required this.capability,
    required this.chinese,
    this.onTap,
  });

  final Capability capability;
  final bool chinese;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final op = capability.operation;
    final available = capability.availability.isAvailable;
    return Card(
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(18),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
          child: Row(
            children: [
              Container(
                width: 40,
                height: 40,
                decoration: BoxDecoration(
                  color: (available
                          ? theme.colorScheme.primary
                          : theme.colorScheme.outline)
                      .withValues(alpha: 0.1),
                  borderRadius: BorderRadius.circular(11),
                ),
                child: Icon(
                  iconForCategory(op.category),
                  size: 20,
                  color: available
                      ? theme.colorScheme.primary
                      : theme.colorScheme.outline,
                ),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      op.title(chinese),
                      style: theme.textTheme.bodyMedium
                          ?.copyWith(fontWeight: FontWeight.w600),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      available
                          ? '${op.inputExts.take(6).join(', ')}'
                              '${op.inputExts.length > 6 ? ' …' : ''} → ${op.outputExt}'
                          : (chinese
                              ? capability.availability.detailZh()
                              : (capability.availability.noteEn ??
                                  capability.availability.reasonEn ??
                                  '')),
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: theme.colorScheme.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 8),
              if (available)
                Icon(Icons.arrow_forward_ios,
                    size: 12, color: theme.colorScheme.outline)
              else
                Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                  decoration: BoxDecoration(
                    color: theme.colorScheme.surfaceContainerHighest,
                    borderRadius: BorderRadius.circular(6),
                  ),
                  child: Text(
                    chinese
                        ? capability.availability.labelZh()
                        : capability.availability.labelEn(),
                    style: theme.textTheme.labelSmall
                        ?.copyWith(color: theme.colorScheme.outline),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

import 'dart:io';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import '../data/backend.dart';
import '../data/models.dart';
import '../i18n/strings.dart';
import '../state/app_state.dart';
import '../widgets/common.dart';

/// 转换页：先按文件真实扩展名筛出可用操作，再渲染引擎声明的参数，
/// 最后把请求交给后端。界面不维护第二套“支持格式”清单。
class ConvertPage extends StatefulWidget {
  const ConvertPage({
    super.key,
    required this.state,
    required this.files,
    this.initialOperationId,
  });

  final AppState state;
  final List<InputFile> files;
  final String? initialOperationId;

  @override
  State<ConvertPage> createState() => _ConvertPageState();
}

class _ConvertPageState extends State<ConvertPage> {
  late List<InputFile> _files;
  Capability? _selected;
  final Map<String, dynamic> _values = {};
  final Map<String, TextEditingController> _controllers = {};
  bool _submitting = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _files = List.of(widget.files);
    final candidates = _candidates();
    if (candidates.length == 1) {
      _select(candidates.first);
    } else if (widget.initialOperationId != null) {
      for (final c in candidates) {
        if (c.operation.id == widget.initialOperationId) _select(c);
      }
    }
  }

  @override
  void dispose() {
    for (final c in _controllers.values) {
      c.dispose();
    }
    super.dispose();
  }

  List<Capability> _candidates() {
    final caps = widget.state.capabilities;
    if (caps == null) return const [];
    final exts = _files.map((f) => f.extension).toSet();
    if (exts.isEmpty) return caps.available;
    return caps.capabilities
        .where((c) =>
            c.available &&
            exts.every((e) => c.operation.inputExts.contains(e)))
        .toList();
  }

  void _select(Capability cap) {
    setState(() {
      _selected = cap;
      _values.clear();
      for (final controller in _controllers.values) {
        controller.dispose();
      }
      _controllers.clear();
      for (final spec in cap.operation.params) {
        _values[spec.name] = spec.defaultValue;
        if (spec.kind == ParamKind.text ||
            spec.kind == ParamKind.integer ||
            spec.kind == ParamKind.number) {
          _controllers[spec.name] =
              TextEditingController(text: '${spec.defaultValue ?? ''}');
        }
      }
      _error = null;
    });
  }

  Future<void> _pickMore() async {
    final result = await FilePicker.platform.pickFiles(
      allowMultiple: true,
      withData: kIsWeb,
    );
    if (result == null) return;
    setState(() {
      for (final f in result.files) {
        _files.add(InputFile(
          name: f.name,
          path: kIsWeb ? null : f.path,
          bytes: f.bytes,
        ));
      }
      _selected = null;
    });
    final cap = _selected;
    if (cap == null) {
      final candidates = _candidates();
      if (candidates.length == 1) _select(candidates.first);
    }
  }

  Future<void> _submit() async {
    final cap = _selected;
    if (cap == null) {
      setState(() => _error = context.t.selectOperation);
      return;
    }
    final op = cap.operation;
    if (_files.length < op.inputMin) {
      setState(() => _error = context.t.noToolsForFile);
      return;
    }
    final max = op.inputMax > 0 ? op.inputMax : 99;
    final chosen = _files.take(max).toList();

    final params = <String, dynamic>{};
    for (final spec in op.params) {
      var value = _values[spec.name];
      final controller = _controllers[spec.name];
      if (controller != null) {
        final text = controller.text.trim();
        if (spec.kind == ParamKind.integer) {
          value = int.tryParse(text) ?? spec.defaultValue;
        } else if (spec.kind == ParamKind.number) {
          value = double.tryParse(text) ?? spec.defaultValue;
        } else {
          value = text;
        }
      }
      params[spec.name] = value;
    }

    setState(() {
      _submitting = true;
      _error = null;
    });
    try {
      await widget.state.submit(
        operationId: op.id,
        files: chosen,
        params: params,
      );
      if (!mounted) return;
      Navigator.of(context).pop(true);
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = e.toString();
        _submitting = false;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    final theme = Theme.of(context);
    final candidates = _candidates();
    final selected = _selected;

    return Scaffold(
      appBar: AppBar(
        title: Text(chinese ? '准备转换' : 'Convert'),
        actions: [
          TextButton.icon(
            onPressed: _pickMore,
            icon: const Icon(Icons.add, size: 18),
            label: Text(t.addFiles),
          ),
          const SizedBox(width: 8),
        ],
      ),
      body: ListView(
        padding: const EdgeInsets.fromLTRB(20, 12, 20, 32),
        children: [
          SectionHeader(
            title: t.inputs,
            subtitle: chinese
                ? '${_files.length} 个文件，格式自动识别'
                : '${_files.length} file(s), formats detected',
          ),
          const SizedBox(height: 10),
          Card(
            child: Column(
              children: [
                for (final file in _files)
                  ListTile(
                    dense: true,
                    leading: Icon(
                      iconForCategory(_guessCategory(file.extension)),
                      size: 20,
                    ),
                    title: Text(file.name,
                        maxLines: 1, overflow: TextOverflow.ellipsis),
                    subtitle: Text(
                      [
                        file.extension.toUpperCase(),
                        if (file.size > 0) humanBytes(file.size),
                      ].join(' · '),
                    ),
                    trailing: IconButton(
                      icon: const Icon(Icons.close, size: 18),
                      onPressed: () => setState(() {
                        _files.remove(file);
                        _selected = null;
                      }),
                    ),
                  ),
              ],
            ),
          ),
          if (candidates.isEmpty) ...[
            const SizedBox(height: 20),
            Card(
              color: theme.colorScheme.errorContainer.withValues(alpha: 0.4),
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Text(
                  t.noToolsForFile,
                  style: TextStyle(color: theme.colorScheme.onErrorContainer),
                ),
              ),
            ),
          ] else ...[
            const SizedBox(height: 22),
            SectionHeader(title: t.selectOperation),
            const SizedBox(height: 10),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: candidates
                  .map((c) => ChoiceChip(
                        selected: selected?.operation.id == c.operation.id,
                        onSelected: (_) => _select(c),
                        avatar: Icon(iconForCategory(c.operation.category),
                            size: 16),
                        label: Text(
                          '${c.operation.title(chinese)}  ·  ${c.operation.outputExt.toUpperCase()}',
                        ),
                      ))
                  .toList(),
            ),
            if (selected != null) ...[
              const SizedBox(height: 22),
              SectionHeader(title: t.params),
              const SizedBox(height: 10),
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      for (final spec in selected.operation.params)
                        Padding(
                          padding: const EdgeInsets.only(bottom: 14),
                          child: _paramField(spec, chinese),
                        ),
                      Row(
                        children: [
                          Expanded(
                            child: Text(
                              chinese
                                  ? '输出：${selected.operation.outputExt.toUpperCase()}'
                                  : 'Output: ${selected.operation.outputExt.toUpperCase()}',
                              style: theme.textTheme.bodySmall,
                            ),
                          ),
                          Text(
                            '${selected.engineFor()} · ${selected.operation.engine}',
                            style: theme.textTheme.bodySmall?.copyWith(
                              color: theme.colorScheme.onSurfaceVariant,
                            ),
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
              ),
              if (selected.operation.qualityNote(chinese) != null) ...[
                const SizedBox(height: 14),
                Card(
                  color: theme.colorScheme.tertiaryContainer
                      .withValues(alpha: 0.25),
                  child: Padding(
                    padding: const EdgeInsets.all(14),
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Icon(Icons.info_outline,
                            size: 18, color: theme.colorScheme.tertiary),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(t.qualityNote,
                                  style: theme.textTheme.labelMedium),
                              const SizedBox(height: 4),
                              Text(
                                selected.operation.qualityNote(chinese)!,
                                style: theme.textTheme.bodySmall,
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ],
          ],
          if (_error != null) ...[
            const SizedBox(height: 16),
            Text(_error!, style: TextStyle(color: theme.colorScheme.error)),
          ],
          const SizedBox(height: 24),
          FilledButton.icon(
            onPressed: _submitting || selected == null ? null : _submit,
            icon: _submitting
                ? const SizedBox(
                    width: 16,
                    height: 16,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : const Icon(Icons.play_arrow_rounded),
            label: Text(_submitting ? '…' : t.submit),
          ),
          const SizedBox(height: 10),
          Text(
            chinese
                ? '任务会真实执行；进度与错误来自引擎，不会出现“假进度”。'
                : 'Jobs run for real. Progress and errors come from the engine.',
            textAlign: TextAlign.center,
            style: theme.textTheme.bodySmall
                ?.copyWith(color: theme.colorScheme.onSurfaceVariant),
          ),
        ],
      ),
    );
  }

  Widget _paramField(ParamSpec spec, bool chinese) {
    final label = spec.label(chinese);
    switch (spec.kind) {
      case ParamKind.enumeration:
        final current = _values[spec.name];
        final value = spec.choices.contains(current)
            ? current
            : (spec.choices.isNotEmpty ? spec.choices.first : null);
        return DropdownButtonFormField<String>(
          initialValue: value,
          decoration: InputDecoration(labelText: label),
          items: spec.choices
              .map((c) => DropdownMenuItem(value: c, child: Text(c)))
              .toList(),
          onChanged: (v) => setState(() => _values[spec.name] = v),
        );
      case ParamKind.boolean:
        return SwitchListTile.adaptive(
          contentPadding: EdgeInsets.zero,
          title: Text(label),
          value: _values[spec.name] == true,
          onChanged: (v) => setState(() => _values[spec.name] = v),
        );
      case ParamKind.integer:
      case ParamKind.number:
      case ParamKind.text:
        final controller = _controllers[spec.name];
        return TextField(
          controller: controller,
          keyboardType: spec.kind == ParamKind.text
              ? TextInputType.text
              : TextInputType.numberWithOptions(
                  decimal: spec.kind == ParamKind.number, signed: true),
          decoration: InputDecoration(
            labelText: label,
            helperText: _rangeHint(spec),
          ),
        );
    }
  }

  String? _rangeHint(ParamSpec spec) {
    if (spec.min == null && spec.max == null) return null;
    return '${spec.min ?? '−∞'} … ${spec.max ?? '∞'}';
  }

  String _guessCategory(String ext) {
    const map = {
      'mp4': 'video',
      'mkv': 'video',
      'avi': 'video',
      'mov': 'video',
      'webm': 'video',
      'mp3': 'audio',
      'wav': 'audio',
      'flac': 'audio',
      'aac': 'audio',
      'm4a': 'audio',
      'ogg': 'audio',
      'opus': 'audio',
      'png': 'image',
      'jpg': 'image',
      'jpeg': 'image',
      'webp': 'image',
      'gif': 'image',
      'tiff': 'image',
      'svg': 'image',
      'heic': 'image',
      'pdf': 'pdf',
      'docx': 'document',
      'doc': 'document',
      'pptx': 'document',
      'xlsx': 'document',
      'md': 'document',
      'html': 'document',
      'rtf': 'document',
      'odt': 'document',
      'epub': 'ebook',
      'fb2': 'ebook',
      'zip': 'archive',
      '7z': 'archive',
      'tar': 'archive',
      'gz': 'archive',
      'rar': 'archive',
    };
    return map[ext] ?? 'document';
  }
}

extension on Capability {
  String engineFor() => operation.engine;
}

/// 通过拖拽/选择进入转换页的统一入口。
Future<bool?> openConvertPage(
  BuildContext context,
  AppState state,
  List<InputFile> files, {
  String? operationId,
}) {
  return Navigator.of(context).push<bool>(
    MaterialPageRoute(
      builder: (_) => ConvertPage(
        state: state,
        files: files,
        initialOperationId: operationId,
      ),
    ),
  );
}

/// 从系统文件选择器导入（桌面/移动），Web 用内存字节。
Future<List<InputFile>> pickInputFiles() async {
  final result = await FilePicker.platform.pickFiles(
    allowMultiple: true,
    withData: kIsWeb,
  );
  if (result == null) return const [];
  return result.files
      .map((f) => InputFile(
            name: f.name,
            path: kIsWeb ? null : f.path,
            bytes: f.bytes,
          ))
      .toList();
}

bool get isDesktop {
  if (kIsWeb) return false;
  return Platform.isLinux || Platform.isMacOS || Platform.isWindows;
}

import 'dart:convert';

/// 与 Rust 核心层 `registry.matrix()` 一一对应的数据模型。
/// 界面只显示这里解析出来的真实能力，不硬编码任何“支持格式”清单。

class CapabilityMatrix {
  CapabilityMatrix({
    required this.app,
    required this.version,
    required this.platform,
    required this.arch,
    required this.engines,
    required this.capabilities,
    required this.counts,
  });

  final String app;
  final String version;
  final String platform;
  final String arch;
  final List<EngineInfo> engines;
  final List<Capability> capabilities;
  final Counts counts;

  factory CapabilityMatrix.fromJson(Map<String, dynamic> json) {
    return CapabilityMatrix(
      app: json['app'] as String? ?? 'FormatFerry',
      version: json['version'] as String? ?? '0.0.0',
      platform: json['platform'] as String? ?? '',
      arch: json['arch'] as String? ?? '',
      engines: (json['engines'] as List? ?? [])
          .map((e) => EngineInfo.fromJson(e as Map<String, dynamic>))
          .toList(),
      capabilities: (json['capabilities'] as List? ?? [])
          .map((e) => Capability.fromJson(e as Map<String, dynamic>))
          .toList(),
      counts: Counts.fromJson(
        (json['counts'] as Map?)?.cast<String, dynamic>() ?? const {},
      ),
    );
  }

  /// 某个扩展名的文件能用哪些操作（只含当前真的可用的）。
  List<Capability> forFile(String fileName) {
    final ext = extensionOf(fileName);
    return capabilities
        .where((c) =>
            c.available && c.operation.inputExts.contains(ext))
        .toList();
  }

  List<Capability> get available =>
      capabilities.where((c) => c.available).toList();

  Capability? byId(String id) {
    for (final c in capabilities) {
      if (c.operation.id == id) return c;
    }
    return null;
  }

  static String extensionOf(String name) {
    final dot = name.lastIndexOf('.');
    if (dot < 0 || dot == name.length - 1) return '';
    return name.substring(dot + 1).toLowerCase();
  }
}

class Counts {
  Counts({required this.operations, required this.available, required this.unavailable});
  final int operations;
  final int available;
  final int unavailable;

  factory Counts.fromJson(Map<String, dynamic> json) => Counts(
        operations: (json['operations'] as num?)?.toInt() ?? 0,
        available: (json['available'] as num?)?.toInt() ?? 0,
        unavailable: (json['unavailable'] as num?)?.toInt() ?? 0,
      );
}

class EngineInfo {
  EngineInfo({
    required this.id,
    required this.available,
    this.version,
    this.reasonZh,
    this.reasonEn,
    this.resumable = false,
  });

  final String id;
  final bool available;
  final String? version;
  final String? reasonZh;
  final String? reasonEn;
  final bool resumable;

  factory EngineInfo.fromJson(Map<String, dynamic> json) => EngineInfo(
        id: json['id'] as String? ?? '?',
        available: json['available'] as bool? ?? false,
        version: json['version'] as String?,
        reasonZh: json['reason_zh'] as String?,
        reasonEn: json['reason_en'] as String?,
        resumable: json['resumable'] as bool? ?? false,
      );
}

enum AvailabilityStatus { available, toolMissing, planned, platformUnsupported, unknown }

class Availability {
  Availability({
    required this.status,
    this.tool,
    this.reasonZh,
    this.reasonEn,
    this.noteZh,
    this.noteEn,
  });

  final AvailabilityStatus status;
  final String? tool;
  final String? reasonZh;
  final String? reasonEn;
  final String? noteZh;
  final String? noteEn;

  bool get isAvailable => status == AvailabilityStatus.available;

  String labelZh() => switch (status) {
        AvailabilityStatus.toolMissing => '缺少外部工具${tool != null ? "（$tool）" : ""}',
        AvailabilityStatus.planned => '开发中',
        AvailabilityStatus.platformUnsupported => '当前平台不支持',
        _ => '可用',
      };

  String labelEn() => switch (status) {
        AvailabilityStatus.toolMissing => 'Missing tool${tool != null ? " ($tool)" : ""}',
        AvailabilityStatus.planned => 'Planned',
        AvailabilityStatus.platformUnsupported => 'Unsupported here',
        _ => 'Available',
      };

  String detailZh() => noteZh ?? reasonZh ?? '';

  factory Availability.fromJson(Map<String, dynamic> json) {
    final raw = json['status'] as String? ?? 'unknown';
    final status = switch (raw) {
      'available' => AvailabilityStatus.available,
      'tool_missing' => AvailabilityStatus.toolMissing,
      'planned' => AvailabilityStatus.planned,
      'platform_unsupported' => AvailabilityStatus.platformUnsupported,
      _ => AvailabilityStatus.unknown,
    };
    return Availability(
      status: status,
      tool: json['tool'] as String?,
      reasonZh: json['reason_zh'] as String?,
      reasonEn: json['reason_en'] as String?,
      noteZh: json['note_zh'] as String?,
      noteEn: json['note_en'] as String?,
    );
  }
}

class Capability {
  Capability({required this.operation, required this.availability});
  final Operation operation;
  final Availability availability;

  bool get available => availability.isAvailable;

  factory Capability.fromJson(Map<String, dynamic> json) => Capability(
        operation: Operation.fromJson(
            (json['operation'] as Map).cast<String, dynamic>()),
        availability: Availability.fromJson(
            (json['availability'] as Map?)?.cast<String, dynamic>() ?? const {}),
      );
}

class Operation {
  Operation({
    required this.id,
    required this.engine,
    required this.category,
    required this.titleZh,
    required this.titleEn,
    required this.inputMin,
    required this.inputMax,
    required this.inputExts,
    required this.outputExt,
    required this.params,
    this.qualityNoteZh,
    this.qualityNoteEn,
  });

  final String id;
  final String engine;
  final String category;
  final String titleZh;
  final String titleEn;
  final int inputMin;
  final int inputMax;
  final List<String> inputExts;
  final String outputExt;
  final List<ParamSpec> params;
  final String? qualityNoteZh;
  final String? qualityNoteEn;

  String title(bool chinese) => chinese ? titleZh : titleEn;
  String? qualityNote(bool chinese) => chinese ? qualityNoteZh : qualityNoteEn;

  factory Operation.fromJson(Map<String, dynamic> json) => Operation(
        id: json['id'] as String,
        engine: json['engine'] as String? ?? '',
        category: json['category'] as String? ?? 'document',
        titleZh: json['title_zh'] as String? ?? json['id'] as String,
        titleEn: json['title_en'] as String? ?? json['id'] as String,
        inputMin: (json['input_min'] as num?)?.toInt() ?? 1,
        inputMax: (json['input_max'] as num?)?.toInt() ?? 1,
        inputExts: (json['input_exts'] as List? ?? [])
            .map((e) => e.toString())
            .toList(),
        outputExt: json['output_ext'] as String? ?? '',
        params: (json['param_specs'] as List? ?? [])
            .map((e) => ParamSpec.fromJson((e as Map).cast<String, dynamic>()))
            .toList(),
        qualityNoteZh: json['quality_note_zh'] as String?,
        qualityNoteEn: json['quality_note_en'] as String?,
      );
}

class ParamSpec {
  ParamSpec({
    required this.name,
    required this.labelZh,
    required this.labelEn,
    required this.kind,
    required this.defaultValue,
    this.choices = const [],
    this.min,
    this.max,
    this.helpZh,
    this.helpEn,
  });

  final String name;
  final String labelZh;
  final String labelEn;
  final ParamKind kind;
  final dynamic defaultValue;
  final List<String> choices;
  final num? min;
  final num? max;
  final String? helpZh;
  final String? helpEn;

  String label(bool chinese) => chinese ? labelZh : labelEn;

  factory ParamSpec.fromJson(Map<String, dynamic> json) {
    final kindJson = (json['kind'] as Map?)?.cast<String, dynamic>() ?? const {};
    final kindName = kindJson['kind'] as String? ?? 'text';
    final kind = switch (kindName) {
      'bool' => ParamKind.boolean,
      'int' => ParamKind.integer,
      'float' => ParamKind.number,
      'enum' => ParamKind.enumeration,
      _ => ParamKind.text,
    };
    return ParamSpec(
      name: json['name'] as String,
      labelZh: json['label_zh'] as String? ?? json['name'] as String,
      labelEn: json['label_en'] as String? ?? json['name'] as String,
      kind: kind,
      defaultValue: json['default'],
      choices: (kindJson['choices'] as List? ?? [])
          .map((e) => e.toString())
          .toList(),
      min: kindJson['min'] as num?,
      max: kindJson['max'] as num?,
      helpZh: json['help_zh'] as String?,
      helpEn: json['help_en'] as String?,
    );
  }
}

enum ParamKind { text, integer, number, boolean, enumeration }

/// 引擎返回的日志行，带时间戳以便界面对齐真实执行过程。
class JobLog {
  JobLog(this.line, {DateTime? at}) : at = at ?? DateTime.now();
  final String line;
  final DateTime at;
}

class JobOutput {
  JobOutput({
    required this.name,
    required this.size,
    this.url,
    this.path,
    this.index = 0,
  });
  final String name;
  final int size;
  final String? url;
  final String? path;
  final int index;

  String get prettySize => size > 0 ? humanBytes(size) : '';
}

class JobView {
  JobView({
    required this.id,
    required this.op,
    required this.engine,
    required this.state,
    required this.progress,
    required this.message,
    required this.createdAt,
    required this.updatedAt,
    required this.inputs,
    required this.outputs,
    required this.logs,
    this.startedAt,
    this.finishedAt,
    this.error,
    this.attempts = 0,
    this.priority = 0,
  });

  final String id;
  final String op;
  final String engine;
  final String state;
  final int progress;
  final String message;
  final DateTime createdAt;
  final DateTime updatedAt;
  final List<String> inputs;
  final List<JobOutput> outputs;
  final List<String> logs;
  final DateTime? startedAt;
  final DateTime? finishedAt;
  final String? error;
  final int attempts;
  final int priority;

  bool get isActive => state == 'queued' || state == 'running';
  bool get isFailed => state == 'failed';
  bool get isDone => state == 'succeeded';
  bool get canRetry => isFailed || state == 'cancelled';

  factory JobView.fromJson(Map<String, dynamic> json) {
    return JobView(
      id: json['id'] as String? ?? '',
      op: json['op'] as String? ?? '',
      engine: json['engine'] as String? ?? '',
      state: json['state'] as String? ?? 'queued',
      progress: (json['progress'] as num?)?.toInt() ?? 0,
      message: json['message'] as String? ?? '',
      createdAt: parseTime(json['created_at']),
      updatedAt: parseTime(json['updated_at']),
      inputs: (json['inputs'] as List? ?? []).map((e) => e.toString()).toList(),
      outputs: parseOutputs(json['outputs']),
      logs: (json['logs'] as List? ?? []).map((e) => e.toString()).toList(),
      startedAt: json['started_at'] == null ? null : parseTime(json['started_at']),
      finishedAt:
          json['finished_at'] == null ? null : parseTime(json['finished_at']),
      error: json['error'] as String?,
      attempts: (json['attempts'] as num?)?.toInt() ?? 0,
      priority: (json['priority'] as num?)?.toInt() ?? 0,
    );
  }

  /// 服务端返回对象（含 url/size），本地 FFI 返回裸路径字符串；两种都要能解析。
  static List<JobOutput> parseOutputs(dynamic raw) {
    if (raw is! List) return const [];
    final list = <JobOutput>[];
    for (var i = 0; i < raw.length; i++) {
      final item = raw[i];
      if (item is Map) {
        list.add(JobOutput(
          name: item['name']?.toString() ?? '',
          size: (item['size'] as num?)?.toInt() ?? 0,
          url: item['url']?.toString(),
          path: item['path']?.toString(),
          index: (item['index'] as num?)?.toInt() ?? i,
        ));
      } else if (item is String && item.isNotEmpty) {
        final parts = item.split(RegExp(r'[\\/]'));
        list.add(JobOutput(
          name: parts.isEmpty ? item : parts.last,
          size: 0,
          path: item,
          index: i,
        ));
      }
    }
    return list;
  }

  static DateTime parseTime(dynamic value) {
    if (value == null) return DateTime.now();
    return DateTime.tryParse(value.toString())?.toLocal() ?? DateTime.now();
  }

  String get stateLabelZh => switch (state) {
        'queued' => '排队中',
        'running' => '进行中',
        'succeeded' => '完成',
        'failed' => '失败',
        'cancelled' => '已取消',
        _ => state,
      };

  String get stateLabelEn => switch (state) {
        'queued' => 'Queued',
        'running' => 'Running',
        'succeeded' => 'Done',
        'failed' => 'Failed',
        'cancelled' => 'Cancelled',
        _ => state,
      };
}

String humanBytes(int bytes) {
  if (bytes < 1024) return '$bytes B';
  const units = ['KB', 'MB', 'GB', 'TB'];
  var value = bytes / 1024;
  var i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return '${value.toStringAsFixed(value >= 10 ? 1 : 2)} ${units[i]}';
}

String jsonPretty(Object? data) =>
    const JsonEncoder.withIndent('  ').convert(data);

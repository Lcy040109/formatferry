import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:http/http.dart' as http;

import 'local_engine.dart';
import 'models.dart';

/// 一个待转换的输入文件。桌面/移动端保留真实路径（引擎直接读盘，零拷贝），
/// Web 端只有内存字节，走 HTTP 上传。
class InputFile {
  InputFile({required this.name, this.path, this.bytes})
      : size = bytes?.length ?? 0;

  final String name;
  final String? path;
  final Uint8List? bytes;
  final int size;

  String get extension => CapabilityMatrix.extensionOf(name);

  Future<int> resolveSize() async {
    if (bytes != null) return bytes!.length;
    if (path == null) return 0;
    try {
      return await File(path!).length();
    } catch (_) {
      return 0;
    }
  }

  String get prettySize => humanBytes(size);
}

class JobRequest {
  JobRequest({
    required this.operationId,
    required this.files,
    required this.params,
    this.priority = 0,
    this.jobId,
  });

  final String operationId;
  final List<InputFile> files;
  final Map<String, dynamic> params;
  final int priority;
  final String? jobId;
}

abstract class ConversionBackend {
  /// `local` / `lan` / `selfhost`
  String get kind;
  String get label;

  Future<CapabilityMatrix> capabilities();
  Future<JobView> submit(JobRequest request);
  Future<List<JobView>> history({int limit = 50});
  Future<void> cancel(String id);
  Future<void> retry(String id);
  Future<void> delete(String id);
  Future<void> clearHistory();

  /// 订阅一个任务从创建到结束的完整过程（真实进度、真实错误）。
  Stream<JobView> watch(JobView initial, JobRequest request);

  /// HTTP 后端的产物下载地址；本地后端返回 null（产物已在磁盘上）。
  Uri? downloadUri(JobView job, int index) => null;

  Future<bool> ping();

  String get targetDescription;
}

/// 本地 FFI 后端：不经网络，不走服务端，直接驱动 Rust 引擎。
class LocalBackend implements ConversionBackend {
  LocalBackend();

  @override
  String get kind => 'local';
  @override
  String get label => 'Local';
  @override
  String get targetDescription => 'this device (Rust engine, no network)';

  @override
  Future<CapabilityMatrix> capabilities() async {
    final raw = await LocalEngine.capabilitiesJson();
    final decoded = jsonDecode(raw);
    if (decoded is! Map || decoded['error'] != null) {
      throw StateError(decoded is Map
          ? (decoded['error']?.toString() ?? 'local engine error')
          : 'local engine returned invalid data');
    }
    return CapabilityMatrix.fromJson(decoded.cast<String, dynamic>());
  }

  @override
  Future<JobView> submit(JobRequest request) async {
    if (!LocalEngine.available) {
      throw StateError('local engine unavailable: ${LocalEngine.loadError}');
    }
    final id = request.jobId ??
        DateTime.now().microsecondsSinceEpoch.toRadixString(16);
    return JobView(
      id: id,
      op: request.operationId,
      engine: 'local',
      state: 'queued',
      progress: 0,
      message: 'queued',
      createdAt: DateTime.now(),
      updatedAt: DateTime.now(),
      inputs: request.files.map((f) => f.name).toList(),
      outputs: const [],
      logs: const [],
    );
  }

  @override
  Stream<JobView> watch(JobView initial, JobRequest request) async* {
    var current = initial;
    final outputDir = request.params['__output_dir'] as String? ?? '';
    final cleanParams = Map<String, dynamic>.from(request.params)
      ..remove('__output_dir');

    final stream = LocalEngine.run({
      'op': request.operationId,
      'inputs': request.files.map((f) => f.path).whereType<String>().toList(),
      'output_dir': outputDir,
      'params': cleanParams,
      'priority': request.priority,
      'job_id': initial.id,
    });

    await for (final event in stream) {
      if (event['type'] == 'progress') {
        current = _copy(
          current,
          state: 'running',
          progress: (event['progress'] as num?)?.toInt() ?? current.progress,
          message: event['message']?.toString() ?? current.message,
        );
        yield current;
        continue;
      }
      if (event['type'] == 'done') {
        if (event['ok'] != true) {
          current = _copy(
            current,
            state: 'failed',
            message: 'engine error',
            error: event['error']?.toString() ?? 'unknown error',
            finishedAt: DateTime.now(),
          );
          yield current;
          return;
        }
        final result = (event['result'] as Map).cast<String, dynamic>();
        final job = (result['job'] as Map?)?.cast<String, dynamic>();
        if (job != null) {
          current = JobView.fromJson(job);
        } else {
          current = _copy(
            current,
            state: result['ok'] == true ? 'succeeded' : 'failed',
            progress: result['ok'] == true ? 100 : current.progress,
            finishedAt: DateTime.now(),
          );
        }
        yield current;
        return;
      }
    }
  }

  JobView _copy(
    JobView job, {
    String? state,
    int? progress,
    String? message,
    String? error,
    DateTime? finishedAt,
  }) {
    return JobView(
      id: job.id,
      op: job.op,
      engine: job.engine,
      state: state ?? job.state,
      progress: progress ?? job.progress,
      message: message ?? job.message,
      createdAt: job.createdAt,
      updatedAt: DateTime.now(),
      inputs: job.inputs,
      outputs: job.outputs,
      logs: job.logs,
      startedAt: job.startedAt ?? DateTime.now(),
      finishedAt: finishedAt ?? job.finishedAt,
      error: error ?? job.error,
      attempts: job.attempts + (state == 'running' && job.attempts == 0 ? 1 : 0),
      priority: job.priority,
    );
  }

  @override
  Future<List<JobView>> history({int limit = 50}) async {
    final res = await LocalEngine.historyJson(limit);
    if (res['ok'] != true) return const [];
    return (res['jobs'] as List? ?? [])
        .map((e) => JobView.fromJson((e as Map).cast<String, dynamic>()))
        .toList();
  }

  @override
  Future<void> cancel(String id) => LocalEngine.cancel(id);

  @override
  Future<void> retry(String id) async {
    // 重试由 UI 重新提交同一请求完成，避免核心层为本地模式再存一份请求体。
  }

  @override
  Future<void> delete(String id) => LocalEngine.deleteJob(id);

  @override
  Future<void> clearHistory() async {
    await LocalEngine.clearHistory(0);
  }

  @override
  Uri? downloadUri(JobView job, int index) => null;

  @override
  Future<bool> ping() async => LocalEngine.available;
}

/// HTTP 后端：局域网 / Docker 自托管。接口与 server crate 完全一致。
class HttpBackend implements ConversionBackend {
  HttpBackend({required this.baseUrl, this.token, this.kindOverride});

  final String baseUrl;
  final String? token;
  final String? kindOverride;

  @override
  String get kind => kindOverride ?? 'lan';

  @override
  String get label => kind == 'selfhost' ? 'Self-hosted' : 'LAN';

  @override
  String get targetDescription =>
      baseUrl.trim().isEmpty ? 'same origin (this site)' : baseUrl;

  /// 地址留空时回到当前站点同源：网页从哪个站点打开，就请求那个站点的后端。
  String get _resolvedBase {
    final raw = baseUrl.trim();
    if (raw.isNotEmpty) return raw;
    final origin = Uri.base.origin;
    if (origin.isNotEmpty) return origin;
    return 'http://127.0.0.1:8787';
  }

  Map<String, String> get _headers => {
        if (token != null && token!.isNotEmpty)
          'Authorization': 'Bearer $token',
      };

  Uri _u(String path, [Map<String, String>? query]) =>
      Uri.parse(_resolvedBase).replace(
        path: path,
        queryParameters: query,
      );

  @override
  Future<CapabilityMatrix> capabilities() async {
    final res = await http
        .get(_u('/api/capabilities'), headers: _headers)
        .timeout(const Duration(seconds: 15));
    if (res.statusCode != 200) {
      throw StateError('server returned ${res.statusCode}: ${res.body}');
    }
    return CapabilityMatrix.fromJson(
        jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  @override
  Future<JobView> submit(JobRequest request) async {
    final req = http.MultipartRequest('POST', _u('/api/jobs'));
    req.headers.addAll(_headers);
    req.fields['spec'] = jsonEncode({
      'op': request.operationId,
      'params': {
        for (final e in request.params.entries)
          if (!e.key.startsWith('__')) e.key: e.value
      },
      'priority': request.priority,
    });
    for (final file in request.files) {
      if (file.bytes != null) {
        req.files.add(http.MultipartFile.fromBytes('file', file.bytes!,
            filename: file.name));
      } else if (file.path != null) {
        req.files.add(await http.MultipartFile.fromPath('file', file.path!,
            filename: file.name));
      }
    }
    final streamed = await req.send().timeout(const Duration(minutes: 10));
    final body = await streamed.stream.bytesToString();
    if (streamed.statusCode >= 400) {
      throw StateError(_extractError(body, streamed.statusCode));
    }
    return JobView.fromJson(jsonDecode(body) as Map<String, dynamic>);
  }

  String _extractError(String body, int code) {
    try {
      final map = jsonDecode(body) as Map<String, dynamic>;
      return map['error']?.toString() ?? 'HTTP $code';
    } catch (_) {
      return 'HTTP $code: ${body.substring(0, body.length.clamp(0, 200))}';
    }
  }

  @override
  Future<List<JobView>> history({int limit = 50}) async {
    final res = await http
        .get(_u('/api/jobs', {'limit': '$limit'}), headers: _headers)
        .timeout(const Duration(seconds: 15));
    if (res.statusCode != 200) return const [];
    final map = jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>;
    return (map['jobs'] as List? ?? [])
        .map((e) => JobView.fromJson((e as Map).cast<String, dynamic>()))
        .toList();
  }

  @override
  Stream<JobView> watch(JobView initial, JobRequest request) async* {
    var current = initial;
    yield current;
    final deadline = DateTime.now().add(const Duration(hours: 12));
    while (current.isActive && DateTime.now().isBefore(deadline)) {
      await Future<void>.delayed(const Duration(milliseconds: 700));
      final res = await http
          .get(_u('/api/jobs/${current.id}'), headers: _headers)
          .timeout(const Duration(seconds: 20));
      if (res.statusCode == 200) {
        current = JobView.fromJson(
            jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
        yield current;
      } else if (res.statusCode == 404) {
        yield current.copyWithFailure('job disappeared from the server');
        return;
      }
    }
  }

  @override
  Future<void> cancel(String id) async {
    await http
        .post(_u('/api/jobs/$id/cancel'), headers: _headers)
        .timeout(const Duration(seconds: 15));
  }

  @override
  Future<void> retry(String id) async {
    await http
        .post(_u('/api/jobs/$id/retry'), headers: _headers)
        .timeout(const Duration(seconds: 15));
  }

  @override
  Future<void> delete(String id) async {
    await http
        .delete(_u('/api/jobs/$id'), headers: _headers)
        .timeout(const Duration(seconds: 15));
  }

  @override
  Future<void> clearHistory() async {
    final jobs = await history(limit: 500);
    for (final job in jobs.where((j) => !j.isActive)) {
      await delete(job.id);
    }
  }

  @override
  Uri? downloadUri(JobView job, int index) {
    if (token != null && token!.isNotEmpty) {
      // 浏览器无法给下载链接加自定义 header，用查询参数形式由服务端识别。
      return _u('/api/jobs/${job.id}/files/$index', {'token': token!});
    }
    return _u('/api/jobs/${job.id}/files/$index');
  }

  @override
  Future<bool> ping() async {
    try {
      final res = await http
          .get(_u('/api/health'), headers: _headers)
          .timeout(const Duration(seconds: 8));
      return res.statusCode == 200;
    } catch (_) {
      return false;
    }
  }
}

/// 浏览器内 WASM 子集后端：子集操作计划走本地 WASM，其余操作回退到内部 HttpBackend。
///
/// 状态如实说明：
/// - Rust 侧 `formatferry-wasm`（`crates/wasm`）已在主机单元测试通过，并可编译到
///   `wasm32-unknown-unknown`（CI 有编译门禁）；
/// - 当前 Dart 加载 `.wasm` 的浏览器胶水尚未在真实浏览器内接通与验证，因此
///   [wasmAvailable] 恒为 `false`，所有请求暂时都回退到内部后端。
///   胶水接通后，把 [wasmAvailable] 改为真实探测结果，并在 [submit]/[watch] 里对
///   [browserSupportedOps] 内的操作走 WASM 执行即可，无需改动界面与回退链路。
class WasmBackend implements ConversionBackend {
  WasmBackend({required this.fallback});

  final HttpBackend fallback;

  /// 与 Rust `formatferry_wasm::supported_ops()` 一一对应的浏览器内可完成操作。
  static const Set<String> browserSupportedOps = {
    'archive.compress',
    'archive.extract',
    'pdf.merge',
    'pdf.split',
    'pdf.extract_pages',
    'pdf.reorder',
    'pdf.rotate',
    'pdf.watermark',
    'pdf.decrypt',
    'pdf.encrypt',
  };

  /// 浏览器内 WASM 运行时是否已可用。
  ///
  /// TODO(wasm-glue): 接通 `.wasm` 加载、内存字节进出与结果回传后，改为真实探测结果。
  bool get wasmAvailable => false;

  /// 该操作能否在浏览器内离线由 WASM 完成。
  bool canRunOffline(String op) =>
      wasmAvailable && browserSupportedOps.contains(op);

  @override
  String get kind => fallback.kind;

  @override
  String get label => fallback.label;

  @override
  String get targetDescription => fallback.targetDescription;

  @override
  Future<CapabilityMatrix> capabilities() => fallback.capabilities();

  @override
  Future<JobView> submit(JobRequest request) => fallback.submit(request);

  @override
  Future<List<JobView>> history({int limit = 50}) =>
      fallback.history(limit: limit);

  @override
  Future<void> cancel(String id) => fallback.cancel(id);

  @override
  Future<void> retry(String id) => fallback.retry(id);

  @override
  Future<void> delete(String id) => fallback.delete(id);

  @override
  Future<void> clearHistory() => fallback.clearHistory();

  @override
  Stream<JobView> watch(JobView initial, JobRequest request) =>
      fallback.watch(initial, request);

  @override
  Uri? downloadUri(JobView job, int index) => fallback.downloadUri(job, index);

  @override
  Future<bool> ping() => fallback.ping();
}

extension JobViewCopy on JobView {
  JobView copyWithCancelled() => JobView(
        id: id,
        op: op,
        engine: engine,
        state: 'cancelled',
        progress: progress,
        message: 'cancelled',
        createdAt: createdAt,
        updatedAt: DateTime.now(),
        inputs: inputs,
        outputs: outputs,
        logs: logs,
        error: error,
        finishedAt: DateTime.now(),
        attempts: attempts,
        priority: priority,
      );

  JobView copyWithFailure(String message) => JobView(
        id: id,
        op: op,
        engine: engine,
        state: 'failed',
        progress: progress,
        message: message,
        createdAt: createdAt,
        updatedAt: DateTime.now(),
        inputs: inputs,
        outputs: outputs,
        logs: logs,
        error: message,
        finishedAt: DateTime.now(),
        attempts: attempts,
        priority: priority,
      );
}

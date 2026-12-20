import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:path_provider/path_provider.dart';

import '../data/backend.dart';
import '../data/local_engine.dart';
import '../data/models.dart';
import 'settings.dart';

/// 全局状态：设置、后端、能力矩阵、任务列表。
/// 任务状态只来自后端真实回报，不做任何本地“假装进度”。
class AppState extends ChangeNotifier {
  AppState(this.settings);

  final AppSettings settings;

  ConversionBackend? _backend;
  CapabilityMatrix? _capabilities;
  String? _capabilityError;
  bool _loadingCapabilities = false;

  final Map<String, JobView> _jobs = {};
  final Map<String, StreamSubscription<JobView>> _watchers = {};
  final List<String> _order = [];
  String? _outputDir;
  bool _busy = false;

  ConversionBackend? get backend => _backend;
  CapabilityMatrix? get capabilities => _capabilities;
  String? get capabilityError => _capabilityError;
  bool get loadingCapabilities => _loadingCapabilities;
  bool get busy => _busy;

  List<JobView> get jobs {
    final list = _order
        .map((id) => _jobs[id])
        .whereType<JobView>()
        .toList();
    list.sort((a, b) => b.createdAt.compareTo(a.createdAt));
    return list;
  }

  List<JobView> get activeJobs => jobs.where((j) => j.isActive).toList();
  List<JobView> get finishedJobs => jobs.where((j) => !j.isActive).toList();

  bool get isLocalMode => settings.mode == 'local';

  Future<String> ensureOutputDir() async {
    if (_outputDir != null) return _outputDir!;
    if (kIsWeb) {
      _outputDir = '';
      return _outputDir!;
    }
    try {
      final docs = await getApplicationDocumentsDirectory();
      final dir = Directory('${docs.path}/FormatFerry');
      if (!await dir.exists()) await dir.create(recursive: true);
      _outputDir = dir.path;
    } catch (_) {
      final fallback = Directory(
          '${Directory.systemTemp.path}${Platform.pathSeparator}FormatFerry');
      await fallback.create(recursive: true);
      _outputDir = fallback.path;
    }
    return _outputDir!;
  }

  Future<void> setOutputDir(String? path) async {
    _outputDir = path;
    notifyListeners();
  }

  Future<void> init() async {
    await _rebuildBackend();
  }

  Future<void> _rebuildBackend() async {
    // 网页版没有 dart:ffi，本地引擎物理上不存在。这里直接把模式落到“局域网”，
    // 而不是先假装本地可用再抛一个红色报错。
    if (kIsWeb && settings.mode == 'local') {
      settings.mode = 'lan';
      await settings.save();
    }
    for (final sub in _watchers.values) {
      await sub.cancel();
    }
    _watchers.clear();
    _jobs.clear();
    _order.clear();

    switch (settings.mode) {
      case 'lan':
      case 'selfhost':
        final http = HttpBackend(
          baseUrl: settings.serverUrl.trim(),
          token: settings.serverToken.trim(),
          kindOverride: settings.mode,
        );
        // Web 端挂一层 WASM 子集后端；胶水接通前它内部全部回退到 HTTP 后端。
        _backend = kIsWeb ? WasmBackend(fallback: http) : http;
      default:
        _backend = LocalBackend();
    }
    notifyListeners();
    await Future.wait([loadCapabilities(), loadHistory()]);
  }

  Future<void> switchMode(String mode) async {
    if (kIsWeb && mode == 'local') return;
    settings.mode = mode;
    await settings.save();
    await _rebuildBackend();
  }

  Future<void> updateServer({String? url, String? token, String? mode}) async {
    if (url != null) settings.serverUrl = url;
    if (token != null) settings.serverToken = token;
    if (mode != null) settings.mode = mode;
    await settings.save();
    await _rebuildBackend();
  }

  Future<void> loadCapabilities() async {
    _loadingCapabilities = true;
    _capabilityError = null;
    notifyListeners();

    final backend = _backend;
    if (backend == null) {
      _loadingCapabilities = false;
      notifyListeners();
      return;
    }

    if (backend.kind == 'local' && !LocalEngine.available) {
      _capabilityError = 'local engine unavailable: ${LocalEngine.loadError}';
      _capabilities = null;
      _loadingCapabilities = false;
      notifyListeners();
      return;
    }

    try {
      _capabilities = await backend.capabilities();
    } catch (e) {
      // 原始异常（ClientException: Failed to fetch, uri=...）对用户没意义，
      // 换成“该做什么”的说明，同时把地址带上方便排查。
      _capabilityError = backend.kind == 'local'
          ? '本地引擎暂时不可用：${LocalEngine.loadError ?? e}'
          : '连不上转换服务 ${backend.targetDescription}。请确认服务已启动、地址和 token 正确，'
              '${kIsWeb ? '或刷新页面重试。' : '或回到本地离线模式。'}';
      _capabilities = null;
    }
    _loadingCapabilities = false;
    notifyListeners();
  }

  Future<void> loadHistory() async {
    final backend = _backend;
    if (backend == null) return;
    try {
      final historic = await backend.history(limit: 100);
      for (final job in historic) {
        if (!_jobs.containsKey(job.id)) {
          _jobs[job.id] = job;
          _order.add(job.id);
        }
      }
      notifyListeners();
    } catch (_) {
      // 历史读取失败不影响转换主流程，界面保持空列表而不是报错弹窗。
    }
  }

  /// 提交任务并开始跟踪真实进度。
  Future<JobView> submit({
    required String operationId,
    required List<InputFile> files,
    required Map<String, dynamic> params,
    int priority = 0,
  }) async {
    final backend = _backend;
    if (backend == null) {
      throw StateError('no backend selected');
    }
    _busy = true;
    notifyListeners();
    try {
      final outputDir = await ensureOutputDir();
      final request = JobRequest(
        operationId: operationId,
        files: files,
        params: {...params, '__output_dir': outputDir},
        priority: priority,
      );
      final job = await backend.submit(request);
      _jobs[job.id] = job;
      if (!_order.contains(job.id)) _order.insert(0, job.id);
      notifyListeners();

      final sub = backend.watch(job, request).listen(
        (update) {
          _jobs[update.id] = update;
          notifyListeners();
          if (!update.isActive) {
            _watchers.remove(update.id)?.cancel();
            loadHistory();
          }
        },
        onError: (Object e) {
          _jobs[job.id] = job.copyWithFailure(e.toString());
          notifyListeners();
          _watchers.remove(job.id)?.cancel();
        },
      );
      _watchers[job.id] = sub;
      return job;
    } finally {
      _busy = false;
      notifyListeners();
    }
  }

  Future<void> cancelJob(String id) async {
    await _backend?.cancel(id);
    await Future<void>.delayed(const Duration(milliseconds: 300));
    final current = _jobs[id];
    if (current != null && current.isActive) {
      _jobs[id] = current.copyWithCancelled();
    }
    notifyListeners();
  }

  Future<void> retryJob(String id) async {
    final backend = _backend;
    final job = _jobs[id];
    if (backend == null || job == null) return;
    if (backend.kind == 'local') {
      // 本地重试：重新读原始输入无法保证路径仍存在，交给用户重新提交；
      // 这里只把状态提示说清楚，不伪造一次“成功重试”。
      throw StateError('local retry needs the original files; submit them again');
    }
    await backend.retry(id);
    await Future<void>.delayed(const Duration(milliseconds: 400));
    try {
      final refreshed = await backend.history(limit: 20);
      for (final j in refreshed) {
        if (j.id == id) {
          _jobs[j.id] = j;
          notifyListeners();
          return;
        }
      }
    } catch (_) {}
  }

  Future<void> deleteJob(String id) async {
    await _backend?.delete(id);
    _jobs.remove(id);
    _order.remove(id);
    notifyListeners();
  }

  Future<void> clearHistory() async {
    await _backend?.clearHistory();
    _jobs.removeWhere((_, job) => !job.isActive);
    _order.removeWhere((id) => !_jobs.containsKey(id));
    notifyListeners();
  }

  Future<bool> testConnection() async {
    final b = _backend;
    if (b == null) return false;
    return b.ping();
  }

  Future<void> updateThemeMode(String value) async {
    settings.themeMode = switch (value) {
      'light' => ThemeMode.light,
      'dark' => ThemeMode.dark,
      _ => ThemeMode.system,
    };
    await settings.save();
    notifyListeners();
  }

  Future<void> updateAccent(String id) async {
    settings.accentId = id;
    await settings.save();
    notifyListeners();
  }

  Future<void> updateLanguage(String lang, {bool followSystem = false}) async {
    settings.language = lang;
    // 手动选语言即退出“跟随系统”，否则设置会被系统语言覆盖。
    settings.languageFollowsSystem = followSystem;
    await settings.save();
    notifyListeners();
  }

  @override
  void dispose() {
    for (final sub in _watchers.values) {
      sub.cancel();
    }
    super.dispose();
  }
}

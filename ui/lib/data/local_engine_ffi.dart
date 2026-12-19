import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';

import 'package:ffi/ffi.dart';

/// 桌面/移动端的本地引擎：直接调用 Rust 编译出的 C ABI（libformatferry）。
///
/// 转换在独立 isolate 里同步执行，UI 线程只负责收进度消息；
/// 取消通过 `ff_cancel(job_id)` 让 Rust 侧真正杀掉 FFmpeg/LibreOffice 子进程。

typedef _FfStringFreeNative = Void Function(Pointer<Utf8>);
typedef _FfStringFree = void Function(Pointer<Utf8>);
typedef _FfRunNative = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _FfRun = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _FfCancelNative = Int32 Function(Pointer<Utf8>);
typedef _FfCancel = int Function(Pointer<Utf8>);
typedef _ProgressNative = Void Function(Pointer<Utf8>, Uint8, Pointer<Utf8>);

class _Bindings {
  _Bindings(this.lib)
      : free = lib.lookupFunction<_FfStringFreeNative, _FfStringFree>(
            'ff_string_free'),
        run = lib.lookupFunction<_FfRunNative, _FfRun>('ff_run'),
        cancel = lib.lookupFunction<_FfCancelNative, _FfCancel>('ff_cancel'),
        setProgress = lib.lookupFunction<
            Void Function(Pointer<NativeFunction<_ProgressNative>>),
            void Function(Pointer<NativeFunction<_ProgressNative>>)>(
          'ff_set_progress_cb',
        ),
        capabilities = lib.lookupFunction<Pointer<Utf8> Function(),
            Pointer<Utf8> Function()>('ff_capabilities');

  final DynamicLibrary lib;
  final _FfStringFree free;
  final _FfRun run;
  final _FfCancel cancel;
  final void Function(Pointer<NativeFunction<_ProgressNative>>) setProgress;
  final Pointer<Utf8> Function() capabilities;

  String take(Pointer<Utf8> ptr) {
    if (ptr == nullptr) return '';
    try {
      return ptr.toDartString();
    } finally {
      free(ptr);
    }
  }
}

class LocalEngine {
  LocalEngine._();

  static _Bindings? _bindings;
  static String? _loadError;
  static String? _overridePath;
  static String? _resolvedPath;

  /// 测试/打包时可以直接指定动态库位置，避免猜路径。
  static set overrideLibraryPath(String? path) {
    _overridePath = path;
    _bindings = null;
    _loadError = null;
  }

  static String? get overrideLibraryPathValue => _overridePath;
  static final Map<String, StreamController<Map<String, dynamic>>> _streams = {};

  /// 依次尝试：环境变量 → 可执行文件同目录 → 平台默认名。
  static List<String> _candidates() {
    final env = _overridePath ?? Platform.environment['FORMATFERRY_LIB'];
    final exeDir = File(Platform.resolvedExecutable).parent.path;
    final name = Platform.isWindows
        ? 'formatferry.dll'
        : Platform.isMacOS
            ? 'libformatferry.dylib'
            : 'libformatferry.so';
    return [
      if (env != null && env.isNotEmpty) env,
      '$exeDir/$name',
      // Flutter Linux/macOS 打包后原生库在 bundle/lib 或 bundle/Frameworks
      '$exeDir/lib/$name',
      '$exeDir/../lib/$name',
      '$exeDir/../Frameworks/$name',
      // 开发期：直接指向仓库 target 目录
      '$exeDir/../../../../target/debug/$name',
      '$exeDir/../../../../target/release/$name',
      name,
    ];
  }

  static _Bindings? _load() {
    if (_bindings != null) return _bindings;
    if (_loadError != null) return null;
    final tried = <String>[];
    for (final candidate in _candidates()) {
      try {
        final lib = DynamicLibrary.open(candidate);
        _bindings = _Bindings(lib);
        _resolvedPath = candidate;
        return _bindings;
      } catch (e) {
        tried.add('$candidate (${e.runtimeType})');
      }
    }
    if (Platform.isIOS) {
      try {
        _bindings = _Bindings(DynamicLibrary.process());
        _resolvedPath = null;
        return _bindings;
      } catch (e) {
        tried.add('process ($e)');
      }
    }
    _loadError = 'tried: ${tried.join(' | ')}';
    return null;
  }

  static bool get available => _load() != null;
  static String? get loadError => _loadError;

  static Future<String> capabilitiesJson() async {
    final b = _load();
    if (b == null) return '{"error":"local engine unavailable"}';
    return b.take(b.capabilities());
  }

  static Future<Map<String, dynamic>> historyJson(int limit) async {
    final b = _load();
    if (b == null) return {'ok': false, 'error': _loadError};
    return _callJson('ff_history', (lib) {
      final fn = lib.lookupFunction<Pointer<Utf8> Function(Uint32),
          Pointer<Utf8> Function(int)>('ff_history');
      return fn(limit);
    });
  }

  static Future<Map<String, dynamic>> clearHistory(int keep) async {
    final b = _load();
    if (b == null) return {'ok': false, 'error': _loadError};
    return _callJson('ff_clear_history', (lib) {
      final fn = lib.lookupFunction<Pointer<Utf8> Function(Uint32),
          Pointer<Utf8> Function(int)>('ff_clear_history');
      return fn(keep);
    });
  }

  static Future<void> deleteJob(String id) async {
    _load();
    final lib = _bindings?.lib;
    if (lib == null) return;
    final fn = lib.lookupFunction<Int32 Function(Pointer<Utf8>),
        int Function(Pointer<Utf8>)>('ff_delete_job');
    final ptr = id.toNativeUtf8();
    try {
      fn(ptr);
    } finally {
      malloc.free(ptr);
    }
  }

  static Future<Map<String, dynamic>> _callJson(
      String name, Pointer<Utf8> Function(DynamicLibrary) call) async {
    _load();
    final b = _bindings;
    if (b == null) return {'ok': false, 'error': _loadError};
    final ptr = call(b.lib);
    final raw = b.take(ptr);
    try {
      return jsonDecode(raw) as Map<String, dynamic>;
    } catch (_) {
      return {'ok': false, 'error': 'bad JSON from $name: $raw'};
    }
  }

  /// 在后台 isolate 里执行转换；进度通过 NativeCallable 直接回到主 isolate。
  ///
  /// 注意：NativeCallable.listener 只能把消息投递给“创建它的 isolate”，
  /// 所以回调必须在主 isolate 注册，工作 isolate 只负责跑同步 FFI。
  static Stream<Map<String, dynamic>> run(Map<String, dynamic> request) {
    final jobId = (request['job_id'] as String?) ?? '';
    final controller = StreamController<Map<String, dynamic>>();
    _streams[jobId] = controller;

    _load();
    final bindings = _bindings;
    if (bindings == null) {
      controller.add({
        'type': 'done',
        'ok': false,
        'error': 'local engine unavailable: $_loadError',
      });
      controller.close();
      return controller.stream;
    }

    final callback = NativeCallable<_ProgressNative>.listener(
      (Pointer<Utf8> id, int pct, Pointer<Utf8> msg) {
        if (controller.isClosed) return;
        controller.add({
          'type': 'progress',
          'job_id': id.toDartString(),
          'progress': pct,
          'message': msg.toDartString(),
        });
      },
    );
    bindings.setProgress(callback.nativeFunction);

    final port = ReceivePort();
    port.listen((message) {
      if (message is! Map) return;
      final map = message.cast<String, dynamic>();
      if (!controller.isClosed) {
        controller.add(map);
        if (map['type'] == 'done') {
          controller.close();
        }
      }
      if (map['type'] == 'done') {
        _streams.remove(jobId);
        port.close();
        callback.close();
        bindings.setProgress(nullptr);
      }
    });

    Isolate.spawn(_runIsolate, {
      'request': request,
      'send': port.sendPort,
      'library': _resolvedPath,
    });

    controller.onCancel = () {
      _streams.remove(jobId);
      port.close();
      callback.close();
    };
    return controller.stream;
  }

  static void _runIsolate(Map<String, dynamic> args) {
    final send = args['send'] as SendPort;
    final request = (args['request'] as Map).cast<String, dynamic>();
    final libPath = args['library'] as String?;
    _Bindings? bindings;
    final candidates = [
      if (libPath != null) libPath,
      ..._candidates(),
    ];
    for (final candidate in candidates) {
      try {
        bindings = _Bindings(DynamicLibrary.open(candidate));
        break;
      } catch (_) {}
    }
    if (bindings == null) {
      send.send({
        'type': 'done',
        'ok': false,
        'error': 'local engine library not found in worker isolate',
      });
      return;
    }
    final reqPtr = jsonEncode(request).toNativeUtf8();
    try {
      final resultPtr = bindings.run(reqPtr);
      final raw = bindings.take(resultPtr);
      send.send({'type': 'done', 'ok': true, 'result': jsonDecode(raw)});
    } catch (e) {
      send.send({'type': 'done', 'ok': false, 'error': e.toString()});
    } finally {
      malloc.free(reqPtr);
    }
  }

  static Future<void> cancel(String jobId) async {
    final b = _load();
    if (b == null) return;
    final ptr = jobId.toNativeUtf8();
    try {
      b.cancel(ptr);
    } finally {
      malloc.free(ptr);
    }
  }
}

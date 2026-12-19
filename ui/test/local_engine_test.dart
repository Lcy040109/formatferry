import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:formatferry/data/local_engine.dart';
import 'package:formatferry/data/models.dart';

/// 真实验证：Dart → C ABI → Rust 引擎 → 真实文件产出。
/// 先构建：cargo build -p formatferry-ffi，然后在 ui/ 下运行 flutter test。
void main() {
  final libPath = Platform.environment['FORMATFERRY_LIB'] ??
      '../target/debug/libformatferry.so';

  setUpAll(() {
    final file = File(libPath);
    if (!file.existsSync()) {
      fail('缺少动态库 $libPath，请先运行 cargo build -p formatferry-ffi');
    }
    LocalEngine.overrideLibraryPath = file.absolute.path;
  });

  test('local engine loads and reports the real capability matrix', () async {
    expect(LocalEngine.available, isTrue, reason: '${LocalEngine.loadError}');
    final raw = await LocalEngine.capabilitiesJson();
    final json = jsonDecode(raw) as Map<String, dynamic>;
    final matrix = CapabilityMatrix.fromJson(json);
    expect(matrix.app, 'FormatFerry');
    expect(matrix.counts.operations, greaterThan(30));
    expect(matrix.counts.available, greaterThan(0));
    expect(matrix.engines, isNotEmpty);
    expect(matrix.available.every((c) => c.operation.id.isNotEmpty), isTrue);
  });

  test('runs a real image conversion and verifies the produced file', () async {
    final fixture = File('../.fixtures/photo.png');
    expect(fixture.existsSync(), isTrue,
        reason: 'run: bash scripts/make_fixtures.sh');

    final outDir = await Directory.systemTemp.createTemp('formatferry-test-');
    final events = <Map<String, dynamic>>[];
    await for (final event in LocalEngine.run({
      'op': 'image.convert',
      'inputs': [fixture.absolute.path],
      'output_dir': outDir.path,
      'params': {'format': 'webp', 'quality': 80},
      'job_id': 'dart-ffi-test',
    })) {
      events.add(event);
    }

    expect(events, isNotEmpty);
    final done = events.last;
    expect(done['type'], 'done');
    expect(done['ok'], isTrue, reason: '${done['error']}');
    final job = (done['result'] as Map)['job'] as Map;
    expect(job['state'], 'succeeded');
    final outputs = (job['outputs'] as List).cast<String>();
    expect(outputs, isNotEmpty);

    final produced = File(outputs.first);
    expect(produced.existsSync(), isTrue);
    expect(produced.lengthSync(), greaterThan(1000));
    final head = produced.readAsBytesSync().sublist(0, 12);
    expect(String.fromCharCodes(head.sublist(0, 4)), 'RIFF');
    expect(String.fromCharCodes(head.sublist(8, 12)), 'WEBP');

    // 进度回调确实从 Rust 传回了 Dart（完成事件至少一条 100%）。
    final progress = events.where((e) => e['type'] == 'progress').toList();
    expect(progress, isNotEmpty);
    expect(progress.last['progress'], 100);

    await outDir.delete(recursive: true);
  });

  test('invalid input fails honestly instead of pretending success', () async {
    final fixture = File('../.fixtures/note.txt');
    final outDir = await Directory.systemTemp.createTemp('formatferry-test-');
    Map<String, dynamic>? last;
    await for (final event in LocalEngine.run({
      'op': 'image.convert',
      'inputs': [fixture.absolute.path],
      'output_dir': outDir.path,
      'params': {'format': 'webp'},
      'job_id': 'dart-ffi-bad',
    })) {
      last = event;
    }
    expect(last, isNotNull);
    final result =
        (last!['result'] as Map).cast<String, dynamic>();
    expect(result['ok'], isFalse);
    final job = (result['job'] as Map).cast<String, dynamic>();
    expect(job['state'], 'failed');
    expect((job['error'] as String).toLowerCase(), contains('does not accept'));
    await outDir.delete(recursive: true);
  });
}

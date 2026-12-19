/// Web 版没有 dart:ffi，本地引擎不可用；界面会引导用户连接局域网/自托管服务。
class LocalEngine {
  LocalEngine._();

  static set overrideLibraryPath(String? path) {}
  static String? get overrideLibraryPathValue => null;
  static bool get available => false;
  static String? get loadError => 'dart:ffi is not available on the web build';

  static Future<String> capabilitiesJson() async =>
      '{"error":"local engine unavailable on web"}';

  static Future<Map<String, dynamic>> historyJson(int limit) async => {
        'ok': false,
        'error': 'local history is not available on the web build',
      };

  static Future<Map<String, dynamic>> clearHistory(int keep) async => {
        'ok': false,
        'error': 'local history is not available on the web build',
      };

  static Future<void> deleteJob(String id) async {}

  static Stream<Map<String, dynamic>> run(Map<String, dynamic> request) async* {
    yield {
      'type': 'done',
      'ok': false,
      'error': 'The web build converts through a LAN or self-hosted server.',
    };
  }

  static Future<void> cancel(String jobId) async {}
}

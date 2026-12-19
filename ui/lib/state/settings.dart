import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// 用户偏好：全部存在本机（shared_preferences），不上传、不云同步。
class AppSettings {
  AppSettings({
    this.themeMode = ThemeMode.system,
    this.accentId = 'ferry',
    this.language = 'zh',
    this.mode = 'local',
    this.serverUrl = '',
    this.serverToken = '',
    this.languageFollowsSystem = true,
  });

  ThemeMode themeMode;
  String accentId;
  String language; // zh / en
  String mode; // local / lan / selfhost
  String serverUrl;
  String serverToken;
  bool languageFollowsSystem;

  bool get chinese => language == 'zh';

  /// 服务地址留空表示“同源”：网页由哪个站点提供，就请求那个站点的后端，
  /// 公开托管时无需手动填写地址。
  bool get usesSameOrigin => serverUrl.trim().isEmpty;

  static const _kTheme = 'theme_mode';
  static const _kAccent = 'accent_id';
  static const _kLang = 'language';
  static const _kLangAuto = 'language_follows_system';
  static const _kMode = 'engine_mode';
  static const _kUrl = 'server_url';
  static const _kToken = 'server_token';

  static Future<AppSettings> load() async {
    final prefs = await SharedPreferences.getInstance();
    final systemLocale = WidgetsBinding.instance.platformDispatcher.locale;
    // 旧版本网页默认把后端指到访客本机 127.0.0.1；公开托管时该地址必然连不上，
    // 这里把它迁移为空（同源），不再沿用本机回环地址。
    final savedUrl = prefs.getString(_kUrl);
    final migratedUrl =
        kIsWeb && savedUrl == 'http://127.0.0.1:8787' ? '' : savedUrl;
    final settings = AppSettings(
      themeMode: switch (prefs.getString(_kTheme)) {
        'light' => ThemeMode.light,
        'dark' => ThemeMode.dark,
        _ => ThemeMode.system,
      },
      accentId: prefs.getString(_kAccent) ?? 'ferry',
      // 中文优先：只有系统明确是英文时才默认英文，避免 C/POSIX locale 下界面变英文。
      language: prefs.getString(_kLang) ??
          (systemLocale.languageCode == 'en' ? 'en' : 'zh'),
      mode: prefs.getString(_kMode) ?? 'local',
      serverUrl: migratedUrl ?? (kIsWeb ? '' : 'http://127.0.0.1:8787'),
      serverToken: prefs.getString(_kToken) ?? '',
      languageFollowsSystem: prefs.getBool(_kLangAuto) ?? true,
    );
    return settings;
  }

  Future<void> save() async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(
        _kTheme,
        switch (themeMode) {
          ThemeMode.light => 'light',
          ThemeMode.dark => 'dark',
          ThemeMode.system => 'system',
        });
    await prefs.setString(_kAccent, accentId);
    await prefs.setString(_kLang, language);
    await prefs.setBool(_kLangAuto, languageFollowsSystem);
    await prefs.setString(_kMode, mode);
    await prefs.setString(_kUrl, serverUrl);
    await prefs.setString(_kToken, serverToken);
  }
}

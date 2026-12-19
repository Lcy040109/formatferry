import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// 用户偏好：全部存在本机（shared_preferences），不上传、不云同步。
class AppSettings {
  AppSettings({
    this.themeMode = ThemeMode.system,
    this.accentId = 'ferry',
    this.language = 'zh',
    this.mode = 'local',
    this.serverUrl = 'http://127.0.0.1:8787',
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
      serverUrl: prefs.getString(_kUrl) ?? 'http://127.0.0.1:8787',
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

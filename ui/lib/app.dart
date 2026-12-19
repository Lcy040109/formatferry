import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';

import 'design/tokens.dart';
import 'features/shell.dart';
import 'i18n/strings.dart';
import 'state/app_state.dart';

class FormatFerryApp extends StatelessWidget {
  const FormatFerryApp({super.key, required this.state});

  final AppState state;

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: state,
      builder: (context, _) {
        final settings = state.settings;
        final accent = FormatFerryTokens.accents.firstWhere(
          (a) => a.id == settings.accentId,
          orElse: () => FormatFerryTokens.accents.first,
        );
        // 跟随系统：开关打开时每次构建都读平台语言，切换系统语言后无需重启。
        final systemLang =
            WidgetsBinding.instance.platformDispatcher.locale.languageCode;
        final lang = settings.languageFollowsSystem
            ? (systemLang == 'zh' ? 'zh' : 'en')
            : settings.language;
        final strings = lang == 'zh' ? const ZhStrings() : const EnStrings();
        final locale = Locale(lang);

        return MaterialApp(
          title: 'FormatFerry',
          debugShowCheckedModeBanner: false,
          themeMode: settings.themeMode,
          theme: FormatFerryTokens.theme(Brightness.light, accent.color),
          darkTheme: FormatFerryTokens.theme(Brightness.dark, accent.color),
          locale: locale,
          supportedLocales: const [Locale('zh'), Locale('en')],
          localizationsDelegates: const [
            GlobalMaterialLocalizations.delegate,
            GlobalWidgetsLocalizations.delegate,
            GlobalCupertinoLocalizations.delegate,
          ],
          builder: (context, child) => StringsScope(
            strings: strings,
            child: child ?? const SizedBox.shrink(),
          ),
          home: HomeShell(state: state),
        );
      },
    );
  }
}

/// 首屏启动页：等设置与能力矩阵读完再进主界面，避免闪一下空列表。
class BootstrapScreen extends StatelessWidget {
  const BootstrapScreen({super.key, required this.future, required this.state});

  final Future<void> future;
  final AppState state;

  @override
  Widget build(BuildContext context) {
    return FutureBuilder<void>(
      future: future,
      builder: (context, snapshot) {
        if (snapshot.connectionState != ConnectionState.done) {
          // 启动页也必须挂在 MaterialApp 之下：Scaffold 依赖 Directionality /
          // Localizations，裸 Scaffold 在真机上会抛
          // "Null check operator used on a null value"。
          return MaterialApp(
            debugShowCheckedModeBanner: false,
            themeMode: ThemeMode.system,
            theme: FormatFerryTokens.theme(
              Brightness.light,
              FormatFerryTokens.accents.first.color,
            ),
            darkTheme: FormatFerryTokens.theme(
              Brightness.dark,
              FormatFerryTokens.accents.first.color,
            ),
            home: const Scaffold(
              body: Center(
                child: SizedBox(
                  width: 26,
                  height: 26,
                  child: CircularProgressIndicator(strokeWidth: 2.5),
                ),
              ),
            ),
          );
        }
        return FormatFerryApp(state: state);
      },
    );
  }
}

import 'dart:async';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:formatferry/app.dart';
import 'package:formatferry/design/logo.dart';
import 'package:formatferry/data/local_engine.dart';
import 'package:formatferry/state/app_state.dart';
import 'package:formatferry/state/settings.dart';

/// 界面冒烟测试：真实加载本地引擎、真实解析能力矩阵，然后渲染主界面。
/// 任何“假能力/假数据”都会在这里露出来（矩阵为空时首页会显示错误横幅）。
void main() {
  final libPath = Platform.environment['FORMATFERRY_LIB'] ??
      '../target/debug/libformatferry.so';

  setUpAll(() {
    final file = File(libPath);
    LocalEngine.overrideLibraryPath = file.absolute.path;
  });

  testWidgets('home renders the real capability counts', (tester) async {
    SharedPreferences.setMockInitialValues({});
    tester.view.physicalSize = const Size(1440, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final settings = AppSettings(language: 'zh', languageFollowsSystem: false);
    final state = AppState(settings);
    await state.init();

    expect(state.capabilities, isNotNull, reason: state.capabilityError);
    final available = state.capabilities!.counts.available;

    await tester.pumpWidget(FormatFerryApp(state: state));
    await tester.pump(const Duration(milliseconds: 300));

    expect(find.text('FormatFerry'), findsWidgets);
    expect(find.textContaining('$available/'), findsWidgets);
    expect(find.text('格式无界，转换自由'), findsWidgets);
  });

  testWidgets('switching language relabels the navigation', (tester) async {
    SharedPreferences.setMockInitialValues({});
    tester.view.physicalSize = const Size(1440, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final state = AppState(AppSettings(language: 'zh', languageFollowsSystem: false));
    await state.init();
    await tester.pumpWidget(FormatFerryApp(state: state));
    await tester.pump(const Duration(milliseconds: 200));
    expect(find.text('全部工具'), findsWidgets);

    await state.updateLanguage('en');
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('All tools'), findsWidgets);
    expect(find.text('Home'), findsWidgets);
  });

  // 回归：启动页在真机上曾经因为 Scaffold 没有 MaterialApp 祖先而崩溃。
  testWidgets('bootstrap splash renders before state is ready', (tester) async {
    final state = AppState(AppSettings(language: 'zh', languageFollowsSystem: false));
    await tester.pumpWidget(
      BootstrapScreen(future: Completer<void>().future, state: state),
    );
    await tester.pump();
    expect(tester.takeException(), isNull);
    // 启动页使用官方 Logo + 不确定进度条（不再显示伪造进度百分比）
    expect(find.byType(FormatFerrySplash), findsOneWidget);
    expect(find.byType(LinearProgressIndicator), findsOneWidget);
  });
}

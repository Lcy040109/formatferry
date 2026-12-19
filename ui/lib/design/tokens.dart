import 'package:flutter/material.dart';

/// FormatFerry 设计系统 / Design tokens.
///
/// 品牌四色（与 assets/branding/brand-guidelines.md 一致）：
///   主色 Ferry Blue  #5267FF
///   辅色 Mint Teal   #17C6B1
///   深色 Midnight    #111B31
///   浅色 Paper       #F4F6FA
/// 页面只引用 token，不写死颜色，切换主题色时全局一致变化。
class FormatFerryTokens {
  const FormatFerryTokens._();

  static const Color ferry = Color(0xFF5267FF); // 主色
  static const Color teal = Color(0xFF17C6B1); // 辅色
  static const Color midnight = Color(0xFF111B31); // 深色底 / 正文强调
  static const Color paper = Color(0xFFF4F6FA); // 浅色底
  static const Color coral = Color(0xFFE4572E); // 失败 / 警示
  static const Color amber = Color(0xFFF2A93B); // 进度 / 提示

  /// 可选主题色，设置页直接列出这 6 个。
  static const List<AccentChoice> accents = [
    AccentChoice('ferry', '渡轮蓝', 'Ferry Blue', ferry),
    AccentChoice('teal', '青碧', 'Mint Teal', teal),
    AccentChoice('violet', '鸢尾紫', 'Iris', Color(0xFF8B6CFF)),
    AccentChoice('amber', '琥珀', 'Amber', Color(0xFFD9891A)),
    AccentChoice('coral', '珊瑚', 'Coral', Color(0xFFE4572E)),
    AccentChoice('graphite', '石墨', 'Graphite', Color(0xFF3E4A63)),
  ];

  static ColorScheme light(Color seed) => ColorScheme.fromSeed(
        seedColor: seed,
        brightness: Brightness.light,
      ).copyWith(
        surface: paper,
        tertiary: teal,
        error: coral,
      );

  static ColorScheme dark(Color seed) => ColorScheme.fromSeed(
        seedColor: seed,
        brightness: Brightness.dark,
      ).copyWith(
        surface: const Color(0xFF0C1222),
        surfaceContainerLow: const Color(0xFF141E36),
        tertiary: teal,
        error: const Color(0xFFFF7A5C),
      );

  static ThemeData theme(Brightness brightness, Color seed) {
    final scheme = brightness == Brightness.light ? light(seed) : dark(seed);
    final base = ThemeData(
      useMaterial3: true,
      colorScheme: scheme,
      brightness: brightness,
      visualDensity: VisualDensity.adaptivePlatformDensity,
    );
    final radius = BorderRadius.circular(14);
    return base.copyWith(
      scaffoldBackgroundColor: scheme.surface,
      textTheme: base.textTheme.apply(
        bodyColor: scheme.onSurface,
        displayColor: scheme.onSurface,
      ),
      cardTheme: CardThemeData(
        elevation: 0,
        color: scheme.surfaceContainerLow,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(18),
          side: BorderSide(color: scheme.outlineVariant.withValues(alpha: 0.5)),
        ),
        margin: EdgeInsets.zero,
      ),
      dividerTheme: DividerThemeData(
        color: scheme.outlineVariant.withValues(alpha: 0.4),
        thickness: 1,
        space: 1,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: scheme.surfaceContainerHighest.withValues(alpha: 0.35),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(12),
          borderSide: BorderSide(color: scheme.outlineVariant),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(12),
          borderSide: BorderSide(color: scheme.outlineVariant),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(12),
          borderSide: BorderSide(color: scheme.primary, width: 1.6),
        ),
        isDense: true,
        contentPadding:
            const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      ),
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 16),
          shape: RoundedRectangleBorder(borderRadius: radius),
          textStyle: const TextStyle(fontWeight: FontWeight.w600),
        ),
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: OutlinedButton.styleFrom(
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 14),
          shape: RoundedRectangleBorder(borderRadius: radius),
        ),
      ),
      chipTheme: base.chipTheme.copyWith(
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(8),
        ),
        side: BorderSide(color: scheme.outlineVariant),
      ),
      snackBarTheme: SnackBarThemeData(
        behavior: SnackBarBehavior.floating,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
        ),
      ),
      navigationRailTheme: NavigationRailThemeData(
        backgroundColor: scheme.surface,
        indicatorColor: scheme.primary.withValues(alpha: 0.14),
        selectedIconTheme: IconThemeData(color: scheme.primary),
        selectedLabelTextStyle: TextStyle(
          color: scheme.primary,
          fontWeight: FontWeight.w600,
        ),
      ),
      navigationBarTheme: NavigationBarThemeData(
        backgroundColor: scheme.surface,
        indicatorColor: scheme.primary.withValues(alpha: 0.14),
        labelTextStyle: WidgetStatePropertyAll(
          TextStyle(fontSize: 12, color: scheme.onSurfaceVariant),
        ),
      ),
    );
  }
}

class AccentChoice {
  const AccentChoice(this.id, this.zh, this.en, this.color);
  final String id;
  final String zh;
  final String en;
  final Color color;

  String label(bool chinese) => chinese ? zh : en;
}

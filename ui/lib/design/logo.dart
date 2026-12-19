import 'package:flutter/material.dart';

import 'tokens.dart';

/// 品牌标记：官方 FormatFerry / 格舟 Logo。
///
/// 图形本身来自正式品牌资产 assets/branding/logo-original.png，仓库内所有位图与
/// 矢量都由 `assets/branding/generate_icons.py` 从这一张图派生，界面里不会出现
/// “第二套几何”。这里只做等比缩放显示：不重绘、不改配色、不加装饰。
class FormatFerryLogo extends StatelessWidget {
  const FormatFerryLogo({
    super.key,
    this.size = 40,
    this.mono = false,
    this.color,
  });

  final double size;

  /// 单色模式：使用纯色图案（深色底、水印、托盘等场景）。
  final bool mono;

  /// 单色模式下的图案颜色；为空时使用白色图案。
  final Color? color;

  static const _coloredAsset = 'assets/branding/logo-1024.png';
  static const _monoLightAsset = 'assets/branding/logo-mono-1024.png';

  @override
  Widget build(BuildContext context) {
    Widget image = Image.asset(
      mono ? _monoLightAsset : _coloredAsset,
      width: size,
      height: size,
      filterQuality: FilterQuality.high,
      isAntiAlias: true,
      semanticLabel: '格舟 FormatFerry',
    );
    if (mono && color != null) {
      image = ColorFiltered(
        colorFilter: ColorFilter.mode(color!, BlendMode.srcIn),
        child: image,
      );
    }
    return SizedBox(width: size, height: size, child: image);
  }
}

/// 启动页/加载态：官方 Logo + 不确定进度条。
///
/// 只表达“界面与引擎正在加载”，不显示任何伪造的百分比。
class FormatFerrySplash extends StatelessWidget {
  const FormatFerrySplash({super.key, this.message = '正在加载…'});

  final String message;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return ColoredBox(
      color: theme.colorScheme.surface,
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const FormatFerryLogo(size: 88),
            const SizedBox(height: 18),
            Text(
              'FormatFerry',
              style: theme.textTheme.titleMedium?.copyWith(
                fontWeight: FontWeight.w700,
                letterSpacing: 0.4,
              ),
            ),
            const SizedBox(height: 6),
            Text(
              message,
              style: theme.textTheme.bodySmall?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: 16),
            SizedBox(
              width: 132,
              height: 3,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(3),
                child: const LinearProgressIndicator(minHeight: 3),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class BrandLockup extends StatelessWidget {
  const BrandLockup({
    super.key,
    this.size = 34,
    this.showTagline = false,
    this.chinese = true,
  });

  final double size;
  final bool showTagline;
  final bool chinese;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        FormatFerryLogo(size: size),
        const SizedBox(width: 10),
        Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'FormatFerry',
              style: theme.textTheme.titleMedium?.copyWith(
                fontWeight: FontWeight.w700,
                letterSpacing: 0.3,
              ),
            ),
            if (showTagline)
              Text(
                chinese ? '格式无界，转换自由。' : 'Transform Anything, Anywhere.',
                style: theme.textTheme.bodySmall?.copyWith(
                  color: theme.colorScheme.onSurfaceVariant,
                ),
              ),
          ],
        ),
      ],
    );
  }
}

class AccentDot extends StatelessWidget {
  const AccentDot({super.key, required this.color, this.size = 10});
  final Color color;
  final double size;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        color: color,
        shape: BoxShape.circle,
        boxShadow: [
          BoxShadow(color: color.withValues(alpha: 0.35), blurRadius: 6),
        ],
      ),
    );
  }
}

class GrainBackground extends StatelessWidget {
  const GrainBackground({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Stack(
      children: [
        Positioned.fill(
          child: DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topLeft,
                end: Alignment.bottomRight,
                colors: [
                  scheme.surface,
                  Color.alphaBlend(
                    scheme.primary.withValues(alpha: 0.05),
                    scheme.surface,
                  ),
                ],
              ),
            ),
          ),
        ),
        Positioned(
          right: -80,
          top: -120,
          child: IgnorePointer(
            child: Container(
              width: 320,
              height: 320,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: FormatFerryTokens.amber.withValues(alpha: 0.08),
              ),
            ),
          ),
        ),
        child,
      ],
    );
  }
}

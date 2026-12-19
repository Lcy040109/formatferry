import 'package:flutter/material.dart';

import 'tokens.dart';

/// 品牌标记：折纸帆船。
///
/// 三块几何：两张错落的帆（主帆 = 品牌蓝，前帆 = 青碧）、一条船身，
/// 船身下方一对反向箭头表示“双向转换”；主帆顶端留一个折角，暗示“文件折角”。
/// 全部用 CustomPainter 矢量绘制，任意尺寸清晰，不依赖位图。
class FormatFerryLogo extends StatelessWidget {
  const FormatFerryLogo({
    super.key,
    this.size = 40,
    this.color,
    this.secondary,
    this.mono = false,
  });

  final double size;

  /// 主帆颜色；默认取主题主色（品牌蓝）。
  final Color? color;

  /// 前帆颜色；默认 Mint Teal。
  final Color? secondary;

  /// 单色模式：所有形状统一用 [color]，用于托盘/水印等场景。
  final bool mono;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final primary = color ?? scheme.primary;
    final accent = secondary ??
        (mono ? primary : FormatFerryTokens.teal);
    return SizedBox(
      width: size,
      height: size,
      child: CustomPaint(
        painter: _LogoPainter(primary, accent, mono),
      ),
    );
  }
}

class _LogoPainter extends CustomPainter {
  _LogoPainter(this.primary, this.secondary, this.mono);

  final Color primary;
  final Color secondary;
  final bool mono;

  @override
  void paint(Canvas canvas, Size size) {
    final s = size.width;
    final fill = Paint()..style = PaintingStyle.fill;

    Path poly(List<List<double>> pts) {
      final path = Path()..moveTo(pts.first[0] * s, pts.first[1] * s);
      for (final p in pts.skip(1)) {
        path.lineTo(p[0] * s, p[1] * s);
      }
      return path..close();
    }

    // 主帆：一张带折角的“文件页”，立在船上
    fill.color = primary;
    canvas.drawPath(
      poly([
        [0.105, 0.095],
        [0.325, 0.095],
        [0.455, 0.225],
        [0.455, 0.575],
        [0.105, 0.575],
      ]),
      fill,
    );

    // 折角：文件右上角折下去的一小块
    fill.color = mono
        ? primary
        : Color.alphaBlend(Colors.white.withValues(alpha: 0.34), primary);
    canvas.drawPath(
      poly([
        [0.325, 0.095],
        [0.455, 0.225],
        [0.325, 0.225],
      ]),
      fill,
    );

    // 前帆（右侧三角）
    fill.color = secondary;
    canvas.drawPath(
      poly([
        [0.525, 0.195],
        [0.525, 0.575],
        [0.870, 0.575],
      ]),
      fill,
    );

    // 船身
    fill.color = mono ? primary : FormatFerryTokens.midnight;
    canvas.drawPath(
      poly([
        [0.065, 0.635],
        [0.935, 0.635],
        [0.810, 0.780],
        [0.190, 0.780],
      ]),
      fill,
    );

    // 双向转换箭头：左右各一支，中间留白
    fill.color = secondary;
    canvas.drawPath(
      poly([
        [0.100, 0.870],
        [0.250, 0.805],
        [0.250, 0.840],
        [0.400, 0.840],
        [0.400, 0.900],
        [0.250, 0.900],
        [0.250, 0.935],
      ]),
      fill,
    );
    canvas.drawPath(
      poly([
        [0.900, 0.870],
        [0.750, 0.805],
        [0.750, 0.840],
        [0.600, 0.840],
        [0.600, 0.900],
        [0.750, 0.900],
        [0.750, 0.935],
      ]),
      fill,
    );
  }

  @override
  bool shouldRepaint(covariant _LogoPainter old) =>
      old.primary != primary ||
      old.secondary != secondary ||
      old.mono != mono;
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
        FormatFerryLogo(size: size, color: theme.colorScheme.primary),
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

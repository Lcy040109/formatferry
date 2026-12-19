import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import '../design/logo.dart';
import '../i18n/strings.dart';
import '../state/app_state.dart';
import 'home_page.dart';
import 'queue_page.dart';
import 'settings_page.dart';
import 'tools_page.dart';

class HomeShell extends StatefulWidget {
  const HomeShell({super.key, required this.state});

  final AppState state;

  @override
  State<HomeShell> createState() => _HomeShellState();
}

class _HomeShellState extends State<HomeShell> {
  int _index = 0;

  void _go(int index) => setState(() => _index = index);

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final chinese = Localizations.localeOf(context).languageCode == 'zh';
    final items = [
      _NavItem(t.navHome, Icons.home_outlined, Icons.home_rounded),
      _NavItem(t.navTools, Icons.grid_view_outlined, Icons.grid_view_rounded),
      _NavItem(t.navQueue, Icons.task_outlined, Icons.task_rounded),
      _NavItem(t.navHistory, Icons.history_outlined, Icons.history_rounded),
      _NavItem(t.navSettings, Icons.tune_outlined, Icons.tune_rounded),
    ];

    final pages = [
      HomePage(state: widget.state, onNavigate: _go),
      ToolsPage(state: widget.state),
      QueuePage(state: widget.state),
      HistoryPage(state: widget.state),
      SettingsPage(state: widget.state),
    ];

    final width = MediaQuery.sizeOf(context).width;
    final useRail = width >= 720;
    final extendedRail = width >= 1180;
    final isDesktopPlatform = !kIsWeb &&
        (Platform.isLinux || Platform.isMacOS || Platform.isWindows);

    return AnimatedBuilder(
      animation: widget.state,
      builder: (context, _) {
        final activeCount = widget.state.activeJobs.length;
        final body = GrainBackground(
          child: IndexedStack(index: _index, children: pages),
        );

        if (!useRail) {
          return Scaffold(
            body: SafeArea(child: body),
            bottomNavigationBar: NavigationBar(
              selectedIndex: _index,
              onDestinationSelected: _go,
              destinations: [
                for (var i = 0; i < items.length; i++)
                  NavigationDestination(
                    icon: Badge(
                      isLabelVisible: i == 2 && activeCount > 0,
                      label: Text('$activeCount'),
                      child: Icon(items[i].icon),
                    ),
                    selectedIcon: Icon(items[i].selectedIcon),
                    label: items[i].label,
                  ),
              ],
            ),
          );
        }

        return Scaffold(
          body: Row(
            children: [
              Container(
                decoration: BoxDecoration(
                  border: Border(
                    right: BorderSide(
                      color: Theme.of(context)
                          .colorScheme
                          .outlineVariant
                          .withValues(alpha: 0.4),
                    ),
                  ),
                ),
                child: Column(
                  children: [
                    Padding(
                      padding: const EdgeInsets.fromLTRB(16, 18, 16, 10),
                      child: extendedRail
                          ? BrandLockup(size: 30, chinese: chinese)
                          : const FormatFerryLogo(size: 28),
                    ),
                    Expanded(
                      child: NavigationRail(
                        extended: extendedRail,
                        selectedIndex: _index,
                        onDestinationSelected: _go,
                        labelType: extendedRail
                            ? NavigationRailLabelType.none
                            : NavigationRailLabelType.all,
                        groupAlignment: -0.9,
                        destinations: [
                          for (var i = 0; i < items.length; i++)
                            NavigationRailDestination(
                              icon: Badge(
                                isLabelVisible: i == 2 && activeCount > 0,
                                label: Text('$activeCount'),
                                child: Icon(items[i].icon),
                              ),
                              selectedIcon: Icon(items[i].selectedIcon),
                              label: Text(items[i].label),
                            ),
                        ],
                      ),
                    ),
                    if (extendedRail)
                      Padding(
                        padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              isDesktopPlatform
                                  ? (chinese ? '桌面版 · 本地引擎' : 'Desktop · local engine')
                                  : (chinese ? '已连接' : 'Connected'),
                              style: Theme.of(context)
                                  .textTheme
                                  .labelSmall
                                  ?.copyWith(
                                    color: Theme.of(context)
                                        .colorScheme
                                        .onSurfaceVariant,
                                  ),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
              ),
              Expanded(child: body),
            ],
          ),
        );
      },
    );
  }
}

class _NavItem {
  const _NavItem(this.label, this.icon, this.selectedIcon);
  final String label;
  final IconData icon;
  final IconData selectedIcon;
}

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:url_launcher/url_launcher.dart';

import '../data/local_engine.dart';
import '../design/logo.dart';
import '../design/tokens.dart';
import '../i18n/strings.dart';
import '../state/app_state.dart';
import '../state/settings.dart';
import '../widgets/common.dart';

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key, required this.state});

  final AppState state;

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  late final TextEditingController _url;
  late final TextEditingController _token;
  String? _connectionResult;
  bool _testing = false;

  @override
  void initState() {
    super.initState();
    _url = TextEditingController(text: widget.state.settings.serverUrl);
    _token = TextEditingController(text: widget.state.settings.serverToken);
  }

  @override
  void dispose() {
    _url.dispose();
    _token.dispose();
    super.dispose();
  }

  AppSettings get settings => widget.state.settings;

  @override
  Widget build(BuildContext context) {
    final t = context.t;
    final chinese = settings.chinese;
    final theme = Theme.of(context);
    final caps = widget.state.capabilities;

    return AnimatedBuilder(
      animation: widget.state,
      builder: (context, _) => ListView(
        padding: const EdgeInsets.fromLTRB(24, 22, 24, 40),
        children: [
          SectionHeader(
            title: t.settings,
            subtitle: chinese
                ? '所有选项只保存在这台设备上'
                : 'Every option stays on this device',
          ),
          const SizedBox(height: 18),

          _Section(
            title: t.appearance,
            children: [
              _row(
                t.themeMode,
                SegmentedButton<ThemeMode>(
                  segments: [
                    ButtonSegment(
                        value: ThemeMode.light,
                        label: Text(t.light),
                        icon: const Icon(Icons.light_mode_outlined, size: 16)),
                    ButtonSegment(
                        value: ThemeMode.dark,
                        label: Text(t.dark),
                        icon: const Icon(Icons.dark_mode_outlined, size: 16)),
                    ButtonSegment(
                        value: ThemeMode.system,
                        label: Text(t.system),
                        icon: const Icon(Icons.brightness_auto_outlined,
                            size: 16)),
                  ],
                  selected: {settings.themeMode},
                  onSelectionChanged: (s) =>
                      widget.state.updateThemeMode(switch (s.first) {
                    ThemeMode.light => 'light',
                    ThemeMode.dark => 'dark',
                    ThemeMode.system => 'system',
                  }),
                ),
              ),
              const SizedBox(height: 14),
              Align(
                alignment: Alignment.centerLeft,
                child: Text(t.accentColor,
                    style: theme.textTheme.bodySmall?.copyWith(
                        color: theme.colorScheme.onSurfaceVariant)),
              ),
              const SizedBox(height: 8),
              Wrap(
                spacing: 10,
                runSpacing: 10,
                children: FormatFerryTokens.accents
                    .map((accent) => InkWell(
                          onTap: () => widget.state.updateAccent(accent.id),
                          borderRadius: BorderRadius.circular(40),
                          child: Container(
                            padding: const EdgeInsets.symmetric(
                                horizontal: 12, vertical: 8),
                            decoration: BoxDecoration(
                              borderRadius: BorderRadius.circular(40),
                              border: Border.all(
                                color: settings.accentId == accent.id
                                    ? accent.color
                                    : theme.colorScheme.outlineVariant,
                                width: settings.accentId == accent.id ? 2 : 1,
                              ),
                            ),
                            child: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                AccentDot(color: accent.color, size: 14),
                                const SizedBox(width: 8),
                                Text(accent.label(chinese),
                                    style: theme.textTheme.bodySmall),
                              ],
                            ),
                          ),
                        ))
                    .toList(),
              ),
            ],
          ),

          _Section(
            title: t.language,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      chinese ? '界面语言' : 'Interface language',
                      style: theme.textTheme.bodyMedium,
                    ),
                  ),
                  SegmentedButton<String>(
                    segments: const [
                      ButtonSegment(value: 'zh', label: Text('中文')),
                      ButtonSegment(value: 'en', label: Text('English')),
                    ],
                    selected: {settings.language},
                    onSelectionChanged: (s) =>
                        widget.state.updateLanguage(s.first),
                  ),
                ],
              ),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                dense: true,
                value: settings.languageFollowsSystem,
                onChanged: (v) => widget.state.updateLanguage(
                  chinese ? 'zh' : 'en',
                  followSystem: v,
                ),
                title: Text(
                  chinese ? '跟随系统语言' : 'Follow system language',
                  style: theme.textTheme.bodyMedium,
                ),
                subtitle: Text(
                  chinese
                      ? '打开后界面语言随系统设置自动变化'
                      : 'Interface language follows the system setting',
                  style: theme.textTheme.bodySmall,
                ),
              ),
            ],
          ),

          _Section(
            title: t.engineMode,
            children: [
              _modeTile(
                id: 'local',
                title: t.modeLocal,
                body: t.modeLocalBody,
                icon: Icons.phone_iphone,
                enabled: !kIsWeb,
              ),
              _modeTile(
                id: 'lan',
                title: t.modeLan,
                body: t.modeLanBody,
                icon: Icons.lan_outlined,
                enabled: true,
              ),
              _modeTile(
                id: 'selfhost',
                title: t.modeSelfHost,
                body: t.modeSelfHostBody,
                icon: Icons.dns_outlined,
                enabled: true,
              ),
              if (kIsWeb)
                Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Text(
                    t.webNeedsServer,
                    style: theme.textTheme.bodySmall
                        ?.copyWith(color: theme.colorScheme.error),
                  ),
                ),
              if (settings.mode != 'local') ...[
                const SizedBox(height: 14),
                TextField(
                  controller: _url,
                  decoration: InputDecoration(
                    labelText: t.serverUrl,
                    hintText: kIsWeb
                        ? (chinese
                            ? '留空即使用当前站点（同源）'
                            : 'Leave empty to use this site (same origin)')
                        : 'http://192.168.1.10:8787',
                  ),
                  onSubmitted: (v) =>
                      widget.state.updateServer(url: v.trim()),
                ),
                const SizedBox(height: 10),
                TextField(
                  controller: _token,
                  obscureText: true,
                  decoration: InputDecoration(labelText: t.serverToken),
                  onSubmitted: (v) => widget.state.updateServer(token: v),
                ),
                const SizedBox(height: 10),
                Row(
                  children: [
                    FilledButton.tonalIcon(
                      onPressed: _testing ? null : _testConnection,
                      icon: const Icon(Icons.wifi_tethering, size: 18),
                      label: Text(t.connectTest),
                    ),
                    const SizedBox(width: 12),
                    if (_connectionResult != null)
                      Expanded(
                        child: Text(
                          _connectionResult!,
                          style: theme.textTheme.bodySmall?.copyWith(
                            color: _connectionResult == t.connected
                                ? theme.colorScheme.primary
                                : theme.colorScheme.error,
                          ),
                        ),
                      ),
                  ],
                ),
              ],
            ],
          ),

          _Section(
            title: t.capabilityMatrix,
            children: [
              if (caps == null)
                Text(widget.state.capabilityError ?? '—',
                    style: theme.textTheme.bodySmall)
              else ...[
                ...caps.engines.map((e) => ListTile(
                      contentPadding: EdgeInsets.zero,
                      dense: true,
                      leading: AccentDot(
                        color: e.available
                            ? theme.colorScheme.primary
                            : theme.colorScheme.error,
                        size: 9,
                      ),
                      title: Text(engineLabel(e.id)),
                      subtitle: Text(
                        e.available
                            ? (e.version ?? 'ready')
                            : (chinese
                                ? (e.reasonZh ?? '-')
                                : (e.reasonEn ?? '-')),
                        style: theme.textTheme.bodySmall,
                      ),
                      trailing: Text(
                        e.resumable
                            ? (chinese ? '可暂停' : 'pausable')
                            : (chinese ? '暂不支持暂停' : 'not pausable'),
                        style: theme.textTheme.labelSmall,
                      ),
                    )),
                const SizedBox(height: 6),
                Text(
                  '${caps.counts.available}/${caps.counts.operations} '
                  '${t.operationsAvailable}',
                  style: theme.textTheme.bodySmall,
                ),
              ],
            ],
          ),

          _Section(
            title: t.about,
            children: [
              Row(
                children: [
                  const FormatFerryLogo(size: 44),
                  const SizedBox(width: 14),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text('FormatFerry ${caps?.version ?? ''}',
                            style: theme.textTheme.titleSmall),
                        const SizedBox(height: 2),
                        Text(t.tagline, style: theme.textTheme.bodySmall),
                      ],
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 14),
              Text(
                t.privacyBody,
                style: theme.textTheme.bodySmall
                    ?.copyWith(color: theme.colorScheme.onSurfaceVariant),
              ),
              const SizedBox(height: 14),
              Wrap(
                spacing: 10,
                runSpacing: 8,
                children: [
                  OutlinedButton.icon(
                    onPressed: () => showLicensePage(
                      context: context,
                      applicationName: 'FormatFerry',
                      applicationVersion: caps?.version ?? '',
                      applicationLegalese:
                          'Offline-first converter · Source code: LicenseRef-MIT-No-Claude; third-party components under their own licenses.',
                    ),
                    icon: const Icon(Icons.description_outlined, size: 16),
                    label: Text(t.licenses),
                  ),
                  OutlinedButton.icon(
                    onPressed: () => launchUrl(
                      Uri.parse('https://github.com/Lcy040109/formatferry'),
                    ),
                    icon: const Icon(Icons.code, size: 16),
                    label: const Text('Source'),
                  ),
                ],
              ),
              const SizedBox(height: 10),
              Text(
                'local engine: ${LocalEngine.available ? "loaded" : (LocalEngine.loadError ?? "unavailable")}',
                style: theme.textTheme.labelSmall?.copyWith(
                  color: theme.colorScheme.onSurfaceVariant,
                ),
              ),
            ],
          ),

          _Section(
            title: t.developer,
            children: [
              ListTile(
                contentPadding: EdgeInsets.zero,
                dense: true,
                title: Text(chinese ? '重置设置' : 'Reset settings'),
                subtitle: Text(chinese
                    ? '清空本机偏好，不删除任何产物'
                    : 'Clear local preferences, keep all outputs'),
                trailing: IconButton(
                  icon: const Icon(Icons.restart_alt),
                  onPressed: () async {
                    final prefs = await SharedPreferences.getInstance();
                    await prefs.clear();
                    if (!context.mounted) return;
                    ScaffoldMessenger.of(context).showSnackBar(
                      SnackBar(
                          content: Text(chinese
                              ? '已重置，重启后生效'
                              : 'Reset. Restart to apply.')),
                    );
                  },
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _row(String label, Widget child) {
    return Row(
      children: [
        Expanded(
          child: Text(label,
              style: Theme.of(context).textTheme.bodyMedium),
        ),
        child,
      ],
    );
  }

  Widget _modeTile({
    required String id,
    required String title,
    required String body,
    required IconData icon,
    required bool enabled,
  }) {
    final theme = Theme.of(context);
    final selected = settings.mode == id;
    return InkWell(
      onTap: enabled
          ? () async {
              await widget.state.switchMode(id);
              setState(() {});
            }
          : null,
      borderRadius: BorderRadius.circular(12),
      child: Container(
        margin: const EdgeInsets.only(bottom: 8),
        padding: const EdgeInsets.all(12),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(12),
          border: Border.all(
            color: selected
                ? theme.colorScheme.primary
                : theme.colorScheme.outlineVariant.withValues(alpha: 0.6),
            width: selected ? 1.8 : 1,
          ),
          color: selected
              ? theme.colorScheme.primary.withValues(alpha: 0.06)
              : null,
        ),
        child: Row(
          children: [
            Icon(icon,
                size: 20,
                color: enabled
                    ? theme.colorScheme.primary
                    : theme.colorScheme.outline),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(title,
                      style: theme.textTheme.bodyMedium
                          ?.copyWith(fontWeight: FontWeight.w600)),
                  const SizedBox(height: 2),
                  Text(body, style: theme.textTheme.bodySmall),
                ],
              ),
            ),
            if (selected)
              Icon(Icons.check_circle, size: 18, color: theme.colorScheme.primary),
          ],
        ),
      ),
    );
  }

  Future<void> _testConnection() async {
    setState(() {
      _testing = true;
      _connectionResult = null;
    });
    await widget.state.updateServer(
      url: _url.text.trim(),
      token: _token.text.trim(),
    );
    final ok = await widget.state.testConnection();
    if (!mounted) return;
    setState(() {
      _testing = false;
      _connectionResult = ok ? context.t.connected : context.t.connectFailed;
    });
    if (ok) {
      await widget.state.loadCapabilities();
    }
  }
}

class _Section extends StatelessWidget {
  const _Section({required this.title, required this.children});

  final String title;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 22),
      child: Card(
        child: Padding(
          padding: const EdgeInsets.fromLTRB(18, 16, 18, 18),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              SectionHeader(title: title),
              const SizedBox(height: 12),
              ...children,
            ],
          ),
        ),
      ),
    );
  }
}

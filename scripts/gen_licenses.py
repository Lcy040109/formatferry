#!/usr/bin/env python3
"""生成 Rust 与 Dart 依赖许可证清单（docs/licenses-rust.md / docs/licenses-dart.md）。

用法：
  python3 scripts/gen_licenses.py            # 重新生成清单
  python3 scripts/gen_licenses.py --check    # 只比对，清单过期则退出码 1（CI 用）
"""
import sys
import json, os, re, subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(ROOT)

meta = json.loads(subprocess.check_output(['cargo', 'metadata', '--format-version', '1'], text=True))
pkgs = {p['id']: p for p in meta['packages']}
nodes = {n['id']: n for n in meta['resolve']['nodes']}
root = next(p['id'] for p in meta['packages'] if p['name'] == 'formatferry-core')

used, stack = set(), [root]
while stack:
    nid = stack.pop()
    if nid in used:
        continue
    used.add(nid)
    stack.extend(nodes[nid]['dependencies'])

rows = []
for pid in used:
    p = pkgs[pid]
    if p['name'].startswith('formatferry'):
        continue
    rows.append((p['name'], p['version'], p.get('license') or 'UNKNOWN',
                 p.get('repository') or p.get('homepage') or ''))
rows.sort()
lines = ['# 第三方依赖许可证清单（Rust 侧，自动生成）\n',
         f'共 {len(rows)} 个 crate（`formatferry-core` 的完整依赖闭包，含传递依赖）。\n',
         '> 许可证来自每个包自身的 `license` 字段（SPDX）；本项目自身代码为 LicenseRef-MIT-No-Claude，不改变任何依赖的原有许可证。\n',
         '| crate | 版本 | 许可证 | 主页 |', '|---|---|---|---|']
lines += [f'| `{n}` | {v} | {l} | {u} |' for n, v, l, u in rows]
rust_md = '\n'.join(lines) + '\n'
if '--check' not in sys.argv:
    open('docs/licenses-rust.md', 'w').write(rust_md)

cache = os.environ.get('PUB_CACHE', os.path.expanduser('~/.pub-cache'))
entries = re.findall(r'\n  ([a-zA-Z0-9_]+):\n(?:.*\n)*?    version: "([^"]+)"',
                     open('ui/pubspec.lock').read())
dart = []
for name, ver in entries:
    path = os.path.join(cache, 'hosted', 'pub.dev', f'{name}-{ver}', 'LICENSE')
    lic = '未随包分发 LICENSE'
    if os.path.exists(path):
        text = open(path, errors='ignore').read().lower()
        if 'apache license' in text:
            lic = 'Apache-2.0'
        elif 'permission is hereby granted, free of charge' in text:
            lic = 'MIT'
        elif 'bsd' in text:
            lic = 'BSD'
        else:
            lic = '见包内 LICENSE'
    dart.append((name, ver, lic))
dart.sort()
lines = ['# 第三方依赖许可证清单（Flutter / Dart 侧，自动生成）\n',
         f'共 {len(dart)} 个包（来自 `ui/pubspec.lock`，含传递依赖）。许可证从各包自带 LICENSE 文本识别。\n',
         '| 包 | 版本 | 许可证 |', '|---|---|---|']
lines += [f'| `{n}` | {v} | {l} |' for n, v, l in dart]
dart_md = '\n'.join(lines) + '\n'
if '--check' in sys.argv:
    stale = []
    for path, fresh in (('docs/licenses-rust.md', rust_md),):
        try:
            if open(path, encoding='utf-8').read() != fresh:
                stale.append(path)
        except FileNotFoundError:
            stale.append(path)
    # Dart 侧的“许可证”列依赖本机 PUB_CACHE 里的 LICENSE 文本，CI 审计机不装 Flutter，
    # 因此这里只严格比对依赖集合（名字+版本），许可证列不参与比较，避免假失败。
    try:
        have = set(re.findall(r'\| `([^`]+)` \| ([^ |]+) \|', open('docs/licenses-dart.md', encoding='utf-8').read()))
        want = {(n, v) for n, v, _ in dart}
        if have != want:
            stale.append('docs/licenses-dart.md（依赖集合或版本不一致）')
    except FileNotFoundError:
        stale.append('docs/licenses-dart.md')
    if stale:
        print('许可证清单已过期: ' + ', '.join(stale))
        sys.exit(1)
    print('许可证清单与依赖一致')
else:
    open('docs/licenses-dart.md', 'w').write(dart_md)
print(f'licenses: rust={len(rows)} dart={len(dart)}')

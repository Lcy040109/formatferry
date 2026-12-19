#!/usr/bin/env python3
"""从 formatferry probe --json 生成 docs/capabilities.md。"""
import datetime, json, os, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(ROOT)
raw = sys.argv[1] if len(sys.argv) > 1 else subprocess.check_output(
    ['./target/debug/formatferry', 'probe', '--json'], text=True)
m = json.loads(raw)

lines = ['# 能力矩阵（自动生成）\n',
         f"> 生成时间：{datetime.datetime.now().strftime('%Y-%m-%d %H:%M')} · 平台 `{m['platform']}/{m['arch']}` · FormatFerry {m['version']}\n",
         f"共 **{m['counts']['operations']}** 个操作，**{m['counts']['available']}** 个在当前机器可用，"
         f"**{m['counts']['unavailable']}** 个不可用（原因见下表，不隐藏、不降级冒充）。\n",
         '## 引擎\n', '| 引擎 | 状态 | 版本 / 原因 | 可暂停 |', '|---|---|---|---|']
for e in m['engines']:
    st = '✅ 可用' if e['available'] else '❌ 不可用'
    detail = e.get('version') or e.get('reason_zh') or e.get('reason_en') or '-'
    lines.append(f"| `{e['id']}` | {st} | {detail.replace('|', '/')} | {'是' if e['resumable'] else '否'} |")

order = {'video': 0, 'audio': 1, 'image': 2, 'pdf': 3, 'document': 4,
         'ebook': 5, 'archive': 6, 'ocr': 7}
caps = sorted(m['capabilities'], key=lambda c: (order.get(c['operation']['category'], 99), c['operation']['id']))
lines += ['\n## 操作\n', '| 操作 | 分类 | 引擎 | 输入 | 输出 | 状态 |', '|---|---|---|---|---|---|']
for c in caps:
    o, a = c['operation'], c['availability']
    st = {'available': '✅ 可用', 'planned': '🚧 开发中',
          'tool_missing': '⚠️ 缺工具'}.get(a['status'], '⛔ 平台不支持')
    lines.append(f"| `{o['id']}` | {o['category']} | {o['engine']} | {', '.join(o['input_exts'])} | {o['output_ext']} | {st} |")

lines += ['\n## 不可用项与真实原因\n', '| 操作 | 状态 | 原因（中文） |', '|---|---|---|']
for c in caps:
    a = c['availability']
    if a['status'] == 'available':
        continue
    reason = a.get('note_zh') or a.get('reason_zh') or '-'
    lines.append(f"| `{c['operation']['id']}` | {a['status']} | {reason.replace('|', '/')} |")

lines += ['\n---\n', '重新生成：`bash scripts/gen_docs.sh`。']
open('docs/capabilities.md', 'w').write('\n'.join(lines) + '\n')
print(f"capabilities.md: {len(caps)} ops")

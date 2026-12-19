#!/usr/bin/env python3
"""真实加载 libformatferry.so 跑一次转换，验证 C ABI 不是摆设。

用法：python3 scripts/ffi_smoke.py [path/to/libformatferry.so]
"""
import ctypes
import json
import os
import subprocess
import sys
import tempfile
import time

LIB = sys.argv[1] if len(sys.argv) > 1 else "target/debug/libformatferry.so"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
lib = ctypes.CDLL(os.path.abspath(LIB))

lib.ff_string_free.argtypes = [ctypes.c_void_p]
lib.ff_version.restype = ctypes.c_void_p
lib.ff_capabilities.restype = ctypes.c_void_p
lib.ff_run.restype = ctypes.c_void_p
lib.ff_run.argtypes = [ctypes.c_char_p]
lib.ff_self_test.restype = ctypes.c_void_p
CB = ctypes.CFUNCTYPE(None, ctypes.c_char_p, ctypes.c_uint8, ctypes.c_char_p)
lib.ff_set_progress_cb.argtypes = [CB]


def take(ptr):
    try:
        return ctypes.string_at(ptr).decode("utf-8")
    finally:
        lib.ff_string_free(ptr)


seen = []


def on_progress(job_id, pct, msg):
    seen.append((pct, msg.decode()))


cb = CB(on_progress)
lib.ff_set_progress_cb(cb)

ver = take(lib.ff_version())
self_test = json.loads(take(lib.ff_self_test()))
caps = json.loads(take(lib.ff_capabilities()))
print(f"lib version      : {ver}")
print(f"self-test        : engines={self_test['engines']} ops={self_test['operations']}")
print(f"capability counts: {caps['counts']}")
assert self_test["ok"] is True
assert caps["counts"]["available"] > 0

outdir = tempfile.mkdtemp(prefix="formatferry-ffi-")
src = os.path.join(ROOT, ".fixtures", "photo.png")
req = {
    "op": "image.convert",
    "inputs": [src],
    "output_dir": outdir,
    "params": {"format": "webp", "quality": 80},
    "job_id": "ffi-smoke-1",
}
t0 = time.time()
res = json.loads(take(lib.ff_run(json.dumps(req).encode())))
elapsed = time.time() - t0
print(f"ff_run           : ok={res['ok']} state={res['state']} {elapsed:.2f}s")
assert res["ok"], res
outputs = res["job"]["outputs"]
assert outputs, "no outputs"
sizes = [(os.path.basename(p), os.path.getsize(p)) for p in outputs]
print(f"outputs          : {sizes}")
print(f"progress events  : {len(seen)} last={seen[-1] if seen else None}")
assert seen, "no progress callbacks were delivered"

# 失败路径也要真的失败，而不是返回 ok
bad = dict(req, op="image.convert", inputs=[os.path.join(ROOT, ".fixtures", "note.txt")])
bad_res = json.loads(take(lib.ff_run(json.dumps(bad).encode())))
print(f"invalid input    : ok={bad_res['ok']} error={bad_res['job']['error'][:60]}...")
assert bad_res["ok"] is False
print("\nFFI smoke test passed")

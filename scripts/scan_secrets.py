#!/usr/bin/env python3
"""فحص بسيط: لا مفاتيح ولا رموز ولا روابط باعتماد في المستودع."""
import pathlib
import re
import sys

PATTERNS = [
    re.compile(r"gh[pousr]_[A-Za-z0-9]{20,}"),
    re.compile(r"github_pat_[A-Za-z0-9_]{20,}"),
    re.compile(r"-----BEGIN (RSA |EC )?PRIVATE KEY-----"),
    re.compile(r"https://[^/@\s]+:[^/@\s]+@"),
    re.compile(r"(?i)(api[_-]?key|secret|token|password)\s*[:=]\s*['\"](?!\$)[^'\"]{8,}['\"]"),
]
SKIP_DIRS = {".git", "target", "build", "dist"}
SKIP_FILES = {"scan_secrets.py"}
# لا استثناءات: مفتاح التوقيع في GitHub Secrets فقط منذ
# 2026-12-18، وقيم البيئة ($VAR) ليست أسراراً مكتوبة.
SKIP_PATHS = set()
ALLOWED_LITERALS = []

bad = []
for path in pathlib.Path(".").rglob("*"):
    if not path.is_file() or path.name in SKIP_FILES or str(path) in SKIP_PATHS:
        continue
    if any(part in SKIP_DIRS for part in path.parts):
        continue
    try:
        text = path.read_text(encoding="utf-8")
    except (UnicodeDecodeError, OSError):
        continue
    for literal in ALLOWED_LITERALS:
        text = text.replace(literal, "")
    for pattern in PATTERNS:
        if pattern.search(text):
            bad.append(str(path))
            break

if bad:
    print("::error::أنماط أسرار محتملة في:", ", ".join(bad))
    sys.exit(1)
print("فحص الأسرار: نظيف")

# 2. Code names and display names

Accepted, 2026-12-24. Magnus's most important rule.

Everything has a generic code name that never changes and is what files, keys, tests and code use. All words on screen are
in `labels.txt`. The whole test suite also runs with every word replaced (`CREATE_RENAME_TEST=1`), so code that leans on a
display name fails.

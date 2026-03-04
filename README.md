# ForgeCode v6

ForgeCode v6 extends the v5.1 prototype with stash/cherry-pick helpers, clickable Git file lists, and a basic conflict viewer.

## What changed from v5.1

- clickable staged/unstaged/untracked items (click to open)
- stash: save/apply/pop/drop + list + selection
- cherry-pick helper (applies to index/workdir; commit after resolving)
- conflict list (from index conflicts) + basic conflict viewer (ours/base/theirs sections)

## Existing features kept

- workspace explorer + filtering
- tabs + split editor panes
- embedded PTY terminal (`portable-pty`)
- command palette
- tree-sitter outline + syntax parse diagnostics for Rust, JavaScript, TypeScript/TSX, Python, and JSON
- Optional multi-language LSP bridge panel (rust-analyzer, TypeScript, Python, JSON)
- repository summary, staged/unstaged/untracked buckets, commit UI, branch switch/create

## Notes

This remains a strong prototype. Depending on your local crate versions and platform, small adjustments may still be needed. In this environment, `cargo`/`rustc` were not available, so the project could not be built locally before packaging.

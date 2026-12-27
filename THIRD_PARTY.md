# Third-party source notices

DesktopReveal contains selected shared components from [RustShell 0.3.6](https://github.com/DimaSelovek/RustShell/tree/v0.3.6), derived from:

| Component | Origin | License |
|---|---|---|
| Smooth core, platform | [fursonek/smooth](https://github.com/fursonek/smooth/tree/54532c464760170e32c128003fa35e560bff170e) | GPL-3.0-only |
| Smooth compose, motion, shapes | Same upstream revision | MIT OR Apache-2.0 |
| WinRust desktop and window-list code | [HuhDept/WinRust](https://github.com/HuhDept/WinRust/tree/6c141464bc0a1adb63ffa5019b7eaadcb4c51c10) | MIT OR Apache-2.0 |

The desktop preview and thumbnail sweep implementations were adapted for DesktopReveal. The WinRust subset contains only the desktop and window classification modules. Original license notices are preserved under their component directories. All other shared Smooth source is taken from the public RustShell source; no private profiles or unrelated shell configuration are included.

# Implementation plan

1. Inspect local package versions, installed applets, hardware, Wayland globals
   and D-Bus services. Cross-check against COSMIC Orbit and upstream source.
2. Build a Libcosmic settings application and a shared Rust library. Use native
   COSMIC Settings pages for functionality already provided by the desktop.
3. Add independently launched panel applets and direct, capability-gated
   controls. Implement a scoped backup preview and rollback for managed settings.
4. Exercise real filesystem and configuration changes with temporary XDG paths.
   Test the GUI against the local Wayland session and stage the DEB for package
   tests. Configure native AMD64 and ARM64 release jobs.

# Windows installer built with WiX 7

The Windows MSI ([ADR 0001](0001-windows-updates-through-msi-and-separate-updater.md)) is built with WiX 7 (`wix build`), no longer with WiX 3.14 through `cargo-wix`: WiX 3 is no longer maintained, and the released `cargo-wix` only drives WiX 3.

WiX is licensed under MS-RL, but its published binaries come under the [Open Source Maintenance Fee](https://wixtoolset.org/osmf/) EULA. The maintainer accepted it in December 2026. The fee is only owed by users who earn money with the software and have an annual gross revenue of at least US$10,000; under the current revenue conditions of the project it is not due.

## Considered Options

- **Stay on WiX 3.** No new terms and nothing to convert, but no more fixes for the tool nor for the custom actions it puts inside the MSI, which run with elevated rights.
- **Compile WiX ourselves.** The EULA does not apply to self-compiled binaries, but the CI would have to build and follow a large .NET and C++ code base.

## Consequences

- The version is pinned in `.config/dotnet-tools.json`; the Util, Firewall and UI extensions take the same one. Building the MSI needs a .NET SDK.
- The EULA is accepted on each command (`-acceptEula wix7`). A new major version of WiX asks for a new acceptance: read its terms before changing that flag.
- The fee becomes due if the project earns money beyond the threshold above: re-check it if that changes.

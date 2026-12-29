# Third-Party Notices

Rust Task Manager is proprietary software owned solely by **CSIR-SERC**
(see [LICENSE.md](LICENSE.md) and [EULA.md](EULA.md)). It is built with the
open-source components listed below, each of which remains licensed under its
own terms. Nothing in the CSIR-SERC licence restricts your rights under those
licences.

## Bundled fonts

| Component | Version | Licence |
| --- | --- | --- |
| Noto Sans (Regular, Medium, SemiBold, Bold) | 2018 Noto Project Authors | SIL Open Font License 1.1 |
| Noto Sans Mono (Regular, Medium) | 2018 Noto Project Authors | SIL Open Font License 1.1 |

The full font licence text is bundled at
[`crates/tm-ui/assets/fonts/OFL.txt`](crates/tm-ui/assets/fonts/OFL.txt).

## Rust components (Windows x64 build)

Generated from `cargo tree --target x86_64-pc-windows-msvc` for version 1.0.0 — 175 packages:

| Component | Version | Use | Licence |
| --- | --- | --- | --- |
| accesskit | 0.25.2 | runtime | MIT OR Apache-2.0 |
| accesskit_consumer | 0.39.3 | runtime | MIT OR Apache-2.0 |
| accesskit_windows | 0.35.3 | runtime | MIT OR Apache-2.0 |
| accesskit_winit | 0.34.3 | runtime | Apache-2.0 |
| adler2 | 2.0.1 | runtime | 0BSD OR MIT OR Apache-2.0 |
| ahash | 0.8.17 | runtime | MIT OR Apache-2.0 |
| allocator-api2 | 0.2.22 | runtime | MIT OR Apache-2.0 |
| arboard | 3.7.0 | runtime | MIT OR Apache-2.0 |
| arrayvec | 0.7.9 | runtime | MIT OR Apache-2.0 |
| ash | 0.38.0+1.3.281 | runtime | MIT OR Apache-2.0 |
| autocfg | 1.5.2 | runtime | Apache-2.0 OR MIT |
| bit-set | 0.10.0 | runtime | Apache-2.0 OR MIT |
| bit-vec | 0.9.1 | runtime | Apache-2.0 OR MIT |
| bitflags | 2.13.2 | runtime | MIT OR Apache-2.0 |
| bytemuck | 1.25.2 | runtime | Zlib OR Apache-2.0 OR MIT |
| bytemuck_derive | 1.12.1 | build (proc-macro) | Zlib OR Apache-2.0 OR MIT |
| byteorder-lite | 0.1.0 | runtime | Unlicense OR MIT |
| cfg_aliases | 0.2.2 | runtime | MIT |
| cfg-if | 1.0.5 | runtime | MIT OR Apache-2.0 |
| clipboard-win | 5.5.1 | runtime | BSL-1.0 |
| codespan-reporting | 0.13.1 | runtime | Apache-2.0 |
| color | 0.3.3 | runtime | Apache-2.0 OR MIT |
| crc32fast | 1.5.6 | runtime | MIT OR Apache-2.0 |
| cursor-icon | 1.2.0 | runtime | MIT OR Apache-2.0 OR Zlib |
| document-features | 0.2.12 | build (proc-macro) | MIT OR Apache-2.0 |
| dpi | 0.1.2 | runtime | Apache-2.0 AND MIT |
| ecolor | 0.38.1 | runtime | MIT OR Apache-2.0 |
| eframe | 0.38.1 | runtime | MIT OR Apache-2.0 |
| egui | 0.38.1 | runtime | MIT OR Apache-2.0 |
| egui-wgpu | 0.38.1 | runtime | MIT OR Apache-2.0 |
| egui-winit | 0.38.1 | runtime | MIT OR Apache-2.0 |
| either | 1.19.0 | runtime | MIT OR Apache-2.0 |
| emath | 0.38.1 | runtime | MIT OR Apache-2.0 |
| epaint | 0.38.1 | runtime | MIT OR Apache-2.0 |
| epaint_default_fonts | 0.38.1 | runtime | (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 |
| equivalent | 1.0.3 | runtime | Apache-2.0 OR MIT |
| error-code | 3.4.1 | runtime | BSL-1.0 |
| euclid | 0.22.14 | runtime | MIT OR Apache-2.0 |
| fdeflate | 0.3.7 | runtime | MIT OR Apache-2.0 |
| fearless_simd | 1.4.0 | runtime | Apache-2.0 OR MIT |
| fearless_simd_macros | 0.1.0 | build (proc-macro) | Apache-2.0 OR MIT |
| flate2 | 1.2.0 | runtime | MIT OR Apache-2.0 |
| foldhash | 0.2.0 | runtime | Zlib |
| font-types | 0.12.7 | runtime | MIT OR Apache-2.0 |
| gl_generator | 0.14.0 | runtime | Apache-2.0 |
| glow | 0.17.0 | runtime | MIT OR Apache-2.0 OR Zlib |
| glutin_wgl_sys | 0.6.1 | runtime | Apache-2.0 |
| gpu-allocator | 0.28.0 | runtime | MIT OR Apache-2.0 |
| guillotiere | 0.7.0 | runtime | MIT/Apache-2.0 |
| half | 2.7.1 | runtime | MIT OR Apache-2.0 |
| harfrust | 0.15.0 | runtime | MIT |
| hashbrown | 0.16.1 | runtime | MIT OR Apache-2.0 |
| hashbrown | 0.17.2 | runtime | MIT OR Apache-2.0 |
| image | 0.25.10 | runtime | MIT OR Apache-2.0 |
| indexmap | 2.15.0 | runtime | Apache-2.0 OR MIT |
| itertools | 0.15.0 | runtime | MIT OR Apache-2.0 |
| itoa | 1.0.19 | runtime | MIT OR Apache-2.0 |
| khronos_api | 3.1.0 | runtime | Apache-2.0 |
| khronos-egl | 6.0.0 | runtime | MIT/Apache-2.0 |
| kurbo | 0.13.2 | runtime | Apache-2.0 OR MIT |
| libc | 0.2.192 | runtime | MIT OR Apache-2.0 |
| libloading | 0.8.9 | runtime | ISC |
| libm | 0.2.16 | runtime | MIT |
| linebender_resource_handle | 0.1.1 | runtime | Apache-2.0 OR MIT |
| litrs | 1.1.0 | runtime | MIT OR Apache-2.0 |
| lock_api | 0.4.14 | runtime | MIT OR Apache-2.0 |
| log | 0.4.35 | runtime | MIT OR Apache-2.0 |
| memchr | 2.8.4 | runtime | Unlicense OR MIT |
| miniz_oxide | 0.8.9 | runtime | MIT OR Zlib OR Apache-2.0 |
| miniz_oxide | 0.9.1 | runtime | MIT OR Zlib OR Apache-2.0 |
| moxcms | 0.8.2 | runtime | BSD-3-Clause OR Apache-2.0 |
| naga | 30.0.2 | runtime | MIT OR Apache-2.0 |
| naga-types | 30.0.2 | runtime | MIT OR Apache-2.0 |
| nohash-hasher | 0.2.0 | runtime | Apache-2.0 OR MIT |
| num-traits | 0.2.19 | runtime | MIT OR Apache-2.0 |
| once_cell | 1.21.4 | runtime | MIT OR Apache-2.0 |
| ordered-float | 5.5.1 | runtime | MIT |
| parking_lot | 0.12.5 | runtime | MIT OR Apache-2.0 |
| parking_lot_core | 0.9.12 | runtime | MIT OR Apache-2.0 |
| peniko | 0.6.1 | runtime | Apache-2.0 OR MIT |
| pin-project-lite | 0.2.19 | runtime | Apache-2.0 OR MIT |
| png | 0.18.1 | runtime | MIT OR Apache-2.0 |
| pollster | 1.0.3 | runtime | MIT OR Apache-2.0 |
| polycool | 0.4.0 | runtime | MIT OR Apache-2.0 |
| presser | 0.3.1 | runtime | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.113 | runtime | MIT OR Apache-2.0 |
| profiling | 1.0.18 | runtime | MIT OR Apache-2.0 |
| pxfm | 0.2.5 | runtime | BSD-3-Clause OR Apache-2.0 |
| quote | 1.0.47 | runtime | MIT OR Apache-2.0 |
| range-alloc | 0.1.5 | runtime | MIT OR Apache-2.0 |
| raw-window-handle | 0.6.2 | runtime | MIT OR Apache-2.0 OR Zlib |
| read-fonts | 0.46.0 | runtime | MIT OR Apache-2.0 |
| renderdoc-sys | 1.1.0 | runtime | MIT OR Apache-2.0 |
| rustc-hash | 1.1.0 | runtime | Apache-2.0/MIT |
| rustc-hash | 2.1.5 | runtime | Apache-2.0 OR MIT |
| scopeguard | 1.2.0 | runtime | MIT OR Apache-2.0 |
| self_cell | 1.3.0 | runtime | Apache-2.0 OR GPL-2.0-only |
| serde | 1.0.230 | runtime | MIT OR Apache-2.0 |
| serde_core | 1.0.230 | runtime | MIT OR Apache-2.0 |
| serde_derive | 1.0.230 | build (proc-macro) | MIT OR Apache-2.0 |
| serde_json | 1.0.157 | runtime | MIT OR Apache-2.0 |
| serde_spanned | 1.1.3 | runtime | MIT OR Apache-2.0 |
| simd-adler32 | 0.3.10 | runtime | MIT |
| skrifa | 0.49.0 | runtime | MIT OR Apache-2.0 |
| smallvec | 1.16.7 | runtime | MIT OR Apache-2.0 |
| smol_str | 0.2.2 | runtime | MIT OR Apache-2.0 |
| spirv | 0.4.0+sdk-1.4.341.0 | runtime | Apache-2.0 |
| stable_deref_trait | 1.2.1 | runtime | MIT OR Apache-2.0 |
| static_assertions | 1.1.0 | runtime | MIT OR Apache-2.0 |
| syn | 2.0.119 | runtime | MIT OR Apache-2.0 |
| syn | 3.0.12 | runtime | MIT OR Apache-2.0 |
| synstructure | 0.14.0 | runtime | MIT |
| thiserror | 2.0.27 | runtime | MIT OR Apache-2.0 |
| thiserror-impl | 2.0.27 | build (proc-macro) | MIT OR Apache-2.0 |
| toml | 1.2.3+spec-1.1.0 | runtime | MIT OR Apache-2.0 |
| toml_datetime | 1.1.3+spec-1.1.0 | runtime | MIT OR Apache-2.0 |
| toml_parser | 1.1.7+spec-1.1.0 | runtime | MIT OR Apache-2.0 |
| tracing | 0.1.45 | runtime | MIT |
| tracing-core | 0.1.37 | runtime | MIT |
| type-map | 0.5.1 | runtime | MIT/Apache-2.0 |
| unicode-general-category | 1.1.0 | runtime | Apache-2.0 |
| unicode-ident | 1.0.27 | runtime | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-properties | 0.1.5 | runtime | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-segmentation | 1.14.0 | runtime | MIT OR Apache-2.0 |
| unicode-width | 0.2.3 | runtime | MIT OR Apache-2.0 |
| uuid | 1.30.0 | runtime | Apache-2.0 OR MIT |
| vello_common | 0.4.0 | runtime | Apache-2.0 OR MIT |
| vello_cpu | 0.4.0 | runtime | Apache-2.0 OR MIT |
| version_check | 0.9.5 | runtime | MIT/Apache-2.0 |
| web-time | 1.1.0 | runtime | MIT OR Apache-2.0 |
| wgpu | 30.0.2 | runtime | MIT OR Apache-2.0 |
| wgpu-core | 30.0.2 | runtime | MIT OR Apache-2.0 |
| wgpu-core-deps-windows-linux-android | 30.0.2 | runtime | MIT OR Apache-2.0 |
| wgpu-hal | 30.0.2 | runtime | MIT OR Apache-2.0 |
| wgpu-naga-bridge | 30.0.2 | runtime | MIT OR Apache-2.0 |
| wgpu-types | 30.0.2 | runtime | MIT OR Apache-2.0 |
| windows | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows | 0.62.2 | runtime | MIT OR Apache-2.0 |
| windows_x86_64_msvc | 0.52.6 | runtime | MIT OR Apache-2.0 |
| windows-collections | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows-collections | 0.3.2 | runtime | MIT OR Apache-2.0 |
| windows-core | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows-core | 0.62.2 | runtime | MIT OR Apache-2.0 |
| windows-future | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows-future | 0.3.2 | runtime | MIT OR Apache-2.0 |
| windows-implement | 0.101.0 | build (proc-macro) | MIT OR Apache-2.0 |
| windows-implement | 0.60.2 | build (proc-macro) | MIT OR Apache-2.0 |
| windows-interface | 0.101.0 | build (proc-macro) | MIT OR Apache-2.0 |
| windows-interface | 0.59.3 | build (proc-macro) | MIT OR Apache-2.0 |
| windows-link | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows-link | 0.2.1 | runtime | MIT OR Apache-2.0 |
| windows-numerics | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows-numerics | 0.3.1 | runtime | MIT OR Apache-2.0 |
| windows-reference | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows-result | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows-result | 0.4.1 | runtime | MIT OR Apache-2.0 |
| windows-strings | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows-strings | 0.5.1 | runtime | MIT OR Apache-2.0 |
| windows-sys | 0.52.0 | runtime | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | runtime | MIT OR Apache-2.0 |
| windows-targets | 0.52.6 | runtime | MIT OR Apache-2.0 |
| windows-threading | 0.101.0 | runtime | MIT OR Apache-2.0 |
| windows-threading | 0.2.1 | runtime | MIT OR Apache-2.0 |
| windows-time | 0.101.0 | runtime | MIT OR Apache-2.0 |
| winit | 0.30.13 | runtime | Apache-2.0 |
| winnow | 1.0.5 | runtime | MIT |
| winresource | 0.1.34 | runtime | MIT |
| xml-rs | 0.8.29 | runtime | MIT |
| yoke | 0.8.4 | runtime | Unicode-3.0 |
| yoke-derive | 0.8.4 | build (proc-macro) | Unicode-3.0 |
| zerocopy | 0.8.66 | runtime | BSD-2-Clause OR Apache-2.0 OR MIT |
| zerocopy-derive | 0.8.66 | build (proc-macro) | BSD-2-Clause OR Apache-2.0 OR MIT |
| zerofrom | 0.1.8 | runtime | Unicode-3.0 |
| zerofrom-derive | 0.1.8 | build (proc-macro) | Unicode-3.0 |
| zmij | 1.0.23 | runtime | MIT |

The full text of each licence is available from the respective package
(crates.io / the upstream repository).

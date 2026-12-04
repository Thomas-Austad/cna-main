# Locked Rust dependency notices

The Rust clock crate is private, project-authored code. The locked registry packages below are dependencies resolved by `engine/Cargo.lock`; their source is not vendored. The active build graph contains all 11 listed packages. `serde_derive`, `proc-macro2`, `quote`, `syn` and `unicode-ident` are compile-time derive dependencies. License identifiers are package metadata, not legal clearance.

| Crate | Version | Declared license | Cargo.lock checksum | Retained package notice files |
|---|---:|---|---|---|
| itoa | 1.0.19 | MIT OR Apache-2.0 | 3bd1574e617a9a6c1f8f8181bd7e841e1f20e4277607ef28945765188d6284d4 | `engine/licenses/itoa-1.0.19/LICENSE-APACHE`, `engine/licenses/itoa-1.0.19/LICENSE-MIT` |
| memchr | 2.8.3 | Unlicense OR MIT | cf8baf1c55e62ffcace7a9f06f4bd9cd3f0c4beb022d3b367256b91b87513d98 | `engine/licenses/memchr-2.8.3/COPYING`, `engine/licenses/memchr-2.8.3/LICENSE-MIT`, `engine/licenses/memchr-2.8.3/UNLICENSE` |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | 985e7ec9bb745e6ce6535b544d84d6cd6f7ad8bd711c398938ae983b91a766d9 | `engine/licenses/proc-macro2-1.0.107/LICENSE-APACHE`, `engine/licenses/proc-macro2-1.0.107/LICENSE-MIT` |
| quote | 1.0.47 | MIT OR Apache-2.0 | 1fbf4db142a473a8d80c26bbf18454ed458bf8d26c8219c331daecfdbd079001 | `engine/licenses/quote-1.0.47/LICENSE-APACHE`, `engine/licenses/quote-1.0.47/LICENSE-MIT` |
| serde | 1.0.229 | MIT OR Apache-2.0 | 4148590afebada386688f18773da617792bf2ef03ffc1e4cbd2b1d45b023e0ba | `engine/licenses/serde-1.0.229/LICENSE-APACHE`, `engine/licenses/serde-1.0.229/LICENSE-MIT` |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | 67dca2c9c51e58a4791a4b1ed58308b39c64224d349a935ab5039aa360942a48 | `engine/licenses/serde_core-1.0.229/LICENSE-APACHE`, `engine/licenses/serde_core-1.0.229/LICENSE-MIT` |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | e7a5d71263a5a7d47b41f6b3f06ba276f10cc18b0931f1799f710578e2309348 | `engine/licenses/serde_derive-1.0.229/LICENSE-APACHE`, `engine/licenses/serde_derive-1.0.229/LICENSE-MIT` |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | e7e9cc8b1b85264074fbcc02a88680c4096b1e47df8f739dceb03bf482f04bd6 | `engine/licenses/serde_json-1.0.154/LICENSE-APACHE`, `engine/licenses/serde_json-1.0.154/LICENSE-MIT` |
| syn | 3.0.10 | MIT OR Apache-2.0 | 4ae9ccbea3a7b0b09443036490c8f34a8b1b760fd345e5c0dae0aac718faea79 | `engine/licenses/syn-3.0.10/LICENSE-APACHE`, `engine/licenses/syn-3.0.10/LICENSE-MIT` |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | a2c754d6c33795a1c324727428e5a7dedb5b06195f9890bdbcba760d3e246563 | `engine/licenses/unicode-ident-1.0.27/LICENSE-APACHE`, `engine/licenses/unicode-ident-1.0.27/LICENSE-MIT`, `engine/licenses/unicode-ident-1.0.27/LICENSE-UNICODE` |
| zmij | 1.0.23 | MIT | 29666d0abbfad1e3dc4dcf6144730dd3a3ab225bbbdac83319345b1b44ccfc1b | `engine/licenses/zmij-1.0.23/LICENSE-MIT` |

Package license texts and notices were copied byte-for-byte from the exact crates.io registry source archives resolved in the isolated `/tmp` Cargo cache. The lockfile checksums bind the source archives. Human rights/title and distribution review remains required before any external release.

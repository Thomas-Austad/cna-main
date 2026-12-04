# Locked Rust dependency notices

The Rust engine contains project-authored code. The locked registry packages below are resolved by `engine/Cargo.lock`; their source is not vendored. The lock contains 21 registry packages, including target-specific platform packages and compile-time derive dependencies. License identifiers are package metadata, not legal clearance.

| Crate | Version | Declared license | Cargo.lock checksum | Retained package notice files |
|---|---:|---|---|---|
| block-buffer | 0.12.1 | MIT OR Apache-2.0 | d2f6c7dbe95a6ed67ad9f18e57daf93a2f034c524b99fd2b76d18fdfeb6660aa | `engine/licenses/block-buffer-0.12.1/LICENSE-APACHE`, `engine/licenses/block-buffer-0.12.1/LICENSE-MIT` |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | 4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600 | `engine/licenses/cfg-if-1.0.5/LICENSE-APACHE`, `engine/licenses/cfg-if-1.0.5/LICENSE-MIT` |
| const-oid | 0.10.3 | Apache-2.0 OR MIT | be95d4a884358a21a199689323c29e9256b4a1b315e22f183d155422041d3a9a | `engine/licenses/const-oid-0.10.3/LICENSE-APACHE`, `engine/licenses/const-oid-0.10.3/LICENSE-MIT` |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 | 5ca28b0ae3115b884660db4118d803791fd6756b6e88f39c0f3f7859060d7566 | `engine/licenses/cpufeatures-0.3.1/LICENSE-APACHE`, `engine/licenses/cpufeatures-0.3.1/LICENSE-MIT` |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 | ce6e4c961d6cd6c9a86db418387425e8bdeaf05b3c8bc1411e6dca4c252f1453 | `engine/licenses/crypto-common-0.2.2/LICENSE-APACHE`, `engine/licenses/crypto-common-0.2.2/LICENSE-MIT` |
| digest | 0.11.3 | MIT OR Apache-2.0 | f1dd6dbb5841937940781866fa1281a1ff7bd3bf827091440879f9994983d5c2 | `engine/licenses/digest-0.11.3/LICENSE-APACHE`, `engine/licenses/digest-0.11.3/LICENSE-MIT` |
| hybrid-array | 0.4.15 | MIT OR Apache-2.0 | 27f864f10dfb56725ce5ce5472bc52252c8f93a4ab86327122cebf62c5f59a17 | `engine/licenses/hybrid-array-0.4.15/LICENSE-APACHE`, `engine/licenses/hybrid-array-0.4.15/LICENSE-MIT` |
| itoa | 1.0.19 | MIT OR Apache-2.0 | 3bd1574e617a9a6c1f8f8181bd7e841e1f20e4277607ef28945765188d6284d4 | `engine/licenses/itoa-1.0.19/LICENSE-APACHE`, `engine/licenses/itoa-1.0.19/LICENSE-MIT` |
| libc | 0.2.191 | MIT OR Apache-2.0 | 65cd87c9a6d60536580b316ad985726104730a5151c99845f2490428ef91240a | `engine/licenses/libc-0.2.191/LICENSE-APACHE`, `engine/licenses/libc-0.2.191/LICENSE-MIT` |
| memchr | 2.8.3 | Unlicense OR MIT | cf8baf1c55e62ffcace7a9f06f4bd9cd3f0c4beb022d3b367256b91b87513d98 | `engine/licenses/memchr-2.8.3/COPYING`, `engine/licenses/memchr-2.8.3/LICENSE-MIT`, `engine/licenses/memchr-2.8.3/UNLICENSE` |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | 985e7ec9bb745e6ce6535b544d84d6cd6f7ad8bd711c398938ae983b91a766d9 | `engine/licenses/proc-macro2-1.0.107/LICENSE-APACHE`, `engine/licenses/proc-macro2-1.0.107/LICENSE-MIT` |
| quote | 1.0.47 | MIT OR Apache-2.0 | 1fbf4db142a473a8d80c26bbf18454ed458bf8d26c8219c331daecfdbd079001 | `engine/licenses/quote-1.0.47/LICENSE-APACHE`, `engine/licenses/quote-1.0.47/LICENSE-MIT` |
| serde | 1.0.229 | MIT OR Apache-2.0 | 4148590afebada386688f18773da617792bf2ef03ffc1e4cbd2b1d45b023e0ba | `engine/licenses/serde-1.0.229/LICENSE-APACHE`, `engine/licenses/serde-1.0.229/LICENSE-MIT` |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | 67dca2c9c51e58a4791a4b1ed58308b39c64224d349a935ab5039aa360942a48 | `engine/licenses/serde_core-1.0.229/LICENSE-APACHE`, `engine/licenses/serde_core-1.0.229/LICENSE-MIT` |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | e7a5d71263a5a7d47b41f6b3f06ba276f10cc18b0931f1799f710578e2309348 | `engine/licenses/serde_derive-1.0.229/LICENSE-APACHE`, `engine/licenses/serde_derive-1.0.229/LICENSE-MIT` |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | e7e9cc8b1b85264074fbcc02a88680c4096b1e47df8f739dceb03bf482f04bd6 | `engine/licenses/serde_json-1.0.154/LICENSE-APACHE`, `engine/licenses/serde_json-1.0.154/LICENSE-MIT` |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | 820083d430c52864bf834423fc988cbcf61685d6f9d22a765a64e3f6cfe3521c | `engine/licenses/sha2-0.11.3/LICENSE-APACHE`, `engine/licenses/sha2-0.11.3/LICENSE-MIT` |
| syn | 3.0.10 | MIT OR Apache-2.0 | 4ae9ccbea3a7b0b09443036490c8f34a8b1b760fd345e5c0dae0aac718faea79 | `engine/licenses/syn-3.0.10/LICENSE-APACHE`, `engine/licenses/syn-3.0.10/LICENSE-MIT` |
| typenum | 1.20.1 | MIT OR Apache-2.0 | b6f5e870be6c3b371b77fe0ee0bafb859fa4964b4404c27de1d380043c4dda20 | `engine/licenses/typenum-1.20.1/LICENSE`, `engine/licenses/typenum-1.20.1/LICENSE-APACHE`, `engine/licenses/typenum-1.20.1/LICENSE-MIT` |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | a2c754d6c33795a1c324727428e5a7dedb5b06195f9890bdbcba760d3e246563 | `engine/licenses/unicode-ident-1.0.27/LICENSE-APACHE`, `engine/licenses/unicode-ident-1.0.27/LICENSE-MIT`, `engine/licenses/unicode-ident-1.0.27/LICENSE-UNICODE` |
| zmij | 1.0.23 | MIT | 29666d0abbfad1e3dc4dcf6144730dd3a3ab225bbbdac83319345b1b44ccfc1b | `engine/licenses/zmij-1.0.23/LICENSE-MIT` |

Package license texts and notices were copied byte-for-byte from the exact crates.io registry source archives resolved in the isolated `/tmp` Cargo cache. The lockfile checksums bind the source archives. Human rights/title and distribution review remains required before any external release.

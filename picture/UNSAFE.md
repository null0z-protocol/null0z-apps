# Where `unsafe` stands under the program for pictures

This program and the coin's crates have none. A stranger's file reaches the crates below, so a fault that lets a file run code
would lie in the parts named here, in Rust's own library or in the compiler. Read from the sources of the versions in `Cargo.lock`,
2026-12-28; a version that changes is read again:

```sh
grep -rn '\bunsafe\b' ~/.cargo/registry/src/*/<crate>-<version>/src
```

## The readers of pictures

| Crate | `unsafe` | A picture reaches it |
|---|---|---|
| `png` 0.17.16, `fdeflate` 0.3.7, `miniz_oxide` 0.8.9 and 0.9.1, `adler2` 2.0.1 | forbidden in the crate | |
| `zune-jpeg` 0.4.21 | in the parts for x86 and ARM, which are switched off; without them it is forbidden in the crate | |
| `image-webp` 0.2.5, `byteorder-lite` 0.1.0 | forbidden in the crate | |
| `zune-core` 0.4.12, `quick-error` 2.0.1, `cfg-if` 1.0.5 | none | |
| **`crc32fast` 1.5.6** | `src/specialized/pclmulqdq.rs` (x86-64), `aarch64.rs` (arm64): the check of a block with the processor's own instructions. It loads 16, 32 or 64 bytes at a time, each time through a slice of that length, whose bounds Rust checks | **yes:** every part of a PNG |
| **`simd-adler32` 0.3.10** | `src/imp/sse2.rs`, `ssse3.rs`, `avx2.rs`, `avx512.rs` (x86-64), `neon.rs` (arm64): the sum over unpacked bytes, 32 or 64 at a time, each time out of a slice of that length (`chunks_exact`) | **yes:** the end of a PNG's pixels |
| `bitflags` 1.3.2 | one function that takes any number as flags, `from_bits_unchecked` | no: `png` does not call it |
| `flate2` 1.1.11 | `src/mem.rs`, `src/ffi`: for the C libraries, which are not built, and for writing into the spare room of a buffer | no: `png` packs with it, and this program writes a PNG in its tests alone |

A JPEG and a WebP reach none.

## The name of a file

Each file is hashed before it is opened, so its bytes reach these too, whatever they are.

| Crate | `unsafe` |
|---|---|
| `cshake` 0.2.1, `digest` 0.11.3 | forbidden in the crate |
| **`sponge-cursor` 0.1.0** | `src/lib.rs`: a place in the block, which its type keeps below the block's length; `src/u64_le_utils.rs`: the state of 25 numbers seen as bytes |
| **`keccak` 0.2.2** | none that runs on x86-64. On arm64 `src/backends/aarch64_sha3.rs`, the permutation with the processor's SHA-3 instructions: it sees the state, never a file's length |
| `cpufeatures` 0.3.1, `libc` 0.2.191 | arm64 alone: asks the system once what the processor can do. No byte of a file |

## The rest of what is linked

`nft` stands on the coin's `login`, `rpc` and `tx`, and `tx` on its signatures and encryption (`libcrux-*`, `slh-dsa`, `aes-gcm` and what they
stand on), which have `unsafe`. This program calls none of it: of `login` it uses the reading of hexadecimal and of an address,
of `tx` one number, and of `rpc` the reading of JSON, which is the coin's own and has none.

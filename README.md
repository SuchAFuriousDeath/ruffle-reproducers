# ruffle-reproducers

Small programs that reproduce panics and bugs in [Ruffle](https://github.com/ruffle-rs/ruffle).

Each reproducer is a crate in this workspace. Most of them depend on the affected Ruffle crate twice, once at a commit with the bug and once with the fix, so a single run shows both:

```sh
cargo run --release -p <reproducer>
```

The first build fetches the Ruffle repository, which takes a while.

| Reproducer | Bug | Fix |
|---|---|---|
| [`wstr-with-buf-double-free`](wstr-with-buf-double-free/src/main.rs) | `WString::with_buf` frees the buffer twice when a string grows past `WStr::MAX_LEN` | [ruffle#25546](https://github.com/ruffle-rs/ruffle/pull/25546) |

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option, like Ruffle itself.

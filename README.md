# Linux System Monitor

[MIT License](LICENSE) · Türkçe / English

Linux üzerinde CPU kullanımını, RAM'i, kök diskini ve bellekte en çok yer kaplayan beş süreci terminalde gösterir. Rust ve Cargo gerekir. İlk örnek yaklaşık bir saniyede gelir.

Run from a Linux terminal with Rust and Cargo. No external crates are required. Press Ctrl+C to stop the watch mode.

```sh
cargo run --offline
cargo run --offline -- --watch
```

CPU uses deltas from `/proc/stat` and treats I/O wait as idle. RAM uses MemTotal minus MemAvailable. The `ps` RSS column is in KiB. Root filesystem usage comes from `df`. NVIDIA metrics are optional and use `nvidia-smi`.

GPU verisi yoksa diğer ölçümler devam eder. Kapsayıcı ortamında ölçümler, bağlı olan `/proc` görünümüne bağlıdır.

## Testler / Tests

Önce `cargo build --offline` çalıştır. / Build the debug binary first.

```sh
bash test-monitor.sh
```

## JSONL kayıtları / JSONL samples

~~~sh
cargo run --offline -- --json 5 > samples.jsonl
~~~

Her saniye bir satır üretir. 1–3600 ölçüm seçilebilir. Sayaçlar sıfırlanırsa CPU değeri null olur.

The JSON mode only reads CPU and memory counters and skips external tools. Memory is in KiB. A missing CPU delta produces null. Use cargo test --offline to exercise the parser and delta checks.

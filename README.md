# evosim

Lizards that learn to climb, by natural selection alone.

![A lizard climbing the trunk](docs/climb.png)

```bash
cargo run --release -- run      # evolve
cargo run --release -- watch    # watch the best one
```

Add `--live` to `watch` to follow a run in progress. You need [Rust](https://rustup.rs).

![The same lizard, with its bones and muscles](docs/xray.png)

**←** **→** generation · **↑** **↓** speed · **X** x-ray · **Space** pause · **R** restart

---

Inspired by [Code BH's video](https://www.youtube.com/watch?v=PiWgzThhF9M).
[MIT](LICENSE) licence. Font: [Geist](crates/evosim-renderer/font/OFL.txt).

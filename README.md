# evosim

Lizards that learn to climb and to dodge falling branches, by natural selection alone.

![A lizard climbing the trunk](docs/climb.png)

```bash
cargo run --release -- run --gpu    # evolve
cargo run --release -- watch        # watch the best one
```

Add `--live` to `watch` to follow a run in progress. Without a graphics card, leave out
`--gpu`: it works, only much slower. You need [Rust](https://rustup.rs).

![The same lizard, with its bones and muscles](docs/xray.png)

**←** **→** generation · **↑** **↓** speed · **X** x-ray · **Space** pause · **R** restart

---

Inspired by [Code BH's video](https://www.youtube.com/watch?v=PiWgzThhF9M).
[MIT](LICENSE) licence. Font: [Geist](crates/evosim-renderer/font/OFL.txt).

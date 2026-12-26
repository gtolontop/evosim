# evosim

Lizards that learn to climb, by natural selection alone. Their feet slip on the
pale wood: a tiny brain sees it coming, and new trees keep them on their toes.

![A lizard climbing the trunk](docs/climb.png)

```bash
cargo run --release -- run      # evolve
cargo run --release -- watch    # watch the best one
```

Add `--live` to `watch` to follow a run in progress, and `--resume` to `run` to carry
on with a stopped one. With a good graphics card, `--gpu --trees 30` is far faster and
learns better. You need [Rust](https://rustup.rs).

![The same lizard, with its bones and muscles](docs/xray.png)

**←** **→** generation · **↑** **↓** speed · **X** x-ray · **Space** pause · **R** restart

---

Inspired by [Code BH's video](https://www.youtube.com/watch?v=PiWgzThhF9M).
[MIT](LICENSE) licence. Font: [Geist](crates/evosim-renderer/font/OFL.txt).

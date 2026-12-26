# evosim

Lizards that learn to climb a tree, by natural selection alone. Written in Rust.

![A lizard of generation 200 climbing the trunk](docs/climb.png)

Nobody tells them how. A thousand random lizards get ten seconds each. The
better half survives, each survivor has one slightly mutated child, and it
starts again. The first ones mostly fall. After 200 generations, the best one
climbs about 25 m.

| Generation | Best climb | Median climb |
|-----------:|-----------:|-------------:|
|          0 |      2.0 m |       -5.1 m |
|         20 |      5.4 m |        3.7 m |
|        100 |     16.3 m |       14.6 m |
|        200 |     25.2 m |       24.0 m |

*Default settings, seed 1.*

## Try it

You need [Rust](https://rustup.rs). The first build takes a few minutes, because
of the Bevy engine.

```bash
cargo run --release -- run      # evolve 200 generations
cargo run --release -- watch    # watch the best one climb
```

Survivors keep their score, so only the newborns are simulated. That still makes
500 lives per generation: expect a minute or two for the whole run.

In the window:

| Key          | Action                             |
|--------------|------------------------------------|
| Left / Right | previous or next generation        |
| Up / Down    | faster or slower                   |
| X            | show the bones and muscles         |
| Space        | pause                              |
| R            | restart the climb                  |

![The same lizard with its bones and muscles](docs/xray.png)

Bones are cream, muscles are pink and turn red as they work. Yellow toes hold on
to the bark.

## Other commands

```bash
evosim inspect                  # progress, generation by generation
evosim inspect --best           # body of the best lizard
evosim init                     # write config.toml, to change the settings
evosim run --config config.toml --output other-run
evosim watch --generation 20 --xray
evosim watch --at 4 --screenshot lizard.png
```

`evosim` is the program built in `target/release`. Add
`--no-default-features` to the build to leave out the window and Bevy.

## How it works

**The body.** Every lizard has the same skeleton: a spine, shoulders, hips and
four jointed legs. Its 65 genes set the bone lengths, the strength of eight
muscle groups, the speed of its internal clock, and four poses it goes through
in a loop. A pose also says which feet hold on to the bark.

**The physics.** Bones are rigid. Their velocities are corrected several times
per step, *before* they can stretch, because an elastic arm cannot pull a body
up. Muscles only apply torques between two bones, so a lizard that holds on to
nothing can only fall.

**The score.** Height reached, minus a price for the energy spent and the
muscle carried. Between two lizards that climb as high, the thriftier one wins.

The code is split in four crates:

| Crate             | Role                                      |
|-------------------|-------------------------------------------|
| `evosim-core`     | body, muscles and physics, no graphics    |
| `evosim-genetics` | genomes, mutations and selection          |
| `evosim-renderer` | the jungle window, made with Bevy         |
| `evosim-cli`      | the `evosim` command                      |

`cargo test --release` runs the tests.

## Credits

Inspired by Code BH's video
[J'ai codé l'évolution de créatures qui grimpent](https://www.youtube.com/watch?v=PiWgzThhF9M).
The code and the drawings here are original.

## License

[MIT](LICENSE)

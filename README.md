# vetoriza

**English** · [Português](README.pt-BR.md)

Turns logos and icons (PNG, JPG, WebP) into faithful SVGs with few points, in batches.
Written in Rust. No paid AI, no external service: everything runs on your machine.

![Original, vector and points](docs/demo/demo.png)

*Source image, generated vector, and its 28 points.*

## Install

You need [Rust](https://rustup.rs).

    git clone https://github.com/ACalebe/vetoriza
    cd vetoriza
    cargo install --path .

## Use

    vetoriza folder/ -o vectors/            # batch; open vectors/comparativo.html to review
    vetoriza logo.png -o vectors/ --sem-fundo   # transparent background
    vetoriza julgar original.png x.svg      # score any SVG against an image
    vetoriza --help                         # all options (in Portuguese for now)

Every vector is rendered and compared with the source image. `ok` means it passed; `REVISAR` means take a look.

## Where it stands

Measured on official SVG logos that were not used to tune the engine:

| Input | Result |
|---|---|
| Clean PNG | 251 of 273 approved |
| JPG | 60 of 68 good |
| Small image (about 260 px) | 55 of 68 good |
| PNG with linear gradient | 17 of 20 approved |

On clean PNGs the point count is close to the official SVG's.
JPG and small-image damage is simulated; we still need more real-world files.

## What is missing

- Radial gradients (they become color bands today) and gradients in JPG.
- Small images: a vector can be approved and still show flaws when enlarged.
- Lines around 1 px wide.
- Exact symmetry.

Photos and textures are out of scope.

## Contribute

The easiest way to help is to open an issue with a logo that came out badly.
For code, see [CONTRIBUTING](CONTRIBUTING.md). English and Portuguese are both welcome.

There is also a [Claude Code](https://claude.com/claude-code) skill in `skill/vetorizar` (in Portuguese).

## License

[MIT](LICENSE)

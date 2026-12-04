# yargs-guru

**Yargs-style command-line argument parsing for Rust** — positional arguments, options with short/long aliases, boolean flags with implicit values and `--no-` negation, defaults, typed numbers, `--` terminator, usage text and subcommand routing. Zero dependencies.

## Install

```toml
[dependencies]
yargs-guru = "0.1"
```

## Parse

```rust,ignore
use yargs_guru::Parser;

let parser = Parser::new()
    .script_name("app")
    .describe("port", "TCP port to listen on")
    .number("port")
    .default("port", "8080")
    .boolean("verbose")
    .demand(1);

let matches = parser.parse(std::env::args().collect())?;
assert!(matches.flag("verbose"));
```

## What is covered

- Value options, `number` options with validation, boolean flags with `--no-` negation.
- Short/long aliases; options auto-created by `alias`/`default`/`describe` regardless of declaration order.
- Inline values (`--level=3`), negative numbers as values, `--` terminator for raw positionals.
- `demand` count for positionals; typed errors (`MissingValue`, `NotANumber`, `UnknownOption`, `MissingPositional`).
- Subcommand routing via `command` + `route`; generated or overridden usage text.

## License

MIT OR Apache-2.0

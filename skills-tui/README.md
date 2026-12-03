# skills-tui

A terminal browser for Claude Skills. It lists every skill it finds, shows each one's name,
version, source and description, and installs the one you pick into Claude Code or writes a zip
for Claude Desktop. Built with Rust and Ratatui.

## What it does

- **Finds skills** in a local directory (any folder whose subfolders hold a `SKILL.md`) and in git
  feeds. With no `feeds.json`, the feeds are the seven claude-skills group repositories, fetched on
  the first run into `.skill-cache/`.
- **Installs to Claude Code** in `~/.claude/skills/<skill>/`, or `$CLAUDE_CONFIG_DIR/skills/` when
  that is set. Installing again replaces the earlier copy whole. Start a new Claude Code session to
  load it.
- **Prepares for Claude Desktop** by writing `<skill>.zip` to your Downloads folder. Upload it
  under Settings, Capabilities, Skills. Claude Desktop has no folder it reads skills from, so the
  upload is yours to do.
- **Zips a skill** into `./downloads/`. Every zip holds `<skill>/...`, sorted, with a fixed
  timestamp, so the same skill gives the same bytes. Symlinks are left out rather than followed.
- **Filters** as you type, ignoring case, across name, description and source.

## Build and run

```bash
cd skills-tui
cargo build --release
./target/release/skills-tui [SKILLS_PATH]
```

The repository's `mise.toml` pins stable Rust, so `mise install` gets you the toolchain. Without
mise, any recent stable Rust from [rustup.rs](https://rustup.rs/) builds it.

```bash
skills-tui                         # current directory plus the configured feeds
skills-tui ~/.claude/skills        # browse what you already have
skills-tui --update-feeds          # pull every feed first
skills-tui --feeds-config my.json  # use another feeds file
skills-tui --help
```

## Keys

| Key | Action |
|-----|--------|
| `↑` / `↓` or `k` / `j` | Move through the list |
| `i` | Install the skill into Claude Code |
| `d` | Write a zip to Downloads for Claude Desktop |
| `z` | Write a zip to `./downloads/` |
| `f` or `/` | Type a filter. `Enter` keeps it, `Esc` clears it |
| `u` | Pull every feed |
| `q` or `Ctrl+C` | Quit |

## Feeds

`feeds.json` lists git repositories to read skills from. Skills are found at the root of each
repository and in its `skills/` folder.

```json
{
  "feeds": [
    { "name": "local", "url": "", "enabled": true, "description": "Local skills directory" },
    {
      "name": "claude-skills-api",
      "url": "https://github.com/markpitt/claude-skills-api.git",
      "enabled": true,
      "description": "API skills"
    }
  ],
  "cache_dir": ".skill-cache"
}
```

A feed's name becomes a folder under the cache, so it must be lowercase letters, digits, `-` and
`_`. Its URL goes to `git clone`, so it must start with `https://`, `ssh://` or `git@`. Anything
else is refused before git runs, and git is called with the `ext` transport switched off and `--`
before the URL. `scripts/skill_feeds.py` reads the same file without the TUI, and
`skill_feeds.py update --import` copies every feed's skills into `~/.claude/skills`.

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

```
skills-tui/
├── src/
│   ├── main.rs         # CLI arguments and the event loop
│   ├── lib.rs          # Library exports
│   ├── skill.rs        # Discovery and SKILL.md frontmatter
│   ├── feed.rs         # Feeds config, validation, git clone and pull
│   ├── install.rs      # Claude Code install, Claude Desktop zip
│   ├── zip_handler.rs  # Reproducible skill zips
│   └── ui.rs           # Ratatui layout, list state and filter
└── tests/              # Discovery, install and zip tests
```

Main dependencies: ratatui 0.30, crossterm 0.29, serde-saphyr 2.2 (YAML, pure Rust), zip 9.9
(deflate only), walkdir, directories 6, anyhow and thiserror.

## Licence

Apache-2.0, like the rest of claude-skills. See [LICENSE](../LICENSE) and [NOTICE](../NOTICE).

# Ash of Bells

A real-time 2D action RPG drawn in text, for playing in your terminal while Claude Code works. It has one long
room, two Bell Wardens and a boss. A side panel shows your Claude Code chats, and a banner tells you when Claude is done.

![The boss fight](preview/gameplay.gif)

## Play

1. Install Rust from https://rustup.rs if you don't have it.
2. Open Terminal, Ghostty, kitty or iTerm2 and make it full screen.
3. Download this repository, and in its folder run `cargo install --path . --locked` once.
4. Type `bells` in any folder to play.

Run `bells --pure` to use keyboard characters only, with no block pixels.

| Key | Action |
| --- | --- |
| A / D or arrows | Move |
| Space, W or Up | Jump (hold for higher) |
| J | Strike, up to three in a row |
| K | Parry, just before a hit lands |
| L | Slide through attacks |
| I | Scripture bolt, costs fervour |
| F | Drink a flask |
| E | Execute a stunned, weakened enemy; kneel at the shrine |
| Tab | Show or hide your Claude Code chats |
| 1 to 9 | Pick a chat to read in the panel |
| P / Q | Pause / quit |
| T | Show frame rate and data rate |

Orange attacks can be parried. Red ones can't: move away, then jump the shockwave.

The game lowers its colour detail by itself when a terminal is slow. Before macOS 26, Apple's Terminal
shows 256 colours. `bells --bench speed.txt` measures real speed in the current terminal.

If the picture is still slow, make the font larger (Cmd and +). Fewer characters draw faster.

`bells --boss` starts at the boss's door. His orange punches and thrown eyes can be parried, and parried
eyes fly back at him.

## Claude Code chats

![The side panel, with made-up chats](preview/chats.png)

Press Tab to open the panel. It lists the nine newest Claude Code chats on this computer, says which are working,
need you, or are waiting for your next message, and shows the latest messages of the one you pick. When a chat
finishes or asks you something, a banner appears and the terminal bell rings once, even if the panel is closed.

- It only reads. The game never sends messages, changes chats or uploads anything. You answer in Claude Code as usual.
- It reads the chat files in `~/.claude/projects` (or `CLAUDE_CONFIG_DIR`) and runs `claude agents --json` every few seconds.
- Chats that run in the cloud aren't stored on your computer, so they don't appear. Project chats that run on your computer do.
- The format of the chat files is internal to Claude Code, so a new version can break titles or messages until the game is updated.
- The panel shows real chat text. Close it, or run `bells --no-chats`, before you share your screen.

## Code

- `src/gfx.rs`: drawing, lighting, and turning pixels into characters
- `src/world.rs`: the cathedral
- `src/actors.rs`: jointed figures and poses
- `src/game.rs`: rules, combat, screen layout
- `src/keys.rs`: key holding in Apple's Terminal
- `src/game/boss.rs`: Clawd, the Clenched One
- `src/chats.rs`: the Claude Code panel and alerts
- `src/main.rs`: terminal, keys, main loop, and a scripted test mode

Run the tests with `cargo test`.

## Licence

The code is under the [MIT licence](LICENSE). The character shapes in `src/glyphs.rs` were measured from JetBrains Mono.

This is a fan-made game. It is not affiliated with or endorsed by Anthropic. Claude, Claude Code and the Clawd
character belong to Anthropic and are not covered by the MIT licence.

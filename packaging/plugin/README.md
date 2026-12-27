# phonedriver plugin

Give an agent a connected Android or iOS device and a task. The MCP server provides `snapshot`, `screen`, `act` and `devices`. The agent needs shell access to the CLI for input.

Run `phonedriver init --skill` to put the skill in the folder each agent reads a person's own skills from. An agent that drives the `phonedriver` command line with no MCP server needs it. An agent that uses these four tools does not.

## Prepare the executable

Install a trusted build of phonedriver on the machine running the agent. Both the agent's shell and its MCP client must find the same executable on `PATH`. This plugin does not install a binary or start a download.

From a source checkout with a debug build, start the client from this shell:

```sh
export PATH="$PWD/target/debug:$PATH"
phonedriver snapshot --help
phonedriver screen capture --help
phonedriver screen resolve --help
```

All three commands must succeed. If `screen` is unknown and the CLI suggests `screenshot`, you have a different command set. Check the executable path even if `phonedriver --version` says 0.2.1. For a desktop client, configure its launch environment as well.

## Load the folder

Use one client below. Do not also register a second phonedriver MCP server.

- **Claude Code:** From the checkout, run `claude --plugin-dir "$PWD/packaging/plugin"`.
- **Codex:** Add the plugin directory through a local marketplace. Its manifest is `.codex-plugin/plugin.json`. Keep the entire folder together, including `.mcp.json`.
- **Cursor:** Copy the whole directory to `~/.cursor/plugins/local/phonedriver` and restart Cursor. The Cursor manifest uses `mcp.json` at the plugin root.

## Verify the connection

1. Check that the client lists one MCP server with `snapshot`, `screen`, `act` and `devices`.
2. Run `phonedriver devices` and choose an emulator or an authorized device.
3. Ask the agent: “On this emulator, tell me which app is in front and what I can see without tapping or scrolling.” Check the answer against the device.

If the client can inspect the screen but cannot tap, check shell access and the CLI path. A missing tap tool in MCP is expected.

See [security reporting](SECURITY.md) and the [license](LICENSE).
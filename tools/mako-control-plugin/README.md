# Mako Control Example Plugin

Example Spigot/Paper 1.8.8 server plugin for the `mako:control` plugin channel ([protocol spec](../../docs/16-server-mod-control.md)).

## Features

- Registers `mako:control` as an incoming and outgoing plugin channel.
- Sends the configured disable list (and allowed exceptions under `*`) to Mako Client players after they register `mako:control` on join.
- On enable (including `/reload`), sends `reset` and then the current rules to Mako Client players who are already online, so rules removed from `config.yml` are lifted without a reconnect.
- Logs the client's `hello` payload (client name and supported mod ids).
- Provides `/makocontrol disable|enable|list` for server operators (`makocontrol.admin`, default `op`), updating `config.yml` and pushing changes to online Mako players immediately.

## Build

```sh
mvn -f tools/mako-control-plugin/pom.xml package
```

Copy `tools/mako-control-plugin/target/mako-control-plugin-1.0.0.jar` into your server's `plugins/` folder.

## License

MIT — see [LICENSE](LICENSE).

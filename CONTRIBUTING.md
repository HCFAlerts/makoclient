# Contributing to Mako Client

Thanks for helping. Bug reports, ideas and pull requests are all welcome.

## Reporting a bug

Open an [issue](https://github.com/Jan1k1/makoclient/issues) with:

- what you did, what you expected and what happened;
- your OS, the Mako version (bottom left of the launcher) and the server, if any;
- the client log (Launcher → Settings → open log), with tokens and IP addresses removed.

Anticheat flags are the most useful reports: name the server and the anticheat, and what you were doing.

Security problems: use [private vulnerability reporting](https://github.com/Jan1k1/makoclient/security/advisories/new), not a public issue.

## Pull requests

1. Fork, make a branch, keep the change small: one pull request is one thing.
2. Read [AGENTS.md](AGENTS.md). It holds the rules for humans and AI agents alike. The most important ones:
   - **Vanilla behaviour.** Physics, combat and packets must match 1.8.9 bit for bit. A behaviour change needs a differential test against the real client (`crates/mako-difftest`).
   - **No Mojang code or assets.** Never copy decompiled Minecraft code or commit game files. Assets are loaded from the player's own install.
   - **No copied code with an incompatible license**, and no cheating features (reach, aim assist, autoclicker, X-ray, ESP).
3. Before you open the pull request, run for the crates you changed:

   ```
   cargo fmt --all
   cargo clippy -p <crate> --all-targets -- -D warnings
   cargo test -p <crate>
   ```

   CI runs the full workspace on every pull request. A maintainer has to approve the first CI run from a new contributor.
4. Fill in the pull request template: what changed, how you tested it, and how AI was used.

## AI tools

Using AI tools is fine. Mako itself is built with a lot of AI help. We ask three things:

- **Say so.** The pull request's "AI use" section names the tool and what it did, or says "none".
- **Review it.** You have read and understood every changed line. "The AI wrote it" is not a reason to merge.
- **Run it.** You ran the checks above yourself and report the real results, including what failed or was not run.

You may name the AI tool in a commit message's text, but do not add `Co-authored-by` or `Generated with` lines for AI tools. The pull request is where the details go.

## License

By contributing you agree that your contribution is licensed under the [GPL-3.0](LICENSE), like the rest of Mako.

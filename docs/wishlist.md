# Player wishlist

Researched on 2026-11-11.

This page collects what Minecraft Java PvP players ask for, praise, and complain about in public posts. It covers Reddit, Hypixel Forums, GitHub issues, vendor pages, and a few news and blog posts. Use it to decide what to build next.

Rules for this page:

- Ideas only. We copy no code, assets, UI layouts, or trademarked art from any client.
- Fair play. Mako never gives a player an in-game advantage over vanilla 1.8.9 (or vanilla 1.21.11 later). Requests that break this rule are listed at the end with the reason we say no.
- We do not study Pomme's or Torch's code. Player requests about them are fine.
- This is not a promise to ship everything here.

How to read the counts: "Found" is the number of separate posts, threads, or issues we actually opened or read in search results. It is not a vote count. Vote and point numbers are given only when the page showed them. Reddit could not be loaded directly, so Reddit quotes and dates come from search-index copies of the threads.

Priority key:

- **now**: work on it before or during the first 1.8.9 build.
- **after 1.8.9 playable**: once you can join a 1.8.9 server and fight.
- **later**: after early access.
- **no**: we will not build it.

---

## 1. Performance and feel

| Done | Request | Why players want it | Found | Example sources | Priority | Reason |
|---|---|---|---|---|---|---|
| [ ] | Steady frames, no stutter or lag spikes | Players say a steady 60 FPS beats 100 FPS that drops to 1-2 FPS every few seconds. Stutter on old RAM and in full lobbies is a common complaint. | 6 | [r/CompetitiveMinecraft, 2024-12-21](https://www.reddit.com/r/CompetitiveMinecraft/comments/1hj99ne/i_want_to_use_a_mc_client_for_189_but_i_have_a/), [Hypixel Forums, 2022](https://hypixel.net/threads/best-fps-boost-client-for-low-end-laptop.4799537/), [r/hypixel, undated](https://www.reddit.com/r/hypixel/comments/10kvamv/lunar_client_constantly_stuttering/), [r/hypixel, undated](https://www.reddit.com/r/hypixel/comments/18i9mpm/help_lunar_client_stutter/) | now | This is the performance headline. Measure slowest 1% and hitches, not only average FPS. |
| [ ] | FPS gains that are real on weak PCs | Players say some clients claim an FPS boost but run worse on their machine. Results vary a lot by PC. | 7 | [r/HypixelSkyblock, 2026-01-22](https://www.reddit.com/r/HypixelSkyblock/comments/1qjzt7v/lunar_client_is_trash/), [r/CompetitiveMinecraft, 2025-06-20](https://www.reddit.com/r/CompetitiveMinecraft/comments/1lft7tq/is_cheatbreaker_best_fps_for_189/), [r/hypixel, 2025-11-25](https://www.reddit.com/r/hypixel/comments/1p6b4ub/which_client_is_good/), [Hypixel Forums, undated](https://hypixel.net/threads/badlion-vs-lunar-client-vs-minecraft-launcher.5828351/), [Horizon #11050, 2026-11-06](https://github.com/horizon-rust/horizon/issues/11050) | now | Publish a repeatable benchmark on old and new hardware. Never make a claim we have not measured. |
| [ ] | Low memory use | Players complain about clients using 3 GB or more, and about running out of RAM with 8 GB. They ask which client uses the least memory. | 5 | [r/minecraftclients, 2025-03-13](https://www.reddit.com/r/minecraftclients/comments/1ja3nzw/lunar_x_badlion/), [Hypixel Forums, undated](https://hypixel.net/threads/badlion-vs-lunar-client-vs-minecraft-launcher.5828351/), [r/hypixel, 2025-11-25](https://www.reddit.com/r/hypixel/comments/1p6b4ub/which_client_is_good/), [r/minecraftclients, undated](https://www.reddit.com/r/minecraftclients/comments/1ose95x/lunar_client_feels_like_bloated_electronware_with/) | now | Rust has no JVM heap to tune. This is an easy win to show on 8 GB laptops and a Raspberry Pi. |
| [ ] | Low input lag and clean mouse input | Players report mouse lag, odd sensitivity with raw input, and click problems with high polling rate mice. | 4 | [r/minecraftclients, about 2025-06](https://www.reddit.com/r/minecraftclients/comments/1l3ualx/lunar_client_raw_mouse_input/), [r/hypixel, undated](https://www.reddit.com/r/hypixel/comments/1usvxgb/mouse_lag_using_lunar_client/), [r/Minecraft, undated](https://www.reddit.com/r/Minecraft/comments/18fx2du/high_polling_rate_mouse_click_issue_only_in/), [r/MinecraftPVP, 2024-12-21](https://www.reddit.com/r/MinecraftPVP/comments/1hjbqdq/click_delayinput_lag/) | now | Input lag is a client-side cost we control. Raw input must keep vanilla's sensitivity feel. Measure and publish it. In progress: PR "Apply mouse look once per frame like vanilla and cut frame latency". Next: lower frame queues and `GetRawInputBuffer` batching on Windows, after a benchmark. |
| [ ] | Combat that feels exactly like vanilla | A Horizon player said PvP "feels more like bedrock" than Java. Players notice small differences in feel right away. | 3 | [Horizon #3692, 2026-10-29](https://github.com/horizon-rust/horizon/issues/3692), [Horizon #11542, 2026-11-07](https://github.com/horizon-rust/horizon/issues/11542), [r/minecraftclients, about 2025-06](https://www.reddit.com/r/minecraftclients/comments/1l3ualx/lunar_client_raw_mouse_input/) | now | A rewrite is only worth using if 1.8.9 feels identical. Test against vanilla 1.8.9 side by side. |
| [ ] | Fast startup | Players complain about waiting minutes for the game to open. | 3 | [r/HypixelSkyblock, comment 2026-06-26](https://www.reddit.com/r/HypixelSkyblock/comments/1qjzt7v/lunar_client_is_trash/), [r/minecraftclients, 2026-08-11](https://www.reddit.com/r/minecraftclients/comments/1vl6y0w/dawn_client_is_the_worst_client/), [Lunar patch notes #23, undated vendor page](https://www.lunarclient.com/news/patch-notes-23) | now | A native binary with no JVM should start fast. Time it and show it. |
| [ ] | Smooth frames in crowded fights | Bedwars lobbies and team fights are where FPS drops. Horizon opened an issue about frame time in fights. | 3 | [Horizon #11542, 2026-11-07](https://github.com/horizon-rust/horizon/issues/11542), [Hypixel Forums, undated](https://hypixel.net/threads/badlion-vs-lunar-client-vs-minecraft-launcher.5828351/), [r/hypixel, undated](https://www.reddit.com/r/hypixel/comments/18i9mpm/help_lunar_client_stutter/) | after 1.8.9 playable | Needs a crowd benchmark scene: many players, particles, name tags. |

## 2. HUD and mods

| Done | Request | Why players want it | Found | Example sources | Priority | Reason |
|---|---|---|---|---|---|---|
| [ ] | The standard 1.8.9 PvP HUD built in | Keystrokes, CPS counter, toggle sprint, armor and potion HUD, FPS and ping, crosshair options, hurt-cam control. Players install these as Forge mods today. | 5 | [r/CompetitiveMinecraft, old](https://www.reddit.com/r/CompetitiveMinecraft/comments/oz3o4l/what_mods_should_i_put_in_189_forge/), [Hypixel Forums guide, undated](https://hypixel.net/threads/guide-complete-pvp-guide-for-all-ladders-with-videos-and-pictures.2152006/), [Lunar patch notes #23 ("much requested crosshair outlines")](https://www.lunarclient.com/news/patch-notes-23), [Horizon #10007, 2026-11-05](https://github.com/horizon-rust/horizon/issues/10007), [Horizon #15381, 2026-11-11](https://github.com/horizon-rust/horizon/issues/15381) | after 1.8.9 playable | Players expect these on day one. All are display only. Check each against server rules. |
| [ ] | 1.7-style animations | Players set these up for the old-school look. | 2 | [r/MinecraftPVP, 2024-12-21](https://www.reddit.com/r/MinecraftPVP/comments/1hjbqdq/click_delayinput_lag/), [Hypixel Forums mod thread, undated](https://hypixel.net/threads/oranges-1-7-animations-mod-v6-7-1-8-9-forge.630311/) | after 1.8.9 playable | Visual only. Must not change timing or what is sent to the server. |
| [x] | TNT countdown, block info, chunk borders, scrollable tooltips | Issue 17 lists them as mods the big PvP clients ship that Mako still missed. | 1 | [issue 17](https://github.com/Jan1k1/mako-client/issues/17) | done | Off by default, display only, each disableable by servers (`tnt_countdown`, `block_info`, `chunk_borders`, `scroll_tooltips`). Block info shows only the block the crosshair already targets. |
| [ ] | Load only what I use, no bloat | Players say they would only use a PvP client that lets them choose which mods load, instead of shipping everything. Many leave clients for a lean self-built setup. | 10 | [Hypixel Forums, undated](https://hypixel.net/threads/badlion-vs-lunar-client-vs-minecraft-launcher.5828351/), [r/CompetitiveMinecraft, 2026-05-17](https://www.reddit.com/r/CompetitiveMinecraft/comments/1tfpsrs/is_it_just_me_or_has_lunar_client_been_feeling/), [r/minecraftclients, 2026-08-11](https://www.reddit.com/r/minecraftclients/comments/1vl6y0w/dawn_client_is_the_worst_client/), [r/Minecraft, 2026-02-05](https://www.reddit.com/r/Minecraft/comments/1qwnliq/which_launcher_should_i_use/), [r/hypixel, 2025-11-25](https://www.reddit.com/r/hypixel/comments/1p6b4ub/which_client_is_good/) | now | Every feature off costs zero frames. Fits the weak-hardware story. |
| [ ] | Optional extras stay off by default | A Horizon player asked to rethink built-in inventory tweaks because the PvP scene treats them as a cheat. Horizon keeps them off by default. | 2 | [Horizon #550, 2026-10-16](https://github.com/horizon-rust/horizon/issues/550), [Horizon #9268, 2026-11-04](https://github.com/horizon-rust/horizon/issues/9268) | now | Default Mako should be vanilla behaviour. Write down the rule for what can be on by default. |
| [ ] | Skyblock mods | Skyblock players want Badlion's Skyblock tools moved to Lunar, and call clients weak for Skyblock. | 3 | [r/HypixelSkyblock, 2025-03-12](https://www.reddit.com/r/HypixelSkyblock/comments/1j9ln9c/lunar_client_acquired_badlion_client/), [r/HypixelSkyblock, 2025-03-17](https://www.reddit.com/r/HypixelSkyblock/comments/1jd7j73/lunar_and_badlion_merge/), [r/HypixelSkyblock, 2026-01-22](https://www.reddit.com/r/HypixelSkyblock/comments/1qjzt7v/lunar_client_is_trash/) | later | Not our 1.8.9 PvP focus. PeakStone mods come first. |

## 3. Launcher, trust, and privacy

| Done | Request | Why players want it | Found | Example sources | Priority | Reason |
|---|---|---|---|---|---|---|
| [ ] | No ads in the launcher | Players say they uninstalled Lunar when it added ads, or call launchers "adfarm". Lunar's own news page says it added one ad slot through Overwolf, removable with Lunar+. | 5 players + 2 vendor pages | [r/CompetitiveMinecraft, 2026-05-17](https://www.reddit.com/r/CompetitiveMinecraft/comments/1tfpsrs/is_it_just_me_or_has_lunar_client_been_feeling/), [r/Minecraft, 2026-02-05](https://www.reddit.com/r/Minecraft/comments/1qwnliq/which_launcher_should_i_use/), [r/minecraftclients, 2025-08-21](https://www.reddit.com/r/minecraftclients/comments/1mv03vv/badlion_lunar_client_update_workaround/), [r/Minecraft, comment 2026-07-06](https://www.reddit.com/r/Minecraft/comments/1uhhexp/archived_feather_client/), [Lunar x Overwolf (vendor)](https://www.lunarclient.com/news/lunar-client-x-overwolf), [Lunar ad support page (vendor)](https://support.lunarclient.com/solutions/reporting-ads-on-lunar-client) | now | Easy trust win. Say it in plain words on the download page. |
| [ ] | No selling or sharing of player data | Players react to Lunar's targeted-ad data sharing. Its privacy policy lists IP address, geolocation, and profile inferences shared for ads, with analytics and ads on by default. | 3 players + 2 vendor pages | [r/Minecraft, 2026-08-26](https://www.reddit.com/r/Minecraft/comments/1vz97hf/is_lunar_client_really_this_bad/), [r/Minecraft, 2026-09-02](https://www.reddit.com/r/Minecraft/comments/1w5hkzv/lunar_client_feather_client_or_dawn_client/), [r/CompetitiveMinecraft, 2026-05-17](https://www.reddit.com/r/CompetitiveMinecraft/comments/1tfpsrs/is_it_just_me_or_has_lunar_client_been_feeling/), [Lunar privacy policy (vendor, updated 2025-09-22)](https://www.lunarclient.com/privacy), [Lunar opt-out page (vendor, updated 2026-08-23)](https://www.lunarclient.com/do-not-sell-or-share-my-personal-information) | now | Write a short, plain privacy page. Telemetry off by default, or one visible switch that turns everything off. |
| [x] | One visible switch to turn off all telemetry | A Horizon user asked for a visible opt-out for a heartbeat that runs even when telemetry is declined. Horizon closed it as a deliberate choice. | 1 | [Horizon #4759, 2026-10-30](https://github.com/horizon-rust/horizon/issues/4759) | done | Settings, Privacy, "Send nothing" turns off crash reports, the player count and usage statistics in one click (2026-12-01). |
| [ ] | Updates that don't break my setup | Players lost worlds in the Feather to Dawn move, had saves moved to a new folder by Lunar, and say Dawn updates break mods or log them out. | 4 | [r/Minecraft, 2026-07-06](https://www.reddit.com/r/Minecraft/comments/1up2gtg/feather_client_rebranding/), [r/minecraftlunarclient, 2026-06-09](https://www.reddit.com/r/minecraftlunarclient/comments/1u0yncr/lunar_client_has_changed_the_save_directory_of_my/), [r/minecraftclients, 2026-08-11](https://www.reddit.com/r/minecraftclients/comments/1vl6y0w/dawn_client_is_the_worst_client/), [r/MinecraftPVP, 2026-05 to 07](https://www.reddit.com/r/MinecraftPVP/comments/1tjtlth/honest_question_about_mcpvp_and_dawn_client_why/) | now | Never move or touch the user's .minecraft. Keep settings across updates. Allow rollback to the last version. |
| [ ] | Proof the client is safe to install | "Is this client safe / a RAT?" threads are common. Players report antivirus warnings. One researcher reported a Lunar bug that allowed running commands, then said he was banned from their Discord after disclosing it. | 6 | [r/minecraftclients, undated](https://www.reddit.com/r/minecraftclients/comments/1vp7pk5/is_prestige_client_safe/), [r/minecraftclients, undated](https://www.reddit.com/r/minecraftclients/comments/1qkximk/is_prestige_client_safe/), [r/minecraftclients, undated](https://www.reddit.com/r/minecraftclients/comments/1of4gfi/i_was_watching_some_videos_on_youtube_and_i_came/), [r/MinecraftPVP, 2026](https://www.reddit.com/r/MinecraftPVP/comments/1tjtlth/honest_question_about_mcpvp_and_dawn_client_why/), [Fxkez/LunarClientXSS, 2026-06-23](https://github.com/Fxkez/LunarClientXSS) | now | Closed source needs extra trust: signed builds, published checksums, a security contact, and thanks (not bans) for reporters. Security contact and the no-bans promise: `SECURITY.md` (2026-12-01). |
| [ ] | Light launcher that uninstalls cleanly | A thread calls Lunar "bloated electronware with poor uninstall support". | 1 | [r/minecraftclients, undated](https://www.reddit.com/r/minecraftclients/comments/1ose95x/lunar_client_feels_like_bloated_electronware_with/) | after 1.8.9 playable | A small native launcher fits the performance story. |
| [ ] | A real alternative to one big company | After Lunar bought Badlion, top comments called it a monopoly and said "competition = innovation". One asked for new clients to bring competition back. | 4 | [r/CompetitiveMinecraft, 2025-03-12 (314 points)](https://www.reddit.com/r/CompetitiveMinecraft/comments/1j9lhyy/wtf_that_came_out_of_nowhere/), [r/HypixelSkyblock, 2025-03-12 (126 points)](https://www.reddit.com/r/HypixelSkyblock/comments/1j9ln9c/lunar_client_acquired_badlion_client/), [r/minecraftclients, 2025-03-13](https://www.reddit.com/r/minecraftclients/comments/1ja3nzw/lunar_x_badlion/), [r/CompetitiveMinecraft, 2026-05-17](https://www.reddit.com/r/CompetitiveMinecraft/comments/1tfpsrs/is_it_just_me_or_has_lunar_client_been_feeling/) | now | This is our opening. Position Mako as the independent, honest choice. |

## 4. Cosmetics and price

| Done | Request | Why players want it | Found | Example sources | Priority | Reason |
|---|---|---|---|---|---|---|
| [ ] | Cheaper, fair cosmetics | Players call client cosmetics overpriced and regret buying them. On 2026-11-11 Lunar's store pages listed emotes at $5.00 or $8.50 and cloaks at $12.50. Lunar+ was $6.99/mo per Lunar's Overwolf post. | 4 players + 3 vendor pages | [Hypixel Forums, 2024-06-23](https://hypixel.net/threads/a-rant-about-lunar-client-cosmetics.5699284/), [r/LunarClientMC, 2023-07-27](https://www.reddit.com/r/LunarClientMC/comments/15az16h/kinda_venty_so_srry_but_its_soo_boring_without/), [r/BadlionClient, 2021-03-16](https://www.reddit.com/r/BadlionClient/comments/m63yub/why_are_lunar_cosmetics_so_expensive/), [Lunar emotes store](https://store.lunarclient.com/category/emotes), [Lunar cloaks store](https://store.lunarclient.com/category/cloaks) | later | Cosmetics fund the project without pay-to-win. Price fairly and keep the client free. |
| [ ] | Cosmetics I keep | A player asked where their Badlion cosmetics went after the merge. Another said cosmetics disappeared after the Dawn move. | 2 | [r/HypixelSkyblock, comment 2025-11-03](https://www.reddit.com/r/HypixelSkyblock/comments/1j9ln9c/lunar_client_acquired_badlion_client/), [r/MinecraftPVP, 2026](https://www.reddit.com/r/MinecraftPVP/comments/1tjtlth/honest_question_about_mcpvp_and_dawn_client_why/) | later | Write down that purchases stay with the account. |
| [ ] | Cosmetics that match my skin | One player disliked having to buy new cosmetics every time they change skin, and praised a cape they could recolour. | 1 | [Hypixel Forums, 2024-06-23](https://hypixel.net/threads/a-rant-about-lunar-client-cosmetics.5699284/) | later | Recolour options add value without new art cost. |

## 5. Anticheat, bans, and server rules

| Done | Request | Why players want it | Found | Example sources | Priority | Reason |
|---|---|---|---|---|---|---|
| [ ] | Clear "safe on servers" status | Players regularly ask whether a client is bannable on Hypixel, and ask which mod got them banned. | 3 | [r/hypixel, undated](https://www.reddit.com/r/hypixel/comments/1m5lg1n/is_lunar_client_bannable_now/), [Hypixel Forums, undated](https://hypixel.net/threads/is-lunar-client-bannable-now.4050092/), [Hypixel Forums, undated](https://hypixel.net/threads/so-my-appeal-was-denied-but-what-modification-that-i-used-was-considered-not-allowed.3475272/) | after 1.8.9 playable | Publish a per-feature list of what Mako changes. Talk to big 1.8.9 servers before launch. |
| [ ] | Honest network claims | Dawn and MCPVP advertised a 25 ms ping reduction (as quoted in a Reddit post). Another 1.8.9 client says it cuts "felt" latency but not real ping. | 2 | [r/MinecraftPVP, 2026-05](https://www.reddit.com/r/MinecraftPVP/comments/1tjtlth/honest_question_about_mcpvp_and_dawn_client_why/), [Quasar site (vendor)](https://quasarclient.com/) | now | We cut client-side delay only: frames, input, render. We never change, delay, or reorder packets, and we say so. |

## 6. Versions

| Done | Request | Why players want it | Found | Example sources | Priority | Reason |
|---|---|---|---|---|---|---|
| [ ] | 1.8.9 in a modern, fast client | Players ask Horizon for 1.8.9 so they can play Bedwars and old-PvP servers. Horizon plays only its modern version and lists older servers as "later". | 3 | [Horizon #13837, 2026-11-09](https://github.com/horizon-rust/horizon/issues/13837), [Horizon #11220, 2026-11-06](https://github.com/horizon-rust/horizon/issues/11220), [Horizon #11851, 2026-11-07](https://github.com/horizon-rust/horizon/issues/11851) | now | This is the gap Mako fills first. |
| [ ] | Old and new versions in one launcher | Players like switching versions quickly, and pick clients by how well they cover both 1.8 and 1.9+ PvP. | 2 | [r/CompetitiveMinecraft, 2025-06-05](https://www.reddit.com/r/CompetitiveMinecraft/comments/1l3pp0e/best_minecraft_clients_for_pvp_speedrunning/), [r/hypixel, 2025-11-25](https://www.reddit.com/r/hypixel/comments/1p6b4ub/which_client_is_good/) | later | 1.21.11 is planned for early access. Keep one launcher for both. |
| [ ] | Modern PvP (mace, crystal) | Players ask which client to use for 1.21 mace and crystal PvP. Most answers point to cheat clients. | 2 | [r/minecraftclients, undated](https://www.reddit.com/r/minecraftclients/comments/1w4a1rs/whats_the_best_client_for_cpvpmace_pvp/), [r/minecraftclients, undated](https://www.reddit.com/r/minecraftclients/comments/1r1b7fj/client_for_mace_pvp_12111/) | later | Real demand, but the legit option is thin. A fair 1.21.11 client could stand out. |

## 7. Platforms

| Done | Request | Why players want it | Found | Example sources | Priority | Reason |
|---|---|---|---|---|---|---|
| [ ] | Linux ARM64 and Windows ARM64 builds | The most thumbs-up feature request we found on Horizon was a Linux ARM64 build (6). Windows ARM and generic ARM64 asks also exist. | 3 | [Horizon #1709, 2026-10-25 (6 thumbs up)](https://github.com/horizon-rust/horizon/issues/1709), [Horizon #2917, 2026-10-27](https://github.com/horizon-rust/horizon/issues/2917), [Horizon #4170, 2026-10-30](https://github.com/horizon-rust/horizon/issues/4170) | now | Already in PR 13. Fits the Raspberry Pi goal. |
| [ ] | Linux packages: Flatpak, AppImage, Nix | Linux players want their usual install path. Lunar users ask which Linux package to use. | 4 | [Horizon #2093, 2026-10-26 (4 thumbs up)](https://github.com/horizon-rust/horizon/issues/2093), [Horizon #2110, 2026-10-26](https://github.com/horizon-rust/horizon/issues/2110), [Horizon #13841, 2026-11-09](https://github.com/horizon-rust/horizon/issues/13841), [r/minecraftlunarclient, 2026-05-17](https://www.reddit.com/r/minecraftlunarclient/comments/1tfpf95/which_way_to_install_lunar_on_linux/) | after 1.8.9 playable | Linux players are early adopters for a Rust client. |
| [ ] | Good fullscreen and mouse on Linux | Older Linux reports: mouse leaves the window in fullscreen on multi-monitor, some key combos fail. A Dawn user could not get fullscreen at all. | 2 | [r/linux_gaming, 2022-01-05](https://www.reddit.com/r/linux_gaming/comments/rwi4w0/lunar_client_on_linux/), [r/MinecraftPVP, comment 2026-07-11](https://www.reddit.com/r/MinecraftPVP/comments/1tjtlth/honest_question_about_mcpvp_and_dawn_client_why/) | after 1.8.9 playable | PR 9 (Wayland pacing) is the start. Test X11 and Wayland. |
| [ ] | macOS Intel build | Horizon has an ask for macOS x64. | 1 | [Horizon #1161, 2026-10-22 (2 thumbs up)](https://github.com/horizon-rust/horizon/issues/1161) | later | Small group, old hardware story fits. |
| [ ] | Runs on Raspberry Pi | Pi users try 1.8.9 and modern Minecraft and look for settings to make it playable. One Lunar install on Pi failed to start Java. | 3 | [r/raspberry_pi, undated](https://www.reddit.com/r/raspberry_pi/comments/1ju5hga/optimizing_minecraft_for_a_pi_5/), [r/raspberry_pi, 2016](https://www.reddit.com/r/raspberry_pi/comments/4jbkpl/full_minecraft_189_on_the_raspberry_pi_3_and_2/), [pi-apps #1290, undated](https://github.com/Botspot/pi-apps/issues/1290) | after 1.8.9 playable | A native Rust 1.8.9 client on a Pi is a strong, provable demo. |
| [ ] | Touch controls on phones | Players asked Horizon for 1.8.9 with phone controls for drag clicking. | 2 | [Horizon #11220, 2026-11-06](https://github.com/horizon-rust/horizon/issues/11220), [Horizon #11851, 2026-11-07](https://github.com/horizon-rust/horizon/issues/11851) | later | Touch controls are fine. Anything that raises click rate past what a finger does is not. |

## 8. Customization (Lunar Client Discord suggestions, Nov 2026)

| Done | Request | Why players want it | Found | Example sources | Priority | Reason |
|---|---|---|---|---|---|---|
| [ ] | `/tiers <username>` and tier tags on nametags | Players want to see a player's PvP tier in chat and above their name. It is info only and changes no play. | n/a | Lunar Client Discord suggestions channel, Nov 2026 | later | Blocked. No tier site (MCTiers, PvPTiers, SubTiers, TierTests) has a public API or terms for closed-source use. Get written permission first. Plan: lookups go through our own Cloudflare Worker, cached. Servers can turn it off with a mod id. Do not copy TierTagger (MPL-2.0). |
| [ ] | Ushanka winter hat cosmetic | Players want a winter hat for their skin. | n/a | Lunar Client Discord suggestions channel, Nov 2026 | after beta | Cosmetic only. Our own model and art, no Mojang assets. Fits the cosmetics plan (17-cosmetics-backend.md (internal doc)). |
| [ ] | Panorama themes and theme presets | Players want other panorama backgrounds and ready-made looks. | n/a | Lunar Client Discord suggestions channel, Nov 2026 | after beta | Part of the Theme system. See [plans/customization-themes.md](plans/customization-themes.md). |
| [ ] | Launcher works with Windows Snap layouts | Players snap the launcher beside other windows and want it to resize well. | n/a | Lunar Client Discord suggestions channel, Nov 2026 | now | Test first on a Dev build on Windows 11. Change code only if the test fails. |
| [ ] | Sky texture filter: nearest or smooth | Players want a sharper or a softer sky. | n/a | Lunar Client Discord suggestions channel, Nov 2026 | after beta | Visual only. The vanilla look stays the default. |
| [ ] | Lifetime hours played per account, shown in the launcher | Players like to track how long they have played. | n/a | Lunar Client Discord suggestions channel, Nov 2026 | after beta | Stored only on the player's machine, per account. Never uploaded. No telemetry. |
| [ ] | Keybind profiles tied to named profiles | Players want a different key set for PvP and for Skyblock. | n/a | Lunar Client Discord suggestions channel, Nov 2026 | after beta | Each profile keeps its own key map. One key does one action. No macros. |
| [ ] | Chat bubbles over nearby players' heads | Players want to read chat above the player who wrote it. | n/a | Lunar Client Discord suggestions channel, Nov 2026 | after beta | Shows only chat lines the player can already read. Never adds hidden information. |
| [ ] | Toggle third-party mods without a relaunch | Players want to switch mods on and off during a session. | n/a | Lunar Client Discord suggestions channel, Nov 2026 | after WASM sandbox | Needs the WASM sandbox first ([05-security.md](05-security.md)). |

---

## Rejected or out of scope

Players do ask for these. We will not build them.

| Request | Found | Example sources | Why no |
|---|---|---|---|
| Removing 1.8's miss-click delay ("no hit delay") | 1 | [r/MinecraftPVP, 2024-12-21](https://www.reddit.com/r/MinecraftPVP/comments/1hjbqdq/click_delayinput_lag/) | Changes vanilla combat. The thread itself says it counts as a cheat on 1.8 servers. A visual-only swing animation is fine. |
| Ghost or blatant cheat clients (Vape, Raven, and similar), or bundling them | 3 | [r/minecraftclients, 2023-12-15](https://www.reddit.com/r/minecraftclients/comments/18j3r3a/whats_the_best_client_for_189_hypixelpvp/), [r/minecraftclients, 2025-03-13](https://www.reddit.com/r/minecraftclients/comments/1ja3nzw/lunar_x_badlion/), [r/minecraftclients, undated](https://www.reddit.com/r/minecraftclients/comments/1w4a1rs/whats_the_best_client_for_cpvpmace_pvp/) | Cheating. Against our fair-play rule. |
| X-ray-style visuals, ESP, auto-totem, aim help | 0 player posts counted | | Shows players more than vanilla does. Out. Fullbright was moved in on 2026-11-15 (see `docs/decisions.md`). |
| Packet tricks that "lower ping" | 2 | See "Honest network claims" above | We never alter, drop, delay, or reorder packets. |
| Offline or cracked account support | 2 | [Horizon #3242, 2026-10-28](https://github.com/horizon-rust/horizon/issues/3242), [Horizon #5086, 2026-10-31](https://github.com/horizon-rust/horizon/issues/5086) | Mako needs a licensed Minecraft account to join servers. Offline play for a local test world may be discussed later. |
| Daily login coins | n/a | Lunar Client Discord suggestions channel, Nov 2026 | Skip. Coins make an in-game economy with a real-money risk. |
| Clip rewind in the launcher | n/a | Lunar Client Discord suggestions channel, Nov 2026 | Skipped for now. Not in the current plan. |

---

## What would actually help Mako win

These gaps show up again and again in the sources above.

1. **Nobody fast plays 1.8.9.** Horizon is the serious Rust client and it plays only its modern version. Players are already asking it for 1.8.9. Lunar and Badlion are now one company, and Feather became Dawn with a rough move. The 1.8.9 PvP seat is open for a fast, trusted client.
2. **Steady beats big.** Weak-PC players care more about no stutter than about a big average. Lead with slowest-1% frames, hitches per minute, memory, and input lag, measured against vanilla 1.8.9 on the same old PC.
3. **Prove it on weak hardware.** Players say "FPS boost" claims fail on their machine. A public, repeatable benchmark on an old laptop and a Raspberry Pi answers that.
4. **Input lag is untested ground.** We did not find a client publishing measured input lag. If we measure it honestly, we own that number.
5. **Trust is the main complaint.** Ads, data sharing, moved worlds, broken updates, "is it a RAT" threads, and a researcher banned after reporting a bug. A closed-source client wins trust with no ads, no data selling, one telemetry switch, signed builds, and a public security contact.
6. **Lean by default.** The loudest alternative to every client is "just build your own setup in Prism". Mako should feel just as lean: nothing loads unless you turn it on.
7. **Fair cosmetics, free client.** Keep the client free and the money in cosmetics that are fairly priced and stay with the account.
8. **Fair play as a feature.** Make the "no advantage" rule public and per feature. That helps with servers and with players who worry about bans.

---

## Sources

Reddit pages could not be loaded directly. Quotes, points, and dates for Reddit come from search-index copies of each thread. Vendor pages are labelled. Vendor FPS, ping, and price claims are claims, not facts.

### Reddit
- https://www.reddit.com/r/CompetitiveMinecraft/comments/1tfpsrs/is_it_just_me_or_has_lunar_client_been_feeling/ (2026-05-17)
- https://www.reddit.com/r/HypixelSkyblock/comments/1qjzt7v/lunar_client_is_trash/ (2026-01-22)
- https://www.reddit.com/r/minecraftlunarclient/comments/1u0yncr/lunar_client_has_changed_the_save_directory_of_my/ (2026-06-09)
- https://www.reddit.com/r/minecraftlunarclient/comments/1vmsm1i/my_account_is_connecting_for_30_mins/ (2026-08-12)
- https://www.reddit.com/r/CompetitiveMinecraft/comments/1lft7tq/is_cheatbreaker_best_fps_for_189/ (2025-06-20)
- https://www.reddit.com/r/CompetitiveMinecraft/comments/1l3pp0e/best_minecraft_clients_for_pvp_speedrunning/ (2025-06-05)
- https://www.reddit.com/r/MinecraftPVP/comments/1hjbqdq/click_delayinput_lag/ (2024-12-21)
- https://www.reddit.com/r/minecraftclients/comments/18j3r3a/whats_the_best_client_for_189_hypixelpvp/ (2023-12-15)
- https://www.reddit.com/r/Minecraft/comments/1up2gtg/feather_client_rebranding/ (2026-07-06)
- https://www.reddit.com/r/minecraftclients/comments/1vl6y0w/dawn_client_is_the_worst_client/ (2026-08-11)
- https://www.reddit.com/r/Minecraft/comments/1uhhexp/archived_feather_client/ (comments 2026-06-27 to 2026-07-07)
- https://www.reddit.com/r/Minecraft/comments/1w5hkzv/lunar_client_feather_client_or_dawn_client/ (2026-09-02)
- https://www.reddit.com/r/MinecraftPVP/comments/1tjtlth/honest_question_about_mcpvp_and_dawn_client_why/ (2026-05 to 2026-07)
- https://www.reddit.com/r/HypixelSkyblock/comments/1j9ln9c/lunar_client_acquired_badlion_client/ (2025-03-12)
- https://www.reddit.com/r/CompetitiveMinecraft/comments/1j9lhyy/wtf_that_came_out_of_nowhere/ (2025-03-12)
- https://www.reddit.com/r/minecraftclients/comments/1ja3nzw/lunar_x_badlion/ (2025-03-13)
- https://www.reddit.com/r/HypixelSkyblock/comments/1jd7j73/lunar_and_badlion_merge/ (2025-03-17)
- https://www.reddit.com/r/minecraftclients/comments/1mv03vv/badlion_lunar_client_update_workaround/ (2025-08-20)
- https://www.reddit.com/r/Minecraft/comments/1qwnliq/which_launcher_should_i_use/ (2026-02-05)
- https://www.reddit.com/r/CompetitiveMinecraft/comments/1hj99ne/i_want_to_use_a_mc_client_for_189_but_i_have_a/ (2024-12-21)
- https://www.reddit.com/r/hypixel/comments/1p6b4ub/which_client_is_good/ (2025-11-25)
- https://www.reddit.com/r/hypixel/comments/1ddahgq/lunar/ (2024-06-11)
- https://www.reddit.com/r/Minecraft/comments/1vz97hf/is_lunar_client_really_this_bad/ (2026-08-26)
- https://www.reddit.com/r/minecraftclients/comments/1ose95x/lunar_client_feels_like_bloated_electronware_with/ (undated, title and summary only)
- https://www.reddit.com/r/minecraftclients/comments/1l3ualx/lunar_client_raw_mouse_input/ (about 2025-06, opened)
- https://www.reddit.com/r/hypixel/comments/1usvxgb/mouse_lag_using_lunar_client/ (undated, title and summary only)
- https://www.reddit.com/r/Minecraft/comments/18fx2du/high_polling_rate_mouse_click_issue_only_in/ (undated, title only)
- https://www.reddit.com/r/hypixel/comments/10kvamv/lunar_client_constantly_stuttering/ (undated, title only)
- https://www.reddit.com/r/hypixel/comments/18i9mpm/help_lunar_client_stutter/ (undated, title only)
- https://www.reddit.com/r/hypixel/comments/1m5lg1n/is_lunar_client_bannable_now/ (undated, title only)
- https://www.reddit.com/r/LunarClientMC/comments/15az16h/kinda_venty_so_srry_but_its_soo_boring_without/ (2023-07-27)
- https://www.reddit.com/r/BadlionClient/comments/m63yub/why_are_lunar_cosmetics_so_expensive/ (2021-03-16)
- https://www.reddit.com/r/minecraftlunarclient/comments/1tfpf95/which_way_to_install_lunar_on_linux/ (2026-05-17)
- https://www.reddit.com/r/linux_gaming/comments/rwi4w0/lunar_client_on_linux/ (2022-01-05)
- https://www.reddit.com/r/minecraftclients/comments/1vp7pk5/is_prestige_client_safe/ (undated, title and summary only)
- https://www.reddit.com/r/minecraftclients/comments/1qkximk/is_prestige_client_safe/ (undated, title and summary only)
- https://www.reddit.com/r/minecraftclients/comments/1of4gfi/i_was_watching_some_videos_on_youtube_and_i_came/ (undated, title only)
- https://www.reddit.com/r/minecraftclients/comments/1w4a1rs/whats_the_best_client_for_cpvpmace_pvp/ (undated, title and summary only)
- https://www.reddit.com/r/minecraftclients/comments/1r1b7fj/client_for_mace_pvp_12111/ (undated, title and summary only)
- https://www.reddit.com/r/CompetitiveMinecraft/comments/oz3o4l/what_mods_should_i_put_in_189_forge/ (old, undated)
- https://www.reddit.com/r/raspberry_pi/comments/1ju5hga/optimizing_minecraft_for_a_pi_5/ (undated, title only)
- https://www.reddit.com/r/raspberry_pi/comments/4jbkpl/full_minecraft_189_on_the_raspberry_pi_3_and_2/ (2016, title only)

### Hypixel Forums
- https://hypixel.net/threads/best-fps-boost-client-for-low-end-laptop.4799537/ (2022-02)
- https://hypixel.net/threads/badlion-vs-lunar-client-vs-minecraft-launcher.5828351/ (undated)
- https://hypixel.net/threads/a-rant-about-lunar-client-cosmetics.5699284/ (2024-06-23)
- https://hypixel.net/threads/is-lunar-client-bannable-now.4050092/ (undated)
- https://hypixel.net/threads/so-my-appeal-was-denied-but-what-modification-that-i-used-was-considered-not-allowed.3475272/ (undated)
- https://hypixel.net/threads/guide-complete-pvp-guide-for-all-ladders-with-videos-and-pictures.2152006/ (undated)
- https://hypixel.net/threads/oranges-1-7-animations-mod-v6-7-1-8-9-forge.630311/ (undated)

### GitHub
- Horizon repository, 8,806 stars on 2026-11-11: https://github.com/horizon-rust/horizon
- Horizon issues: #550, #805, #1161, #1709, #2093, #2110, #2917, #3242, #3692, #4170, #4759, #5086, #9268, #10007, #11050, #11220, #11542, #11851, #13837, #13841, #15381 (all 2026-10-16 to 2026-11-11), at https://github.com/horizon-rust/horizon/issues/NUMBER
- https://github.com/Fxkez/LunarClientXSS (2026-06-23)
- https://github.com/Botspot/pi-apps/issues/1290 (undated, title only)

### Vendor pages (claims, not facts)
- https://www.lunarclient.com/privacy (updated 2025-09-22)
- https://www.lunarclient.com/do-not-sell-or-share-my-personal-information (updated 2026-08-23)
- https://www.lunarclient.com/news/lunar-client-x-overwolf (undated)
- https://support.lunarclient.com/solutions/reporting-ads-on-lunar-client (undated)
- https://support.lunarclient.com/solutions/how-to-fix-fps-issues-in-lunar-client (undated)
- https://www.lunarclient.com/news/patch-notes-23 (undated)
- https://www.lunarclient.com/features (undated)
- https://store.lunarclient.com/category/emotes (read 2026-11-11)
- https://store.lunarclient.com/category/cloaks (read 2026-11-11)
- https://quasarclient.com/ (undated)

### Articles
- https://knktc.com/en/2026/10/26/horizon-rust-minecraft/ (2026-10-26)

### Not reached
- TikTok: only search-generated "discover" pages, which summarise video captions, not comments. Direct pages timed out. Not used as evidence.
- YouTube comments: not reachable. Not used.
- Raspberry Pi Forums (https://forums.raspberrypi.com/viewtopic.php?t=338947): returned 403. Not used.
- Discord servers for Lunar, Dawn, Laby, and NoRisk: not public. Not used.
- LabyMod and NoRisk: we found almost no specific player feedback. Two Reddit comments recommend NoRisk. Gap to fill later.

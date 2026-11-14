# Resource packs for 1.8.9

1. Match packet 0x48 and 0x19 against the installed Java client's wire bytes.
2. Load pack metadata and assets from folders and ZIPs. Layer files above the jar and indexed assets, with merged language keys and sound definitions.
3. Add pack selection to Options. Save pack priority and apply the stack to the running client.
4. Prompt before downloading a server pack. Apply it above local packs, report the result and clear it on disconnect.
5. Capture the selection screen and prompt through dev scenes. Exercise the protocol exchange over loopback TCP and the HTTP download with matching and mismatched hashes. Run the touched-crate checks.

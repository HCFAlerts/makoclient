import assert from "node:assert/strict";
import test from "node:test";

import {
  MAX_NAME,
  QUICK_SERVERS,
  quickServers,
  serverFormError,
  validAddress,
} from "../servers-ui.js";

test("addresses follow the launcher's Rust validation", () => {
  for (const address of ["mc.hypixel.net", "127.0.0.1:25570", "a_b-c.example:1"])
    assert.ok(validAddress(address), address);
  for (const address of ["", "--connect", "host:99999", "a b", "::1", ":25565", "host:", "x".repeat(129)])
    assert.ok(!validAddress(address), address);
});

test("the server form needs a short name and a valid address", () => {
  assert.equal(serverFormError("  Hypixel ", " mc.hypixel.net "), null);
  assert.equal(serverFormError(" ", "mc.hypixel.net"), "Give the server a name.");
  assert.equal(serverFormError("Name", "  "), "Type the server address.");
  assert.equal(serverFormError("Name", "a b"), "That server address is not valid.");
  assert.match(serverFormError("x".repeat(MAX_NAME + 1), "a.example"), /32 characters/);
});

test("Play shows only the first saved servers", () => {
  const servers = Array.from({ length: 5 }, (_, index) => ({ index }));
  assert.equal(quickServers(servers).length, QUICK_SERVERS);
  assert.deepEqual(quickServers(servers.slice(0, 2)), servers.slice(0, 2));
});

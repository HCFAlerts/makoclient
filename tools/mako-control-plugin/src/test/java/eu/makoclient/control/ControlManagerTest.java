package eu.makoclient.control;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.logging.Handler;
import java.util.logging.LogRecord;
import java.util.logging.Logger;

import org.bukkit.command.CommandSender;
import org.bukkit.configuration.file.FileConfiguration;
import org.bukkit.configuration.file.YamlConfiguration;
import org.bukkit.entity.Player;
import org.junit.Test;

public class ControlManagerTest {
    private static final class SentPacket {
        final String playerName;
        final String json;

        SentPacket(String playerName, byte[] data) {
            this.playerName = playerName;
            this.json = new String(data, StandardCharsets.UTF_8);
        }
    }

    private static final class Harness {
        final List<String> logs = new ArrayList<>();
        final List<SentPacket> sent = new ArrayList<>();
        final List<Player> online = new ArrayList<>();
        int saveCount;
        final ControlManager manager;

        Harness() {
            Logger logger = Logger.getLogger("MakoControlTest-" + UUID.randomUUID());
            logger.setUseParentHandlers(false);
            logger.addHandler(new Handler() {
                @Override
                public void publish(LogRecord record) {
                    logs.add(record.getLevel().getName() + ": " + record.getMessage());
                }

                @Override
                public void flush() {
                }

                @Override
                public void close() {
                }
            });
            manager = new ControlManager(logger, new ControlManager.MessengerBridge() {
                @Override
                public Collection<? extends Player> onlinePlayers() {
                    return online;
                }

                @Override
                public void send(Player player, byte[] payload) {
                    sent.add(new SentPacket(player.getName(), payload));
                }

                @Override
                public void saveConfig(FileConfiguration config) {
                    saveCount++;
                }
            });
        }
    }

    private static Player fakePlayer(String name, UUID uuid, Set<String> listeningChannels) {
        return (Player) Proxy.newProxyInstance(
                Player.class.getClassLoader(),
                new Class<?>[] { Player.class },
                (proxy, method, args) -> {
                    switch (method.getName()) {
                        case "getName":
                            return name;
                        case "getUniqueId":
                            return uuid;
                        case "getListeningPluginChannels":
                            return Collections.unmodifiableSet(listeningChannels);
                        case "equals":
                            return proxy == args[0];
                        case "hashCode":
                            return uuid.hashCode();
                        case "toString":
                            return "FakePlayer(" + name + ")";
                        default:
                            return null;
                    }
                });
    }

    private static CommandSender fakeSender(boolean op, List<String> messages) {
        return (CommandSender) Proxy.newProxyInstance(
                CommandSender.class.getClassLoader(),
                new Class<?>[] { CommandSender.class },
                (proxy, method, args) -> {
                    switch (method.getName()) {
                        case "hasPermission":
                            return op;
                        case "sendMessage":
                            if (args[0] instanceof String) {
                                messages.add((String) args[0]);
                            } else if (args[0] instanceof String[]) {
                                messages.addAll(Arrays.asList((String[]) args[0]));
                            }
                            return null;
                        default:
                            return null;
                    }
                });
    }

    @Test
    public void sendsConfiguredRulesOnceOnJoinAndLogsHello() {
        Harness h = new Harness();
        YamlConfiguration config = new YamlConfiguration();
        config.set("default-reason", "Blocked by server.");
        Map<String, Object> zoomRule = new LinkedHashMap<>();
        zoomRule.put("id", "zoom");
        zoomRule.put("reason", "No zoom.");
        config.set("disabled", Arrays.asList("freelook", zoomRule));
        h.manager.loadConfig(config);

        Set<String> makoChannels = new LinkedHashSet<>();
        makoChannels.add(ControlProtocol.CHANNEL);
        Player mako = fakePlayer("MakoTester", UUID.randomUUID(), makoChannels);
        Player vanilla = fakePlayer("VanillaPlayer", UUID.randomUUID(), Collections.emptySet());
        h.online.add(mako);
        h.online.add(vanilla);

        h.manager.onPlayerJoin(vanilla);
        assertTrue(h.sent.isEmpty());

        h.manager.onChannelRegister(mako, ControlProtocol.CHANNEL);
        h.manager.onPlayerJoin(mako);
        assertEquals(1, h.sent.size());
        assertEquals("MakoTester", h.sent.get(0).playerName);
        assertEquals(
                "{\"v\":1,\"type\":\"disable\",\"mods\":[{\"id\":\"freelook\",\"reason\":\"Blocked by server.\"},{\"id\":\"zoom\",\"reason\":\"No zoom.\"}]}",
                h.sent.get(0).json);

        byte[] hello = "{\"v\":1,\"type\":\"hello\",\"client\":\"mako\",\"mods\":[\"freelook\",\"zoom\",\"fps\"]}"
                .getBytes(StandardCharsets.UTF_8);
        h.manager.onPluginMessageReceived(ControlProtocol.CHANNEL, mako, hello);
        assertTrue(h.logs.stream().anyMatch(line -> line.contains("MakoTester announced mako:control (client=mako, mods=3): freelook, zoom, fps")));

        h.manager.onPlayerQuit(mako);
        h.manager.onChannelRegister(mako, ControlProtocol.CHANNEL);
        assertEquals(2, h.sent.size());
    }

    @Test
    public void opCommandsDisableEnableWildcardAndList() {
        Harness h = new Harness();
        YamlConfiguration config = new YamlConfiguration();
        h.manager.loadConfig(config);

        Set<String> makoChannels = new LinkedHashSet<>();
        makoChannels.add(ControlProtocol.CHANNEL);
        Player mako = fakePlayer("MakoTester", UUID.randomUUID(), makoChannels);
        Player vanilla = fakePlayer("VanillaPlayer", UUID.randomUUID(), Collections.emptySet());
        h.online.add(mako);
        h.online.add(vanilla);

        byte[] hello = "{\"v\":1,\"type\":\"hello\",\"client\":\"mako\",\"mods\":[\"freelook\",\"fps\",\"cps\"]}"
                .getBytes(StandardCharsets.UTF_8);
        h.manager.onPluginMessageReceived(ControlProtocol.CHANNEL, mako, hello);

        List<String> nonOpOut = new ArrayList<>();
        CommandSender nonOp = fakeSender(false, nonOpOut);
        assertTrue(h.manager.handleCommand(nonOp, config, new String[] { "disable", "freelook" }));
        assertTrue(nonOpOut.get(0).contains("do not have permission"));
        assertTrue(h.sent.isEmpty());
        assertTrue(h.manager.tabComplete(nonOp, new String[] { "" }).isEmpty());

        List<String> opOut = new ArrayList<>();
        CommandSender op = fakeSender(true, opOut);

        assertTrue(h.manager.handleCommand(op, config, new String[] { "disable", "freelook", "Ranked", "rule" }));
        assertEquals(1, h.sent.size());
        assertEquals(
                "{\"v\":1,\"type\":\"disable\",\"mods\":[{\"id\":\"freelook\",\"reason\":\"Ranked rule\"}]}",
                h.sent.get(0).json);
        assertEquals(1, h.saveCount);

        assertTrue(h.manager.handleCommand(op, config, new String[] { "disable", "*", "Tournament" }));
        assertEquals(
                "{\"v\":1,\"type\":\"disable\",\"mods\":[{\"id\":\"*\",\"reason\":\"Tournament\"}]}",
                h.sent.get(1).json);

        assertEquals(
                Arrays.asList("*", "freelook", "fps", "cps"),
                h.manager.tabComplete(op, new String[] { "enable", "" }));

        assertTrue(h.manager.handleCommand(op, config, new String[] { "enable", "fps" }));
        assertEquals(
                "{\"v\":1,\"type\":\"allow\",\"mods\":[\"fps\"]}",
                h.sent.get(2).json);

        opOut.clear();
        assertTrue(h.manager.handleCommand(op, config, new String[] { "list" }));
        assertTrue(opOut.stream().anyMatch(line -> line.contains("*")));
        assertTrue(opOut.stream().anyMatch(line -> line.contains("Allowed exceptions: fps")));
        assertTrue(opOut.stream().anyMatch(line -> line.contains("MakoTester (3 mods)")));

        assertTrue(h.manager.handleCommand(op, config, new String[] { "enable", "*" }));
        assertEquals("{\"v\":1,\"type\":\"reset\"}", h.sent.get(3).json);
        assertTrue(h.manager.policy().isEmpty());

        Harness reloaded = new Harness();
        reloaded.manager.loadConfig(config);
        assertTrue(reloaded.manager.policy().isEmpty());

        h.manager.handleCommand(op, config, new String[] { "disable", "BAD-ID" });
        assertFalse(h.manager.policy().getDisabled().containsKey("BAD-ID"));
    }

    @Test
    public void reloadWithSmallerPolicyResetsConnectedPlayers() {
        Set<String> makoChannels = new LinkedHashSet<>();
        makoChannels.add(ControlProtocol.CHANNEL);
        Player mako = fakePlayer("MakoTester", UUID.randomUUID(), makoChannels);

        Harness before = new Harness();
        before.online.add(mako);
        YamlConfiguration config = new YamlConfiguration();
        config.set("disabled", Arrays.asList("freelook", "zoom"));
        before.manager.loadConfig(config);
        before.manager.onPlayerJoin(mako);
        assertEquals(1, before.sent.size());
        before.manager.clearPlayers();

        Harness empty = new Harness();
        empty.online.add(mako);
        empty.manager.loadConfig(new YamlConfiguration());
        empty.manager.syncExistingPlayers();
        assertEquals(1, empty.sent.size());
        assertEquals("{\"v\":1,\"type\":\"reset\"}", empty.sent.get(0).json);

        Harness smaller = new Harness();
        smaller.online.add(mako);
        YamlConfiguration smallerConfig = new YamlConfiguration();
        smallerConfig.set("disabled", Collections.singletonList("zoom"));
        smaller.manager.loadConfig(smallerConfig);
        smaller.manager.syncExistingPlayers();
        assertEquals(2, smaller.sent.size());
        assertEquals("{\"v\":1,\"type\":\"reset\"}", smaller.sent.get(0).json);
        assertEquals(
                "{\"v\":1,\"type\":\"disable\",\"mods\":[{\"id\":\"zoom\",\"reason\":\"Disabled by this server.\"}]}",
                smaller.sent.get(1).json);

        smaller.manager.onPlayerJoin(mako);
        assertEquals(2, smaller.sent.size());
    }

    @Test
    public void clientControlMessagesCannotInjectLogLines() {
        Harness h = new Harness();
        Set<String> makoChannels = new LinkedHashSet<>();
        makoChannels.add(ControlProtocol.CHANNEL);
        Player mako = fakePlayer("MakoTester", UUID.randomUUID(), makoChannels);

        String[] payloads = new String[] {
            "{\"v\":1,\"type\":\"hello\",\"client\":\"mako\\n[12:00:00 INFO]: Admin issued server command: /op x\\r\\u2028\",\"mods\":[]}",
            "{\"v\":1,\"type\":\"hello\",\"client\":\"\\\n[12:00:00 INFO]: fake\"}",
            "{\"v\":1,\"type\":\"hello\",\"client\":\"\\u\n\n\r\n\"}",
            "{\"v\":1,\"type\":\"hello\\n[12:00:00 WARN]: fake\"}"
        };
        for (String payload : payloads) {
            h.manager.onPluginMessageReceived(ControlProtocol.CHANNEL, mako, payload.getBytes(StandardCharsets.UTF_8));
        }
        assertEquals(payloads.length, h.logs.size());
        for (String line : h.logs) {
            for (int i = 0; i < line.length(); i++) {
                char c = line.charAt(i);
                assertFalse(line, Character.isISOControl(c) || c == '\u2028' || c == '\u2029');
            }
        }
    }
}

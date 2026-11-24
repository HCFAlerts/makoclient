package eu.makoclient.control;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.logging.Logger;

import org.bukkit.ChatColor;
import org.bukkit.command.CommandSender;
import org.bukkit.configuration.file.FileConfiguration;
import org.bukkit.entity.Player;

final class ControlManager {
    private static final String PERMISSION = "makocontrol.admin";
    private static final int MAX_LOGGED_CHARS = 128;

    interface MessengerBridge {
        Collection<? extends Player> onlinePlayers();

        void send(Player player, byte[] payload);

        void saveConfig(FileConfiguration config);
    }

    private final Logger logger;
    private final MessengerBridge bridge;
    private final ControlProtocol.Policy policy = new ControlProtocol.Policy();
    private final Set<UUID> syncedPlayers = ConcurrentHashMap.newKeySet();
    private final Map<UUID, List<String>> clientMods = new ConcurrentHashMap<>();
    private volatile String defaultReason = ControlProtocol.DEFAULT_REASON;

    ControlManager(Logger logger, MessengerBridge bridge) {
        this.logger = logger;
        this.bridge = bridge;
    }

    ControlProtocol.Policy policy() {
        return policy;
    }

    void loadConfig(FileConfiguration config) {
        String configuredDefault = ControlProtocol.cleanReason(config.getString("default-reason"));
        this.defaultReason = configuredDefault != null ? configuredDefault : ControlProtocol.DEFAULT_REASON;

        boolean disableAll = false;
        String allReason = null;
        Map<String, String> specific = new LinkedHashMap<>();

        List<?> entries = config.getList("disabled");
        if (entries != null) {
            for (Object entry : entries) {
                String id = null;
                String reason = null;
                if (entry instanceof String) {
                    id = ((String) entry).trim();
                } else if (entry instanceof Map<?, ?>) {
                    Map<?, ?> map = (Map<?, ?>) entry;
                    Object rawId = map.get("id");
                    if (rawId instanceof String) {
                        id = ((String) rawId).trim();
                    }
                    Object rawReason = map.get("reason");
                    if (rawReason instanceof String) {
                        reason = (String) rawReason;
                    }
                }
                if (id == null || !ControlProtocol.isValidId(id)) {
                    logger.warning("Ignoring invalid disabled mod entry in config.yml: " + entry);
                    continue;
                }
                if (ControlProtocol.ALL.equals(id)) {
                    disableAll = true;
                    allReason = reason;
                    specific.clear();
                } else {
                    specific.put(id, reason);
                }
            }
        }

        Set<String> allowedIds = new LinkedHashSet<>();
        for (String id : config.getStringList("allowed")) {
            String trimmed = id.trim();
            if (ControlProtocol.isValidId(trimmed) && !ControlProtocol.ALL.equals(trimmed)) {
                allowedIds.add(trimmed);
            } else {
                logger.warning("Ignoring invalid allowed mod entry in config.yml: " + id);
            }
        }

        policy.load(disableAll, allReason, specific, allowedIds);
    }

    void saveToConfig(FileConfiguration config) {
        config.set("default-reason", defaultReason);
        List<Object> serialized = new ArrayList<>();
        if (policy.isDisableAll()) {
            String reason = policy.getAllReason();
            if (reason == null) {
                serialized.add(ControlProtocol.ALL);
            } else {
                Map<String, Object> entry = new LinkedHashMap<>();
                entry.put("id", ControlProtocol.ALL);
                entry.put("reason", reason);
                serialized.add(entry);
            }
        }
        for (Map.Entry<String, String> entry : policy.getDisabled().entrySet()) {
            if (entry.getValue() == null) {
                serialized.add(entry.getKey());
            } else {
                Map<String, Object> map = new LinkedHashMap<>();
                map.put("id", entry.getKey());
                map.put("reason", entry.getValue());
                serialized.add(map);
            }
        }
        config.set("disabled", serialized);
        config.set("allowed", new ArrayList<>(policy.getAllowed()));
        bridge.saveConfig(config);
    }

    void syncExistingPlayers() {
        for (Player player : bridge.onlinePlayers()) {
            if (player.getListeningPluginChannels().contains(ControlProtocol.CHANNEL)
                    && syncedPlayers.add(player.getUniqueId())) {
                bridge.send(player, ControlProtocol.encodeReset());
                for (byte[] payload : policy.joinMessages(defaultReason)) {
                    bridge.send(player, payload);
                }
            }
        }
    }

    void onPlayerJoin(Player player) {
        if (player.getListeningPluginChannels().contains(ControlProtocol.CHANNEL)) {
            sendJoinRules(player);
        }
    }

    void onChannelRegister(Player player, String channel) {
        if (ControlProtocol.CHANNEL.equals(channel)) {
            sendJoinRules(player);
        }
    }

    void onChannelUnregister(Player player, String channel) {
        if (ControlProtocol.CHANNEL.equals(channel)) {
            syncedPlayers.remove(player.getUniqueId());
        }
    }

    void onPlayerQuit(Player player) {
        UUID id = player.getUniqueId();
        syncedPlayers.remove(id);
        clientMods.remove(id);
    }

    void clearPlayers() {
        syncedPlayers.clear();
        clientMods.clear();
    }

    void onPluginMessageReceived(String channel, Player player, byte[] message) {
        if (!ControlProtocol.CHANNEL.equals(channel)) {
            return;
        }
        try {
            ControlProtocol.HelloMessage hello = ControlProtocol.parseClientMessage(message);
            clientMods.put(player.getUniqueId(), hello.mods);
            logger.info(
                    printable(player.getName())
                            + " announced "
                            + ControlProtocol.CHANNEL
                            + " (client="
                            + printable(hello.client)
                            + ", mods="
                            + hello.mods.size()
                            + "): "
                            + String.join(", ", hello.mods));
        } catch (IllegalArgumentException e) {
            logger.warning(
                    "Ignoring invalid "
                            + ControlProtocol.CHANNEL
                            + " message from "
                            + printable(player.getName())
                            + ": "
                            + printable(e.getMessage()));
        }
    }

    boolean handleCommand(CommandSender sender, FileConfiguration config, String[] args) {
        if (!sender.hasPermission(PERMISSION)) {
            sender.sendMessage(ChatColor.RED + "You do not have permission to use this command.");
            return true;
        }
        if (args.length == 0) {
            sendUsage(sender);
            return true;
        }
        String sub = args[0].toLowerCase(Locale.ROOT);
        switch (sub) {
            case "disable":
                return handleDisable(sender, config, args);
            case "enable":
                return handleEnable(sender, config, args);
            case "list":
                return handleList(sender);
            default:
                sendUsage(sender);
                return true;
        }
    }

    List<String> tabComplete(CommandSender sender, String[] args) {
        if (!sender.hasPermission(PERMISSION)) {
            return Collections.emptyList();
        }
        if (args.length == 1) {
            return prefixMatches(args[0], Arrays.asList("disable", "enable", "list"));
        }
        if (args.length == 2) {
            String sub = args[0].toLowerCase(Locale.ROOT);
            if ("disable".equals(sub)) {
                Set<String> choices = new LinkedHashSet<>();
                choices.add(ControlProtocol.ALL);
                for (List<String> mods : clientMods.values()) {
                    choices.addAll(mods);
                }
                return prefixMatches(args[1], choices);
            }
            if ("enable".equals(sub)) {
                Set<String> choices = new LinkedHashSet<>();
                choices.add(ControlProtocol.ALL);
                choices.addAll(policy.getDisabled().keySet());
                if (policy.isDisableAll()) {
                    for (List<String> mods : clientMods.values()) {
                        choices.addAll(mods);
                    }
                }
                return prefixMatches(args[1], choices);
            }
        }
        return Collections.emptyList();
    }

    private boolean handleDisable(CommandSender sender, FileConfiguration config, String[] args) {
        if (args.length < 2) {
            sender.sendMessage(ChatColor.RED + "Usage: /makocontrol disable <mod|*> [reason]");
            return true;
        }
        String id = args[1].trim();
        if (!ControlProtocol.isValidId(id)) {
            sender.sendMessage(ChatColor.RED + "Invalid mod id '" + id + "'. Use a-z, 0-9, _, or *.");
            return true;
        }
        String rawReason = args.length > 2 ? String.join(" ", Arrays.copyOfRange(args, 2, args.length)) : null;
        List<byte[]> packets = policy.disable(id, rawReason, defaultReason);
        saveToConfig(config);
        int sent = broadcast(packets);
        String shownReason = ControlProtocol.resolveReason(rawReason, defaultReason);
        sender.sendMessage(
                ChatColor.GREEN
                        + "Disabled "
                        + id
                        + " ("
                        + shownReason
                        + ") for "
                        + sent
                        + " Mako player(s).");
        return true;
    }

    private boolean handleEnable(CommandSender sender, FileConfiguration config, String[] args) {
        if (args.length != 2) {
            sender.sendMessage(ChatColor.RED + "Usage: /makocontrol enable <mod|*>");
            return true;
        }
        String id = args[1].trim();
        if (!ControlProtocol.isValidId(id)) {
            sender.sendMessage(ChatColor.RED + "Invalid mod id '" + id + "'. Use a-z, 0-9, _, or *.");
            return true;
        }
        ControlProtocol.EnableResult result = policy.enable(id);
        saveToConfig(config);
        int sent = broadcast(result.packets);
        if (ControlProtocol.ALL.equals(id)) {
            sender.sendMessage(ChatColor.GREEN + "Reset all mod restrictions for " + sent + " Mako player(s).");
        } else if (result.changed) {
            sender.sendMessage(ChatColor.GREEN + "Allowed " + id + " for " + sent + " Mako player(s).");
        } else {
            sender.sendMessage(ChatColor.YELLOW + id + " was not disabled; sent allow to " + sent + " Mako player(s).");
        }
        return true;
    }

    private boolean handleList(CommandSender sender) {
        if (policy.isEmpty()) {
            sender.sendMessage(ChatColor.GREEN + "No Mako mods are disabled.");
        } else {
            sender.sendMessage(ChatColor.GOLD + "Disabled Mako mods:");
            if (policy.isDisableAll()) {
                String reason = ControlProtocol.resolveReason(policy.getAllReason(), defaultReason);
                sender.sendMessage(ChatColor.GRAY + " - " + ChatColor.WHITE + "* " + ChatColor.DARK_GRAY + "(" + reason + ")");
            }
            for (Map.Entry<String, String> entry : policy.getDisabled().entrySet()) {
                String reason = ControlProtocol.resolveReason(entry.getValue(), defaultReason);
                sender.sendMessage(
                        ChatColor.GRAY
                                + " - "
                                + ChatColor.WHITE
                                + entry.getKey()
                                + " "
                                + ChatColor.DARK_GRAY
                                + "("
                                + reason
                                + ")");
            }
            Set<String> allowed = policy.getAllowed();
            if (!allowed.isEmpty()) {
                sender.sendMessage(ChatColor.AQUA + "Allowed exceptions: " + String.join(", ", allowed));
            }
        }
        List<String> onlineMako = new ArrayList<>();
        for (Player player : bridge.onlinePlayers()) {
            if (player.getListeningPluginChannels().contains(ControlProtocol.CHANNEL)) {
                List<String> mods = clientMods.get(player.getUniqueId());
                if (mods != null) {
                    onlineMako.add(player.getName() + " (" + mods.size() + " mods)");
                } else {
                    onlineMako.add(player.getName());
                }
            }
        }
        if (onlineMako.isEmpty()) {
            sender.sendMessage(ChatColor.GRAY + "Mako players online: none");
        } else {
            sender.sendMessage(ChatColor.GRAY + "Mako players online: " + String.join(", ", onlineMako));
        }
        return true;
    }

    private void sendJoinRules(Player player) {
        if (!syncedPlayers.add(player.getUniqueId())) {
            return;
        }
        List<byte[]> packets = policy.joinMessages(defaultReason);
        for (byte[] payload : packets) {
            bridge.send(player, payload);
        }
    }

    private int broadcast(List<byte[]> packets) {
        int count = 0;
        for (Player player : bridge.onlinePlayers()) {
            if (player.getListeningPluginChannels().contains(ControlProtocol.CHANNEL)) {
                for (byte[] payload : packets) {
                    bridge.send(player, payload);
                }
                count++;
            }
        }
        return count;
    }

    static String printable(String text) {
        if (text == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder(Math.min(text.length(), MAX_LOGGED_CHARS + 3));
        for (int i = 0; i < text.length(); i++) {
            if (out.length() >= MAX_LOGGED_CHARS) {
                out.append("...");
                break;
            }
            char c = text.charAt(i);
            int type = Character.getType(c);
            boolean unsafe = Character.isISOControl(c)
                    || type == Character.LINE_SEPARATOR
                    || type == Character.PARAGRAPH_SEPARATOR
                    || type == Character.FORMAT;
            out.append(unsafe ? '?' : c);
        }
        return out.toString();
    }

    private static void sendUsage(CommandSender sender) {
        sender.sendMessage(ChatColor.YELLOW + "Usage: /makocontrol <disable <mod|*> [reason] | enable <mod|*> | list>");
    }

    private static List<String> prefixMatches(String prefix, Iterable<String> candidates) {
        String lower = prefix.toLowerCase(Locale.ROOT);
        List<String> matches = new ArrayList<>();
        for (String candidate : candidates) {
            if (candidate.toLowerCase(Locale.ROOT).startsWith(lower)) {
                matches.add(candidate);
            }
        }
        return matches;
    }
}

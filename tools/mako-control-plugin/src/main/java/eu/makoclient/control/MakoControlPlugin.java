package eu.makoclient.control;

import java.util.Collection;
import java.util.List;

import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.command.PluginCommand;
import org.bukkit.configuration.file.FileConfiguration;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerRegisterChannelEvent;
import org.bukkit.event.player.PlayerUnregisterChannelEvent;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.plugin.messaging.PluginMessageListener;

public final class MakoControlPlugin extends JavaPlugin implements Listener, PluginMessageListener {
    private ControlManager manager;

    @Override
    public void onEnable() {
        saveDefaultConfig();
        manager = new ControlManager(getLogger(), new ControlManager.MessengerBridge() {
            @Override
            public Collection<? extends Player> onlinePlayers() {
                return getServer().getOnlinePlayers();
            }

            @Override
            public void send(Player player, byte[] payload) {
                player.sendPluginMessage(MakoControlPlugin.this, ControlProtocol.CHANNEL, payload);
            }

            @Override
            public void saveConfig(FileConfiguration config) {
                MakoControlPlugin.this.saveConfig();
            }
        });
        manager.loadConfig(getConfig());

        getServer().getMessenger().registerIncomingPluginChannel(this, ControlProtocol.CHANNEL, this);
        getServer().getMessenger().registerOutgoingPluginChannel(this, ControlProtocol.CHANNEL);
        getServer().getPluginManager().registerEvents(this, this);

        PluginCommand command = getCommand("makocontrol");
        if (command != null) {
            command.setExecutor(this);
            command.setTabCompleter(this);
        }

        manager.syncExistingPlayers();
    }

    @Override
    public void onDisable() {
        getServer().getMessenger().unregisterIncomingPluginChannel(this, ControlProtocol.CHANNEL, this);
        getServer().getMessenger().unregisterOutgoingPluginChannel(this, ControlProtocol.CHANNEL);
        if (manager != null) {
            manager.clearPlayers();
        }
    }

    @EventHandler
    public void onPlayerJoin(PlayerJoinEvent event) {
        manager.onPlayerJoin(event.getPlayer());
    }

    @EventHandler
    public void onPlayerRegisterChannel(PlayerRegisterChannelEvent event) {
        manager.onChannelRegister(event.getPlayer(), event.getChannel());
    }

    @EventHandler
    public void onPlayerUnregisterChannel(PlayerUnregisterChannelEvent event) {
        manager.onChannelUnregister(event.getPlayer(), event.getChannel());
    }

    @EventHandler
    public void onPlayerQuit(PlayerQuitEvent event) {
        manager.onPlayerQuit(event.getPlayer());
    }

    @Override
    public void onPluginMessageReceived(String channel, Player player, byte[] message) {
        manager.onPluginMessageReceived(channel, player, message);
    }

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] args) {
        return manager.handleCommand(sender, getConfig(), args);
    }

    @Override
    public List<String> onTabComplete(CommandSender sender, Command command, String alias, String[] args) {
        return manager.tabComplete(sender, args);
    }
}
